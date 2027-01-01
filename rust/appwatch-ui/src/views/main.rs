//! Main view - shell navigation (9 sections + App Details + Onboarding) and modal layer.
//! Ported from C# AppWatch.App.Views.MainWindow, MainViewModel.

use crate::components::ui;
use crate::views::{
    about, app_details, catalog, dialogs, history, onboarding, package_tools, palette, settings,
    tracked_apps, updates, winget,
};
use crate::{AppState, Tab, UiSound};
use rune::{Color, Cx, El, ScrollSpec, col};

/// Main shell view with sidebar navigation, scrollable content area and modal overlays.
pub fn main_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit_for(s, cx, is_dark);
    // «Windows 11 Style»: the translucent «layer on Mica» layout paints only
    // while the OS actually activated the backdrop (Windows 11 22H2+, hardware
    // GPU, transparent surface) — every other case keeps the standard opaque
    // theme, the safe fallback. The window itself is created transparent from
    // the start (main.rs), so toggling the style never recreates the HWND: the
    // shell swap below is a pure repaint.
    let win11 = ui::win11_active(s, cx);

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

    // Titlebar band — declared in main.rs via `App::titlebar(Titlebar::new(36.0))`.
    // Rune draws the caption buttons (minimize/maximize/close) and keeps window
    // drag, Aero Snap, snap layouts and Alt+Space; `chrome_insets` reserves the
    // space the buttons take, so the title clears them automatically.
    // The leading slot carries the sidebar collapse toggle (OpenCode style,
    // borrowed from Zapret GUI); the chevron points where the sidebar goes.
    // ZYD's glyphs (borrowed from the Zapret GUI shell): the panel icon
    // LAYOUT_LEFT_FULL while open ("hide"), the outline LAYOUT_LEFT while
    // collapsed ("show") — the same pair OpenCode Desktop's Windows row uses.
    let sidebar_toggle = rune_kit::IconButton::new(if s.sidebar_open {
        &rune_theme_opencode::icons::LAYOUT_LEFT_FULL
    } else {
        &rune_theme_opencode::icons::LAYOUT_LEFT
    })
    .variant(rune_kit::IconButtonVariant::Ghost)
    .label(s.t("nav.sidebar_toggle"))
    .help(s.t("nav.sidebar_toggle"))
    .on_press(|s: &mut AppState| {
        s.sidebar_open = !s.sidebar_open;
    })
    .build(&k);
    // Win11: the window root carries the ground wash (see `base_fill` below),
    // so the titlebar band only needs to stay transparent — the ground shows
    // through it, exactly over the Mica material (the standard theme keeps the
    // dense card fill).
    let title_fill = if win11 { Color::TRANSPARENT } else { t.card };
    let title_bar = rune_kit::shell::WindowTitlebar::from_insets(cx.chrome_insets())
        .key("appwatch-titlebar")
        .title(format!("{} • {}", s.t("app.title"), s.t("app.subtitle")))
        .fill(title_fill)
        .leading(sidebar_toggle);
    let title_bar = title_bar.build(&k);

    // Compact sidebar — the standard rune-kit source list (`shell::Sidebar`):
    // one Tab stop, Up/Down/Home/End navigation, selection highlight and scroll
    // fade, instead of a hand-rolled column of pressed-state buttons.
    // Full navigation: the 8 `Tab::SIDEBAR` items (App Details and Onboarding
    // are accessed contextually, not from the sidebar). Tab wiring is typed —
    // the old numeric miswire ("History → tab 5") is a compile error now.
    // Main navigation — the working set. Settings / History / About live in
    // the sidebar footer (a bottom section below the scrolling list), the way
    // desktop shells park secondary destinations away from daily drivers.
    let nav_icons: [(&str, &str, &'static rune::Icon, Tab); 5] = [
        (
            "nav.apps",
            "nav-apps",
            &rune_theme_opencode::icons::CUBE,
            Tab::Apps,
        ),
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
            "nav.package_tools",
            "nav-package-tools",
            &rune_theme_opencode::icons::DOWNLOAD,
            Tab::PackageTools,
        ),
    ];
    let bottom_nav: [(&str, &str, &'static rune::Icon, Tab); 3] = [
        (
            "nav.settings",
            "nav-settings",
            &rune_theme_opencode::icons::SETTINGS_GEAR,
            Tab::Settings,
        ),
        (
            "nav.history",
            "nav-history",
            &rune_kit::glyphs::CLOCK,
            Tab::History,
        ),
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
                    // Navigation activation: invoke sound unless the
                    // selection also closes a dialog (Hide covers it).
                    let had_dialog = s.dialog.is_some();
                    s.active_tab = tab;
                    s.close_dialog();
                    if !had_dialog {
                        s.ui_sound(UiSound::Invoke);
                    }
                })
                .build(&k)
                .key(nav_key),
        );
    }
    // Bottom section: a divider plus the secondary destinations, pinned below
    // the scrolling list (Sidebar::footer renders under the scroll viewport).
    sidebar = sidebar.footer(ui::divider(&k));
    for (key, nav_key, icon, tab) in bottom_nav {
        let active = s.active_tab == tab;
        sidebar = sidebar.footer(
            rune_kit::shell::SidebarRow::new(s.t(key))
                .icon(icon)
                .selected(active)
                .on_select(move |s: &mut AppState, _| {
                    // Navigation activation: invoke sound unless the
                    // selection also closes a dialog (Hide covers it).
                    let had_dialog = s.dialog.is_some();
                    s.active_tab = tab;
                    s.close_dialog();
                    if !had_dialog {
                        s.ui_sound(UiSound::Invoke);
                    }
                })
                .build(&k)
                .key(nav_key),
        );
    }

    // The sidebar footer status channel was removed (it read as technical
    // noise for ordinary users) — results surface as toasts via
    // `AppState::notify`, long operations as page-level busy banners and
    // per-app progress blocks.
    // Collapsible sidebar — session-only state flipped by the titlebar
    // toggle (persisting it would need an AppConfig field).
    // Win11: the sidebar is transparent too — the root's ground wash shows
    // through it over the material; the standard theme keeps the dense card
    // fill.
    let sidebar_fill = if win11 { Color::TRANSPARENT } else { t.card };
    let sidebar_col = if s.sidebar_open {
        Some(
            col()
                .w(160.0)
                .h_full()
                .fill(sidebar_fill)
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
    // Win11: the content panel is a thin veil over the root's ground (which
    // itself is a whisper over the Mica material) — the Win11 pattern of the
    // material behind the whole window with dense cards on top; the panel reads
    // ≈ 0.85 × the ground, the ZYD-verified compositing.
    if win11 {
        content_col = content_col.fill(crate::win11::panel_wash(is_dark));
    }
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
    // Win11: the window root is the ground — a whisper of white over the whole
    // Mica material (titlebar and sidebar stay transparent above it, the
    // content panel adds its thin veil on top: panel ≈ 0.85 × ground, the
    // ZYD-verified compositing). The standard theme keeps the opaque `t.bg`.
    let base_fill = if win11 {
        crate::win11::ground(is_dark)
    } else {
        t.bg
    };
    let base = rune::col()
        .w_full()
        .h_full()
        .fill(base_fill)
        .gap(0.0)
        .child(title_bar)
        .child(body_row.child(scroll));

    // Modal dialogs and the command palette (Ctrl+K) join the same overlay
    // layer above the whole shell.
    dialogs::dialog_layer(s, &k, is_dark, &t, &mut overlays);
    // The palette carries the Win11 kit while the style paints, the standard
    // one otherwise.
    let paint = if win11 {
        crate::win11::paint(is_dark, cx)
    } else {
        anomaly_rune_ui::Paint::from_cx(cx, Some(is_dark), anomaly_rune_ui::DensityProfile::Utility)
    };
    palette::mount(s, paint, &mut overlays);
    rune_kit::root(base, overlays)
}
