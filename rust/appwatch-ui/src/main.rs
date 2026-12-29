//! AppWatch UI entry point — Rune app bootstrap.
//! Pattern follows anomalyco/opencode desktop (same author, same Rune rev):
//! the full `rune::App` host (not the lean `rune::run` flat-core runner).

#![windows_subsystem = "windows"]

use std::sync::Arc;

use appwatch_ui::tray::{self, TrayShared, TraySlot};
use appwatch_ui::{AppState, Tab, views::main_view};
use rune::AppSpec;

fn main() {
    // Windows installer/uninstaller CLI interception for `rune bundle --format
    // win-setup`: double-clicked `RNWINSETUP_V1` setup overlay, `--install-windows`,
    // `--uninstall` and the detached `--uninstall-cleanup` helper. Runs BEFORE
    // the single-instance mutex (an install must not be blocked by a running
    // AppWatch) and before any GUI/storage init; on a normal app launch it
    // returns immediately without touching the callbacks. Referencing it also
    // embeds the `RNWININSTALL_V1` marker that `rune bundle` checks for.
    #[cfg(windows)]
    rune_update::win_install::cli::run_if_asked_with_product(
        || {
            Some(
                rune_update::win_install::product::ProductSpec::new(
                    "AppWatch",
                    "com.appwatch.desktop",
                    "appwatch-ui.exe",
                    env!("CARGO_PKG_VERSION"),
                )
                .with_homepage("https://github.com/skllfi2/AppWatch-Rust"),
            )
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
    );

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
                s.dialog = Some(appwatch_ui::DialogState::add_app());
            }),
        ],
        // OpenCode's embedded fonts: Inter Variable + IBM Plex Mono (rune-theme-opencode).
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        ..AppSpec::new("AppWatch", (1200.0, 800.0), AppState::load, main_view)
    };

    // Custom titlebar band (36pt): the native Windows frame is removed, Rune
    // draws the min/max/close caption buttons and keeps resize edges, Aero
    // Snap, snap layouts and Alt+Space. The view renders the band with
    // `rune_kit::shell::WindowTitlebar::from_insets(cx.chrome_insets())`.
    let mut app = rune::App::new(spec)
        .color_scheme(rune::ColorScheme::System)
        .titlebar(rune::Titlebar::new(36.0));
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
            app = app.keep_running();
        }
    }

    app.run();
}
