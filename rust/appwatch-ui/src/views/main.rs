//! Main view - shell navigation (9 sections + App Details + Onboarding) and modal layer.
//! Ported from C# AppWatch.App.Views.MainWindow, MainViewModel.

use crate::AppState;
use crate::components::ui;
use crate::views::{
    about, app_details, catalog, dialogs, history, onboarding, package_tools, settings,
    tracked_apps, updates, winget,
};
use rune::{Cx, El, ScrollSpec, col, text};
use rune_kit::ButtonVariant;

/// Main shell view with sidebar navigation, scrollable content area and modal overlays.
pub fn main_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let content = match s.active_tab {
        0 => tracked_apps::tracked_apps_view(s, cx),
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

    // Simplified navigation: 6 main items instead of 10
    // App Details and Onboarding are accessed contextually, not from sidebar
    let nav_items: [(&str, &str, usize); 6] = [
        ("nav.apps", "nav-apps", 0),
        ("nav.updates", "nav-updates", 1),
        ("nav.catalog", "nav-catalog", 2),
        ("nav.winget", "nav-winget", 3),
        ("nav.settings", "nav-settings", 4),
        ("nav.history", "nav-history", 5),
    ];

    // Custom title bar (replaces system frame)
    // Note: System frame may still be visible depending on Rune configuration
    let title_bar = col()
        .w_full()
        .h(36.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .items_center()
        .px(12.0)
        .child(
            rune::row()
                .w_full()
                .h_full()
                .items_center()
                .gap(8.0)
                .child(
                    text(s.t("app.title"))
                        .font(ui::CARD_TITLE)
                        .color(t.text),
                )
                .child(
                    text("•")
                        .font(ui::CAPTION)
                        .color(t.text_secondary),
                )
                .child(
                    text(s.t("app.subtitle"))
                        .font(ui::CAPTION)
                        .color(t.text_secondary),
                ),
        );

    // Compact sidebar (narrower, no title)
    let mut sidebar = col()
        .w(160.0)
        .h_full()
        .fill(t.card)
        .border(1.0, t.card_border)
        .padding(6.0)
        .gap(1.0)
        .pt(6.0);

    for (key, nav_key, tab) in nav_items {
        let active = s.active_tab == tab;
        let variant = if active {
            ButtonVariant::Neutral
        } else {
            ButtonVariant::Ghost
        };
        sidebar = sidebar.child(
            ui::button(s.t(key), variant, &k)
                .pressed(active)
                .on_press(move |s: &mut AppState| {
                    s.active_tab = tab;
                    s.dialog = None;
                })
                .build(&k)
                .key(nav_key)
                .w_full(),
        );
    }

    // Status bar at the bottom of the sidebar.
    let status_text = s
        .status_message
        .clone()
        .unwrap_or_else(|| s.t("app.subtitle"));
    let busy = if s.is_busy {
        format!("… {status_text}")
    } else {
        status_text
    };
    sidebar = sidebar.child(
        col().grow(1.0).w_full().justify_end().child(
            text(busy)
                .key("status-message")
                .font(ui::CAPTION)
                .color(if s.is_busy {
                    rune::tok::accent(3, is_dark)
                } else {
                    t.text_secondary
                }),
        ),
    );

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

    // Modal dialogs are mounted as an overlay layer above the whole shell.
    let mut overlays: Vec<El> = Vec::new();
    dialogs::dialog_layer(s, &k, is_dark, &t, &mut overlays);
    rune_kit::root(base, overlays)
}
