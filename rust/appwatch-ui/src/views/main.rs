//! Main view - shell navigation (9 sections + App Details + Onboarding) and modal layer.
//! Ported from C# AppWatch.App.Views.MainWindow, MainViewModel.

use crate::AppState;
use crate::components::ui;
use crate::views::{
    about, app_details, catalog, dialogs, history, onboarding, package_tools, settings,
    tracked_apps, updates, winget,
};
use rune::{Cx, El, ScrollSpec, col, text};

/// Main shell view with sidebar navigation, scrollable content area and modal overlays.
pub fn main_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    // Overlay layer shared by every view and the dialog stack: rune-kit overlays
    // (Menu, Select, Popover, …) return their trigger in place and push their floating
    // surface here; `rune_kit::root` mounts it above the whole shell at the end.
    let mut overlays: Vec<El> = Vec::new();

    let content = match s.active_tab {
        0 => tracked_apps::tracked_apps_view(s, cx, &mut overlays),
        1 => updates::updates_view(s, cx),
        2 => catalog::catalog_view(s, cx),
        3 => winget::winget_view(s, cx),
        4 => settings::settings_view(s, cx),
        5 => package_tools::package_tools_view(s, cx),
        6 => history::history_view(s, cx),
        7 => about::about_view(s, cx),
        8 => app_details::app_details_view(s, cx),
        9 => onboarding::onboarding_view(s, cx),
        _ => about::about_view(s, cx),
    };

    // Titlebar band — declared in main.rs via `App::titlebar(Titlebar::new(36.0))`.
    // Rune draws the caption buttons (minimize/maximize/close) and keeps window
    // drag, Aero Snap, snap layouts and Alt+Space; `chrome_insets` reserves the
    // space the buttons take, so the title clears them automatically.
    let title_bar = rune_kit::shell::WindowTitlebar::from_insets(cx.chrome_insets())
        .key("appwatch-titlebar")
        .title(format!("{} • {}", s.t("app.title"), s.t("app.subtitle")))
        .fill(t.card)
        .build(&k);

    // Compact sidebar — the standard rune-kit source list (`shell::Sidebar`):
    // one Tab stop, Up/Down/Home/End navigation, selection highlight and scroll
    // fade, instead of a hand-rolled column of pressed-state buttons.
    // Full navigation: 8 main items (App Details and Onboarding are accessed
    // contextually, not from the sidebar).
    // NOTE: tab indices must match the `content` match above and the scenes
    // in main.rs — Package Tools is tab 5, History is tab 6, About is tab 7
    // (a previous miswire pointed History at tab 5, opening Package Tools).
    let nav_icons: [(&str, &str, &'static rune::Icon, usize); 8] = [
        ("nav.apps", "nav-apps", &rune_theme_opencode::icons::CUBE, 0),
        (
            "nav.updates",
            "nav-updates",
            &rune_theme_opencode::icons::OUTLINE_LIST_CHANGELOG,
            1,
        ),
        (
            "nav.catalog",
            "nav-catalog",
            &rune_theme_opencode::icons::ARCHIVE,
            2,
        ),
        (
            "nav.winget",
            "nav-winget",
            &rune_theme_opencode::icons::TERMINAL,
            3,
        ),
        (
            "nav.settings",
            "nav-settings",
            &rune_theme_opencode::icons::SETTINGS_GEAR,
            4,
        ),
        (
            "nav.package_tools",
            "nav-package-tools",
            &rune_theme_opencode::icons::DOWNLOAD,
            5,
        ),
        ("nav.history", "nav-history", &rune_kit::glyphs::CLOCK, 6),
        (
            "nav.about",
            "nav-about",
            &rune_theme_opencode::icons::HELP,
            7,
        ),
    ];
    let mut sidebar = rune_kit::shell::Sidebar::new().label(s.t("nav.sidebar_label"));
    for (key, nav_key, icon, tab) in nav_icons {
        let active = s.active_tab == tab;
        sidebar = sidebar.child(
            rune_kit::shell::SidebarRow::new(s.t(key))
                .icon(icon)
                .selected(active)
                .on_select(move |s: &mut AppState, _| {
                    s.active_tab = tab;
                    s.dialog = None;
                })
                .build(&k)
                .key(nav_key),
        );
    }

    // Status bar in the sidebar footer slot.
    let status_text = s
        .status_message
        .clone()
        .unwrap_or_else(|| s.t("app.subtitle"));
    let busy = if s.is_busy {
        format!("… {status_text}")
    } else {
        status_text
    };
    sidebar = sidebar.footer(text(busy).key("status-message").font(ui::CAPTION).color(
        if s.is_busy {
            rune::tok::accent(3, is_dark)
        } else {
            t.text_secondary
        },
    ));
    let sidebar = col()
        .w(160.0)
        .h_full()
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(sidebar.build(&k));

    // Scrollable content area (more compact)
    let scroll = col()
        .key("content-scroll")
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .padding(16.0)
        .gap(12.0)
        .child(content);

    // Main layout: title bar at top, then sidebar + content
    let base = rune::col()
        .w_full()
        .h_full()
        .fill(t.bg)
        .gap(0.0)
        .child(title_bar)
        .child(
            rune::row()
                .w_full()
                .grow(1.0)
                .gap(0.0)
                .child(sidebar)
                .child(scroll),
        );

    // Modal dialogs join the same overlay layer above the whole shell.
    dialogs::dialog_layer(s, &k, is_dark, &t, &mut overlays);
    rune_kit::root(base, overlays)
}
