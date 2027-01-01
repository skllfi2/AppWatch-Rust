//! AppWatch UI entry point — Rune app bootstrap.
//! Pattern follows anomalyco/opencode desktop (same author, same Rune rev):
//! the full `rune::App` host (not the lean `rune::run` flat-core runner).

#![windows_subsystem = "windows"]

use std::sync::Arc;

use appwatch_ui::tray::{self, TrayShared, TraySlot};
use appwatch_ui::{AppState, HostCommand, Tab, updater, views::main_view};
use rune::AppSpec;
#[cfg(target_os = "windows")]
use rune::WindowOptions;
#[cfg(windows)]
use rune_update::apply::{ApplyHostConfig, run_if_asked_with};
#[cfg(windows)]
use rune_update::win_install::cli::{WinInstallHostOptions, run_if_asked_with_options};
#[cfg(windows)]
use rune_update::win_install::ui::InstallUiText;
#[cfg(windows)]
use rune_update::windows::supervisor::SupervisorConfig;

/// Ctrl+1..8 jump to the sidebar tabs, Ctrl+9 opens App Details, Ctrl+R
/// re-checks every tracked app, Escape closes the topmost dialog or menu.
/// (Shortcut pattern from Zapret GUI — same rune stack.)
fn on_key(s: &mut AppState, ev: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    use rune::Key;
    const DIGIT_TABS: [Tab; 8] = [
        Tab::Apps,
        Tab::Updates,
        Tab::Catalog,
        Tab::Winget,
        Tab::Settings,
        Tab::PackageTools,
        Tab::History,
        Tab::About,
    ];
    for (i, tab) in DIGIT_TABS.iter().enumerate() {
        if ev.is_command(char::from(b'1' + i as u8)) {
            s.active_tab = *tab;
            s.close_dialog();
            tx.instant();
            return true;
        }
    }
    if ev.is_command('9') {
        s.active_tab = Tab::AppDetails;
        tx.instant();
        return true;
    }
    if ev.is_command('r') {
        s.dispatch(HostCommand::CheckAllUpdates);
        tx.instant();
        return true;
    }
    if ev.is_command('k') {
        // Command palette (anomaly-rune-ui), mounted from views::main.
        s.palette.toggle();
        tx.instant();
        return true;
    }
    if ev.key == Key::Escape {
        // Close the topmost transient layer first.
        if s.dialog.is_some() {
            s.close_dialog();
        } else if s.card_menu_open.is_some() {
            s.card_menu_open = None;
        } else if s.header_menu_open {
            s.header_menu_open = false;
        } else {
            return false;
        }
        tx.instant();
        return true;
    }
    false
}

/// Ctrl+Alt+T: cycle the appearance — shared helper so the palette command
/// does exactly the same thing.
fn global_toggle_theme(s: &mut AppState, _tx: &mut rune::Tx) {
    s.cycle_theme();
}

/// Localized installer/uninstaller UI text for the `win-setup` progress
/// window. Reads the persisted language from `config.json` if present
/// (English otherwise) — the interception runs before GUI init, so we parse
/// the config file directly rather than going through `AppState`.
#[cfg(windows)]
fn installer_ui_text() -> InstallUiText {
    use std::collections::HashMap;
    let exe_dir = match std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
    {
        Some(d) => d,
        _ => std::env::current_dir().unwrap_or_default(),
    };
    let lang = appwatch_core::app_paths::AppPaths::resolve(&exe_dir)
        .ok()
        .and_then(|paths| std::fs::read_to_string(&paths.config_file).ok())
        .and_then(|contents| serde_json::from_str::<HashMap<String, String>>(&contents).ok())
        .and_then(|m| m.get("language").cloned())
        .unwrap_or_else(|| "en".to_owned());
    let ru = lang == "ru";
    let t = |en: &str, ru_text: &str| -> String {
        if ru {
            ru_text.to_owned()
        } else {
            en.to_owned()
        }
    };
    InstallUiText::default()
        .title(t("AppWatch Setup", "Установка AppWatch"))
        .verifying(t(
            "Verifying AppWatch installer…",
            "Проверка установщика AppWatch…",
        ))
        .closing_running(t(
            "Closing running AppWatch…",
            "Закрытие запущенного AppWatch…",
        ))
        .extracting(t("Extracting AppWatch…", "Извлечение AppWatch…"))
        .installing(t("Installing AppWatch…", "Установка AppWatch…"))
        .uninstalling(t("Uninstalling AppWatch…", "Удаление AppWatch…"))
        .error_title(t("AppWatch Setup", "Установка AppWatch"))
}

