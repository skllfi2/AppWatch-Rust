//! System tray integration — `rune::Tray` with a native context menu.
//!
//! The icon runs on its own thread with a hidden Win32 window (rune-shell), so it
//! keeps answering while the main window is closed or hidden — no hand-rolled
//! message loop and no visible helper window. The UI owns the live `Tray` in
//! [`TraySlot`] (Settings → show/hide drops and recreates it) and mirrors menu
//! state (autostart check, language) into [`TrayShared`] atomics that the tray
//! thread reads synchronously when the menu opens.
//!
//! Closing the main window hides the app into the tray: `main` applies
//! `App::keep_running` when the tray is live, and the menu's Exit quits
//! explicitly (parity with FR-032: close → tray, exit via tray menu).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::localization::Language;
use crate::{AppState, EN_JSON, HostCommand, RU_JSON};

/// Stable app id for the tray icon and the toast identity (`rune-notify`).
pub const TRAY_APP_ID: &str = "com.appwatch.desktop";

/// Window title used by single-instance focus. Must equal the `AppSpec` title
/// set in `main.rs` (`FindWindowW` matches the top-level window text).
pub const APP_WINDOW_TITLE: &str = "AppWatch";

/// Slot holding the live tray icon; `None` while hidden or unavailable.
pub type TraySlot = Arc<std::sync::Mutex<Option<Tray>>>;

/// Menu state shared between the UI thread (writes) and the tray thread (reads).
/// Atomics keep the tray callback free of locks that could contend with the UI.
#[derive(Default)]
pub struct TrayShared {
    autostart: AtomicBool,
    /// 0 = English, 1 = Russian.
    language: AtomicU8,
}
pub type TraySharedRef = Arc<TrayShared>;

impl TrayShared {
    /// Mirror the current UI state (called from the UI thread).
    pub fn set(&self, autostart: bool, language: Language) {
        self.autostart.store(autostart, Ordering::Relaxed);
        self.language
            .store(u8::from(language == Language::Russian), Ordering::Relaxed);
    }

    /// Current autostart state as last mirrored by the UI thread.
    pub fn autostart(&self) -> bool {
        self.autostart.load(Ordering::Relaxed)
    }

    /// Current language as last mirrored by the UI thread.
    pub fn language(&self) -> Language {
        if self.language.load(Ordering::Relaxed) == 1 {
            Language::Russian
        } else {
            Language::English
        }
    }
}

/// Context-menu labels in the given language (falls back to the key itself).
struct MenuLabels {
    show: String,
    check_updates: String,
    autostart: String,
    exit: String,
}

fn menu_labels(language: Language) -> MenuLabels {
    let dict: std::collections::HashMap<String, String> = if language == Language::Russian {
        serde_json::from_str(RU_JSON).unwrap_or_default()
    } else {
        serde_json::from_str(EN_JSON).unwrap_or_default()
    };
    let g = |key: &str| dict.get(key).cloned().unwrap_or_else(|| key.to_string());
    MenuLabels {
        show: g("tray.show"),
        check_updates: g("tray.check_updates"),
        autostart: g("tray.autostart"),
        exit: g("tray.exit"),
    }
}

/// Context menu: Show / Check for updates / Launch at startup (check item) /
/// Exit — the set required by FR-032 and TASKS.md T-024.
pub fn tray_menu(autostart: bool, language: Language) -> Vec<TrayItem> {
    let l = menu_labels(language);
    vec![
        TrayItem::action("show", l.show),
        TrayItem::action("check-updates", l.check_updates),
        TrayItem::check("toggle-autostart", l.autostart, autostart),
        TrayItem::Separator,
        TrayItem::action("exit", l.exit),
    ]
}

/// Distance from point `(px, py)` to the segment `(ax, ay)–(bx, by)`.
fn segment_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let len2 = dx * dx + dy * dy;
    if len2 <= f32::EPSILON {
        return ((px - ax) * (px - ax) + (py - ay) * (py - ay)).sqrt();
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
    let qx = ax + t * dx;
    let qy = ay + t * dy;
    ((px - qx) * (px - qx) + (py - qy) * (py - qy)).sqrt()
}

