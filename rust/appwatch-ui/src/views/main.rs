//! Main view - shell navigation (9 sections + App Details + Onboarding) and modal layer.
//! Ported from C# AppWatch.App.Views.MainWindow, MainViewModel.

use crate::{AppState, Tab};
use crate::components::ui;
use crate::views::{
    about, app_details, catalog, dialogs, history, onboarding, package_tools, palette, settings,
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
        Tab::Apps => tracked_apps::tracked_apps_view(s, cx, &mut overlays),
        Tab::Updates => updates::updates_view(s, cx),
        Tab::Catalog => catalog::catalog_view(s, cx),
        Tab::Winget => winget::winget_view(s, cx),
        Tab::Settings => settings::settings_view(s, cx),
        Tab::PackageTools => package_tools::package_tools_view(s, cx),
        Tab::History => history::history_view(s, cx),
        Tab::About => about::about_view(s, cx),
        Tab::AppDetails => app_details::app_details_view(s, cx),
        Tab::Onboarding => onboarding::onboarding_view(s, cx),
    };

    // Status line — computed once, shown in the sidebar footer, and mirrored
    // into the titlebar center when the sidebar is collapsed.
    let status_text = s
        .status_message
        .clone()
        .unwrap_or_else(|| s.t("app.subtitle"));
    let busy = if s.is_busy {
        format!("… {status_text}")
    } else {
        status_text
    };
    let status_color = if s.is_busy { k.c.text_accent } else { t.text_secondary };

    // Titlebar band — declared in main.rs via `App::titlebar(Titlebar::new(36.0))`.
    // Rune draws the caption buttons (minimize/maximize/close) and keeps window
    // drag, Aero Snap, snap layouts and Alt+Space; `chrome_insets` reserves the
    // space the buttons take, so the title clears them automatically.
    // The leading slot carries the sidebar collapse toggle (OpenCode style,
    // borrowed from Zapret GUI); the chevron points where the sidebar goes.
    let sidebar_toggle = rune_kit::IconButton::new(if s.sidebar_open {
        &rune_theme_opencode::icons::CHEVRON_LEFT
    } else {
        &rune_theme_opencode::icons::CHEVRON_RIGHT
    })
    .variant(rune_kit::IconButtonVariant::Ghost)
    .label(s.t("nav.sidebar_toggle"))
    .help(s.t("nav.sidebar_toggle"))
    .on_press(|s: &mut AppState| {
        s.sidebar_open = !s.sidebar_open;
    })
    .build(&k);
    let mut title_bar = rune_kit::shell::WindowTitlebar::from_insets(cx.chrome_insets())
        .key("appwatch-titlebar")
        .title(format!("{} • {}", s.t("app.title"), s.t("app.subtitle")))
        .fill(t.card)
        .leading(sidebar_toggle);
    if !s.sidebar_open {
        // The sidebar footer is hidden while collapsed — keep the status
        // visible by mirroring it into the titlebar center.
        title_bar = title_bar.center(
            text(busy.clone())
                .key("titlebar-status")
                .font(ui::CAPTION)
                .color(status_color),
        );
    }
    let title_bar = title_bar.build(&k);

    // Compact sidebar — the standard rune-kit source list (`shell::Sidebar`):
    // one Tab stop, Up/Down/Home/End navigation, selection highlight and scroll
    // fade, instead of a hand-rolled column of pressed-state buttons.
    // Full navigation: the 8 `Tab::SIDEBAR` items (App Details and Onboarding
    // are accessed contextually, not from the sidebar). Tab wiring is typed —
    // the old numeric miswire ("History → tab 5") is a compile error now.
    let nav_icons: [(&str, &str, &'static rune::Icon, Tab); 8] = [
        ("nav.apps", "nav-apps", &rune_theme_opencode::icons::CUBE, Tab::Apps),
        (
            "nav.updates",
            "nav-updates",
            &rune_theme_opencode::icons::OUTLINE_LIST_CHANGELOG,
            Tab::Updates,
        ),
        (
            "nav.catalog",
            "nav-catalog",
            &rune_theme_opencode::icons::ARCHIVE,
            Tab::Catalog,
        ),
        (
            "nav.winget",
            "nav-winget",
            &rune_theme_opencode::icons::TERMINAL,
            Tab::Winget,
        ),
        (
            "nav.settings",
            "nav-settings",
            &rune_theme_opencode::icons::SETTINGS_GEAR,
            Tab::Settings,
        ),
        (
            "nav.package_tools",
            "nav-package-tools",
            &rune_theme_opencode::icons::DOWNLOAD,
            Tab::PackageTools,
        ),
        ("nav.history", "nav-history", &rune_kit::glyphs::CLOCK, Tab::History),
        (
            "nav.about",
            "nav-about",
            &rune_theme_opencode::icons::HELP,
            Tab::About,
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

    // Status bar in the sidebar footer slot (mirrored into the titlebar when
    // the sidebar is collapsed).
    sidebar = sidebar.footer(
        text(busy)
            .key("status-message")
            .font(ui::CAPTION)
            .color(status_color),
    );
    // Collapsible sidebar — session-only state flipped by the titlebar
    // toggle (persisting it would need an AppConfig field).
    let sidebar_col = if s.sidebar_open {
        Some(
            col()
                .w(160.0)
                .h_full()
                .fill(t.card)
                .border(1.0, t.card_border)
                .child(sidebar.build(&k)),
        )
    } else {
        None
    };

    // Content area. Table-backed tabs (Winget, History) own their scrolling:
    // the table grows into the remaining height and scrolls inside its own
    // viewport, so the page column must NOT add a second one (the old
    // fixed-height table inside a scrolling column gave two scrollbars).
    let table_tab = matches!(s.active_tab, Tab::Winget | Tab::History);
    let mut content_col = col()
        .key("content-scroll")
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0);
    if !table_tab {
        content_col = content_col.scroll(ScrollSpec {
            stick_bottom: false,
        });
    }
    let scroll = content_col.child(content);

    // Main layout: title bar at top, then sidebar + content
    let mut body_row = rune::row().w_full().grow(1.0).gap(0.0);
    if let Some(sb) = sidebar_col {
        body_row = body_row.child(sb);
    }
    let base = rune::col()
        .w_full()
        .h_full()
        .fill(t.bg)
        .gap(0.0)
        .child(title_bar)
        .child(body_row.child(scroll));

    // Modal dialogs and the command palette (Ctrl+K) join the same overlay
    // layer above the whole shell.
    dialogs::dialog_layer(s, &k, is_dark, &t, &mut overlays);
    let paint = anomaly_rune_ui::Paint::from_cx(
        cx,
        Some(is_dark),
        anomaly_rune_ui::DensityProfile::Utility,
    );
    palette::mount(s, paint, &mut overlays);
    rune_kit::root(base, overlays)
}