/// The persisted «Windows 11 Style» flag, read before the GUI init so the
/// window can request the Mica backdrop AT CREATION (the `init` closure's
/// `AppState::load` runs later, and the window options are fixed by then).
/// Same pre-init config read as [`installer_ui_text`]; a missing or corrupt
/// file falls back to `false` (the standard theme), exactly like the state
/// load. The single-instance mutex makes the two reads consistent in practice.
#[cfg(target_os = "windows")]
fn persisted_win11_style() -> bool {
    let exe_dir = match std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
    {
        Some(d) => d,
        _ => std::env::current_dir().unwrap_or_default(),
    };
    appwatch_core::app_paths::AppPaths::resolve(&exe_dir)
        .ok()
        .and_then(|paths| std::fs::read_to_string(&paths.config_file).ok())
        .and_then(|contents| {
            serde_json::from_str::<appwatch_core::models::AppConfig>(&contents).ok()
        })
        .map(|config| config.win11_style)
        .unwrap_or(false)
}

fn main() {
    // Windows installer/uninstaller CLI interception for `rune bundle --format
    // win-setup`: double-clicked `RNWINSETUP_V1` setup overlay, `--install-windows`,
    // `--uninstall` and the detached `--uninstall-cleanup` helper. Runs BEFORE
    // the single-instance mutex (an install must not be blocked by a running
    // AppWatch) and before any GUI/storage init; on a normal app launch it
    // returns immediately without touching the callbacks. Referencing it also
    // embeds the `RNWININSTALL_V1` marker that `rune bundle` checks for.
    #[cfg(windows)]
    {
        // Localized installer/uninstaller UI text. Read the persisted language
        // from config.json if present (English otherwise) so the progress
        // window speaks the user's language before the GUI loads.
        let ui_text = installer_ui_text();

        // before_remove: when --purge is passed, delete AppWatch user data
        // (data_root + config_directory) in addition to the install root.
        // Runs in the detached --uninstall-cleanup helper once ownership is
        // verified and no app copy is under root — errors there never block
        // uninstall (rune-update logs and ignores them).
        let before_remove = Arc::new(
            move |ctx: &rune_update::win_install::cli::UninstallContext<'_>| {
                if ctx.purge
                    && let Some(exe_dir) = std::env::current_exe()
                        .ok()
                        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
                    && let Ok(paths) = appwatch_core::app_paths::AppPaths::resolve(&exe_dir)
                {
                    let _ = std::fs::remove_dir_all(&paths.data_root);
                    let _ = std::fs::remove_dir_all(&paths.config_directory);
                }
                Ok(())
            },
        );

        run_if_asked_with_options(
            || {
                // Protect the user's data/config directories from ever being
                // install destinations or staged-swap targets (pattern: Zapret GUI).
                let exe_dir = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|p| p.to_path_buf()))
                    .unwrap_or_default();
                let mut spec = rune_update::win_install::product::ProductSpec::new(
                    "AppWatch",
                    "com.appwatch.desktop",
                    "appwatch-ui.exe",
                    env!("CARGO_PKG_VERSION"),
                )
                .with_homepage("https://github.com/skllfi2/AppWatch-Rust");
                if let Ok(paths) = appwatch_core::app_paths::AppPaths::resolve(&exe_dir) {
                    spec = spec.with_protected_data_dirs(vec![
                        paths.config_directory.clone(),
                        paths.data_root.clone(),
                    ]);
                }
                Some(spec)
            },
            || {
                // App data root, offered to `--uninstall --purge`.
                let exe_dir = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|p| p.to_path_buf()))
                    .unwrap_or_default();
                Some(
                    appwatch_core::app_paths::AppPaths::resolve(&exe_dir)
                        .map(|p| p.data_root)
                        .unwrap_or_default(),
                )
            },
            WinInstallHostOptions::new()
                .with_ui_text(ui_text)
                .with_before_remove(before_remove),
        );
    }

    // `--apply-update` supervisor handoff: the staged update swap + relaunch.
    // Runs before the single-instance mutex so an update-initiated relaunch is
    // never blocked by a running instance, and before any GUI/storage init.
    #[cfg(windows)]
    {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_default();
        let exe_dir_for_product = exe_dir.clone();
        run_if_asked_with(
            ApplyHostConfig::new(move || {
                appwatch_core::app_paths::AppPaths::resolve(&exe_dir)
                    .map(|p| p.data_root)
                    .ok()
            })
            .with_windows(move || SupervisorConfig {
                companion_dll: None,
                product: Some(appwatch_infra::updater::product_spec(&exe_dir_for_product)),
                registry_base: None,
                ..SupervisorConfig::default()
            }),
        );
    }

    // Establish per-monitor DPI awareness BEFORE winit/tao query the monitor
    // scale (see appwatch_platform::hidpi — tao's V2-context bug opens the
    // window at physical size on 125–150% displays). Borrowed from Zapret GUI.
    #[cfg(windows)]
    appwatch_platform::hidpi::establish_process_dpi_awareness();

    // Structured logging — opt-in via RUST_LOG (e.g. `RUST_LOG=info`);
    // stderr-only, release builds attach no console.
    env_logger::init();
    log::info!("AppWatch {} starting", env!("CARGO_PKG_VERSION"));

    // Give the process its toast identity (AppUserModelID) before any window
    // opens, so rune-notify toasts post under "AppWatch" on Windows and are a
    // no-op elsewhere.
    let _ = rune_notify::register(&rune_notify::Identity::new(tray::TRAY_APP_ID, "AppWatch"));

    // Single instance: a second launch focuses the running instance's window
    // (restoring it if it was closed into the tray) instead of starting a
    // duplicate process. The first instance holds the mutex for its whole
    // lifetime.
    #[cfg(windows)]
    {
        match appwatch_platform::single_instance::SingleInstance::acquire() {
            Ok(guard) => std::mem::forget(guard),
            Err(()) => {
                appwatch_platform::single_instance::focus_window_by_title(tray::APP_WINDOW_TITLE);
                return;
            }
        }
    }

    let spec = AppSpec::<AppState> {
        scenes: &[
            ("default", |_| {}),
            // Explicit apps scene: `default` lands on onboarding for a fresh
            // config (init sets Tab::Onboarding when show_onboarding), so the
            // primary view needs its own scene for headless render checks.
            ("apps", |s| s.active_tab = Tab::Apps),
            ("updates", |s| s.active_tab = Tab::Updates),
            ("catalog", |s| s.active_tab = Tab::Catalog),
            ("winget", |s| s.active_tab = Tab::Winget),
            ("settings", |s| s.active_tab = Tab::Settings),
            ("package-tools", |s| s.active_tab = Tab::PackageTools),
            ("history", |s| s.active_tab = Tab::History),
            ("about", |s| s.active_tab = Tab::About),
            ("app-details", |s| s.active_tab = Tab::AppDetails),
            ("onboarding", |s| s.active_tab = Tab::Onboarding),
            ("add-app-dialog", |s| {
                s.open_dialog(appwatch_ui::DialogState::add_app());
            }),
        ],
        // OpenCode's embedded fonts: Inter Variable + IBM Plex Mono (rune-theme-opencode).
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        on_key: Some(on_key),
        #[cfg(windows)]
        // Self-update service lifecycle: start with the app's Waker, drain
        // worker messages every frame.
        setup: Some(updater::setup),
        poll: Some(updater::poll_frame),
        ..AppSpec::new("AppWatch", (1200.0, 800.0), AppState::load, main_view)
    };

    // Custom titlebar band (36pt): the native Windows frame is removed, Rune
    // draws the min/max/close caption buttons and keeps resize edges, Aero
    // Snap, snap layouts and Alt+Space. The view renders the band with
    // `rune_kit::shell::WindowTitlebar::from_insets(cx.chrome_insets())`.
    #[allow(unused_mut)] // the Windows block below mutates it; non-Windows does not
    let mut app = rune::App::new(spec)
        .color_scheme(rune::ColorScheme::System)
        .titlebar(rune::Titlebar::new(36.0))
        // Ctrl+Alt+T theme cycle works even when the app is in the tray.
        .global_shortcut("ctrl+alt+t", global_toggle_theme)
        // Open centered in the work area instead of wherever the window
        // manager drops a new window.
        .centered();

    // Windows «Windows 11 Style» (Fluent / Mica): the window is created
    // transparent from the start so toggling the style in Settings never
    // recreates the HWND — flipping the flag is a pure DWM attribute change
    // (`Tx::set_window_backdrop`) plus a palette swap in the view, both
    // instant. With the style off the view paints the standard opaque theme
    // over the transparent surface, so the window looks exactly like a plain
    // opaque one. Rune owns the whole platform half: the DirectComposition
    // swap chain, `DWMWA_SYSTEMBACKDROP_TYPE`, the dark-mode tint sync and
    // the opaque fallback on systems that cannot draw the material. The
    // backdrop itself comes from the shared `win11::requested_backdrop` so
    // the startup request and the Settings hot-toggle can never drift apart.
    #[cfg(target_os = "windows")]
    {
        app = app.window_options(WindowOptions::default().transparent(true));
        if persisted_win11_style() {
            app = app.window_backdrop(appwatch_ui::win11::requested_backdrop(true));
        }
    }

    // `App::on_quit_cleanup` — passive install-on-quit before the process
    // exits (spawns the `--apply-update` helper and waits for the handoff).
    #[cfg(windows)]
    let mut app = app.on_quit_cleanup(std::time::Duration::from_secs(15), updater::quit_cleanup);

    let handle = app.handle();

    // Tray state shared with the icon's thread: the live icon slot (Settings →
    // show/hide) and the menu's autostart/language mirror.
    let tray_slot: TraySlot = Arc::new(std::sync::Mutex::new(None));
    let tray_shared = Arc::new(TrayShared::default());
    #[cfg(windows)]
    let tray_handle = handle.clone();
    let tray_slot_for_init = Arc::clone(&tray_slot);
    let tray_shared_for_init = Arc::clone(&tray_shared);

    app = app.init(move || {
        let mut state = AppState::load();
        state.app_handle = Some(handle);
        // Config saves go through a latest-wins writer thread from here on —
        // the UI thread never touches the disk for config persistence
        // (headless/tests keep the synchronous path).
        state.start_config_writer();
        state.tray_slot = tray_slot_for_init;
        state.tray_shared = Some(tray_shared_for_init);
        // Apply persisted settings at startup: autostart registry entry, system
        // theme detection, icon extraction, and the background update monitor.
        state.apply_startup();
        // Show onboarding on first launch if enabled.
        if state.show_onboarding {
            state.active_tab = Tab::Onboarding;
        }
        state
    });

    // System tray: rune::Tray runs the icon on its own thread with a hidden
    // Win32 window and a native context menu (Show / Check for updates /
    // Launch at startup / Exit). When the tray is live, closing the main window
    // hides the app into the tray (`keep_running`) instead of exiting; the tray
    // menu quits explicitly. When tray creation fails, the classic behavior
    // (closing the window quits) is kept so the app can never become an
    // invisible zombie without a way out.
    #[cfg(windows)]
    {
        if tray::create_tray(
            tray_handle,
            Arc::clone(&tray_slot),
            Arc::clone(&tray_shared),
        ) {
            log::info!("tray icon live");
            app = app.keep_running();
        } else {
            log::warn!("tray icon unavailable — closing the window will exit");
        }
    }

    app.run();
}