/// Monochrome clock glyph ("AppWatch") at 32×32. `template(true)` lets Windows
/// tint it for the current taskbar theme (light/dark) automatically.
pub fn appwatch_tray_icon() -> TrayIcon {
    const SIZE: u32 = 32;
    let c = (SIZE as f32 - 1.0) * 0.5;
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32;
            let py = y as f32;
            let dx = px - c;
            let dy = py - c;
            let dist = (dx * dx + dy * dy).sqrt();
            // Clock face ring (radius 12, ~2.5px stroke).
            let ring = (1.25 - (dist - 12.0).abs()).clamp(0.0, 1.0);
            // Minute hand pointing up, hour hand pointing right (~3 o'clock).
            let minute = (1.2 - segment_dist(px, py, c, c, c, c - 7.5)).clamp(0.0, 1.0);
            let hour = (1.4 - segment_dist(px, py, c, c, c + 5.5, c)).clamp(0.0, 1.0);
            // Center dot.
            let dot = (1.8 - dist).clamp(0.0, 1.0);
            let alpha = (ring.max(minute).max(hour).max(dot) * 255.0).round() as u8;
            let idx = ((y * SIZE + x) * 4) as usize;
            pixels[idx..idx + 4].copy_from_slice(&[255, 255, 255, alpha]);
        }
    }
    TrayIcon::rgba(SIZE, SIZE, pixels).template(true)
}

/// Create the tray icon, store it in `slot`, and wire its events to the app.
///
/// Returns `true` when the icon is live. The caller (`main`) then applies
/// `App::keep_running` so closing the main window hides into the tray instead
/// of exiting; when tray creation fails the app keeps the classic behavior
/// (closing the window quits).
///
/// Events:
/// - primary click (`Activate`) → open/focus the main window;
/// - menu "show" → open the main window;
/// - menu "check-updates" → dispatch `CheckAllUpdates` on the UI thread;
/// - menu "toggle-autostart" → flip the registry autostart entry via
///   `SettingsSave` (which persists the config and mirrors the new state into
///   [`TrayShared`]);
/// - menu "exit" → quit the app;
/// - `MenuOpened` → rebuild the menu synchronously from the shared atomics so
///   the autostart check and labels are fresh every time it opens.
pub fn create_tray(handle: AppHandle<AppState>, slot: TraySlot, shared: TraySharedRef) -> bool {
    let spec = TraySpec::new(TRAY_APP_ID, APP_WINDOW_TITLE, appwatch_tray_icon())
        .tooltip(APP_WINDOW_TITLE)
        .menu(tray_menu(shared.autostart(), shared.language()));

    let slot_cb = Arc::clone(&slot);
    let shared_cb = Arc::clone(&shared);
    let app = handle.clone();

    let created = Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token } => match token {
            Some(token) => app.activate(token),
            None => app.open(),
        },
        TrayEvent::MenuOpened => {
            if let Ok(guard) = slot_cb.lock()
                && let Some(tray) = guard.as_ref()
            {
                tray.set_menu(tray_menu(shared_cb.autostart(), shared_cb.language()));
            }
        }
        TrayEvent::Menu(id) => match id.as_str() {
            "show" => app.open(),
            "check-updates" => {
                // Self-update check (AppWatch's own binary): opens the
                // self-update dialog and runs the feed check there.
                app.update(|s, _tx| {
                    s.dispatch(HostCommand::SelfUpdateCheck);
                });
            }
            "toggle-autostart" => {
                app.update(|s, _tx| {
                    s.dispatch(HostCommand::SettingsSave {
                        language: None,
                        theme: None,
                        auto_check_enabled: None,
                        auto_apply_updates: None,
                        check_interval_hours: None,
                        install_root: None,
                        github_token: None,
                        show_onboarding: None,
                        toast_notifications_enabled: None,
                        sound_effects_enabled: None,
                        auto_refresh_icons: None,
                        autostart_enabled: Some(!s.autostart_enabled),
                        strict_verification: None,
                        vt_check_enabled: None,
                        vt_api_key: None,
                        self_update_install_on_quit: None,
                    });
                });
            }
            "exit" => app.quit(),
            _ => {}
        },
        _ => {}
    });

    match created {
        Ok(tray) => {
            // Replace any previous icon. The old one must drop here, *outside*
            // the slot lock: dropping a tray joins its worker thread, which may
            // be inside the MenuOpened handler waiting for this same lock.
            let previous = slot.lock().ok().and_then(|mut g| g.replace(tray));
            drop(previous);
            true
        }
        Err(_) => false,
    }
}
