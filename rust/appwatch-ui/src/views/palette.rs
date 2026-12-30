//! Command palette (Ctrl+K) — anomaly-rune-ui's `CommandPalette`, pattern
//! borrowed from Zapret GUI (same author, same pinned stack). Items: page
//! navigation, tracked-app jumps and the common commands; the run callback
//! dispatches host commands and closes the palette.

use crate::{AppState, HostCommand, Tab};
use anomaly_rune_ui::{CommandPalette, Paint, PaletteItem};
use rune::{El, Tx};

/// Map a palette page slug to its tab.
fn page_tab(slug: &str) -> Option<Tab> {
    Some(match slug {
        "apps" => Tab::Apps,
        "updates" => Tab::Updates,
        "catalog" => Tab::Catalog,
        "winget" => Tab::Winget,
        "settings" => Tab::Settings,
        "tools" => Tab::PackageTools,
        "history" => Tab::History,
        "about" => Tab::About,
        _ => return None,
    })
}

/// Mount the command palette into the overlay layer when it is open.
pub fn mount(s: &AppState, p: Paint, layer: &mut Vec<El>) {
    if !s.palette.is_open() {
        return;
    }

    let mut items: Vec<PaletteItem> = Vec::new();

    // Page navigation.
    let nav_group = s.t("nav.sidebar_label");
    for (slug, key) in [
        ("apps", "nav.apps"),
        ("updates", "nav.updates"),
        ("catalog", "nav.catalog"),
        ("winget", "nav.winget"),
        ("settings", "nav.settings"),
        ("tools", "nav.package_tools"),
        ("history", "nav.history"),
        ("about", "nav.about"),
    ] {
        items.push(PaletteItem::new(
            format!("page-{slug}"),
            s.t(key),
            nav_group.as_str(),
        ));
    }

    // Tracked apps — jump straight to their details page.
    let apps_group = s.t("tracked.title");
    for app in &s.tracked_apps {
        items.push(PaletteItem::new(
            format!("app-{}", app.name),
            app.name.clone(),
            apps_group.as_str(),
        ));
    }

    // Commands.
    let cmd_group = s.t("palette.group_commands");
    items.push(PaletteItem::new(
        "cmd-check-all",
        s.t("updates.btn_quick_check"),
        cmd_group.as_str(),
    ));
    items.push(PaletteItem::new(
        "cmd-update-all",
        s.t("tracked.btn_update_all"),
        cmd_group.as_str(),
    ));
    items.push(PaletteItem::new(
        "cmd-refresh-icons",
        s.t("settings.refresh_icons_now"),
        cmd_group.as_str(),
    ));
    items.push(PaletteItem::new(
        "cmd-theme",
        s.t("palette.cmd_theme"),
        cmd_group.as_str(),
    ));

    CommandPalette::new(
        &s.palette,
        items,
        |s: &mut AppState| &mut s.palette,
        |s: &mut AppState, id: &str, tx: &mut Tx| {
            if let Some(tab) = id.strip_prefix("page-").and_then(page_tab) {
                s.active_tab = tab;
                s.close_dialog();
            } else if let Some(app_name) = id.strip_prefix("app-") {
                s.dispatch(HostCommand::AppDetails {
                    key: app_name.to_string(),
                });
            } else {
                match id {
                    "cmd-check-all" => {
                        s.dispatch(HostCommand::CheckAllUpdates);
                    }
                    "cmd-update-all" => {
                        s.dispatch(HostCommand::UpdateAll);
                    }
                    "cmd-refresh-icons" => {
                        s.dispatch(HostCommand::SettingsRefreshIconsNow);
                    }
                    "cmd-theme" => s.cycle_theme(),
                    _ => {}
                }
            }
            s.palette.close();
            tx.instant();
        },
    )
    .placeholder(s.t("palette.placeholder"))
    .mount(p, layer);
}
