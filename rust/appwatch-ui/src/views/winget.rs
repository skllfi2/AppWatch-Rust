//! Winget page — scan, search, select and upgrade WinGet packages; install by ID.
//! Ported from C# AppWatch.App.Views.WingetPage.
//!
//! The upgrade list is a standard `rune_kit::Table` (virtualised, sortable,
//! keyboard-navigable columns) instead of a stack of hand-rolled cards.

use crate::components::ui;
use crate::{AppState, HostCommand, WingetUpgrade};
use rune::{Cx, El, col, row};
use rune_kit::{Button, ButtonVariant, Cell, SortDir, Table, TableColumn};
use std::borrow::Cow;

/// Winget view — list available upgrades with selection and install controls.
pub fn winget_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let selected_count = s.winget_upgrades.iter().filter(|u| u.selected).count();
    let has_upgrades = !s.winget_upgrades.is_empty();

    // Grow into the (non-scrolling) page column so the table can take the
    // remaining height; min_h(0) keeps the flex chain bounded.
    let mut container = col().w_full().grow(1.0).min_h(0.0).gap(16.0);

    container = container.child(ui::page_header(
        &t,
        s.t("winget.title"),
        s.t("winget.subtitle"),
    ));

    // Action bar.
    let actions = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(
            Button::new(s.t("winget.btn_scan"))
                .variant(ButtonVariant::Submit)
                .disabled(s.is_busy)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::WingetScan);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("winget.btn_select_all"))
                .variant(ButtonVariant::Outline)
                .disabled(!has_upgrades)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::WingetSelectAll);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("winget.btn_deselect_all"))
                .variant(ButtonVariant::Outline)
                .disabled(!has_upgrades)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::WingetDeselectAll);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("winget.upgrade_selected"))
                .variant(ButtonVariant::Neutral)
                .disabled(s.is_busy || selected_count == 0)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::WingetUpdateSelected);
                })
                .build(&k),
        );
    container = container.child(actions);

    // Page-level progress: while any winget operation runs (scan, install,
    // upgrade), an indeterminate bar with the live status text proves the
    // work is happening here — the sidebar footer alone was easy to miss.
    if let Some(banner) = ui::busy_banner(&s, &k) {
        container = container.child(banner);
    }

    // Counts — the status message lives on the sidebar footer (single channel).
    container = container.child(
        row()
            .w_full()
            .gap(12.0)
            .flex_wrap()
            .items_center()
            .child(ui::stat_card(
                &t,
                &s.t("winget.title"),
                &s.winget_upgrades.len().to_string(),
                Some(&rune_theme_opencode::icons::CUBE),
            ))
            .child(ui::stat_card(
                &t,
                &s.t("winget.col_select"),
                &selected_count.to_string(),
                Some(&rune_kit::glyphs::CHECK),
            )),
    );

    container = container.child(ui::divider(&k));

    // Search + install-by-ID row.
    container = container.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .flex_wrap()
            .child(
                rune_kit::TextInput::new(&s.winget_search)
                    .label(s.t("winget.search_placeholder"))
                    .placeholder(s.t("winget.search_placeholder"))
                    .on_edit(|s: &mut AppState| &mut s.winget_search)
                    // No .width(None): 100% width would wrap the install row.
                    .build(&k)
                    .key("winget-search")
                    .grow(1.0),
            )
            .child(
                rune_kit::TextInput::new(&s.package_input)
                    .label(s.t("winget.btn_install"))
                    .placeholder(s.t("winget.col_id"))
                    .on_edit(|s: &mut AppState| &mut s.package_input)
                    // No .width(None): 100% width would wrap the install row.
                    .build(&k)
                    .key("winget-install-id")
                    .grow(1.0),
            )
            .child(
                Button::new(s.t("winget.btn_install"))
                    .variant(ButtonVariant::Neutral)
                    .disabled(s.is_busy)
                    .on_press(|s: &mut AppState| {
                        let package_id = s.package_input.text.trim().to_string();
                        if package_id.is_empty() {
                            s.notify(s.t("winget.empty_long"));
                        } else {
                            s.dispatch(HostCommand::WingetInstall { package_id });
                        }
                    })
                    .build(&k),
            ),
    );

    // Filter rows by search text; the table indexes the master list through
    // these visible indices (recomputed every frame, cheap for scan-sized lists).
    let needle = s.winget_search.text.trim().to_lowercase();
    let visible: Vec<usize> = s
        .winget_upgrades
        .iter()
        .enumerate()
        .filter(|(_, u)| {
            needle.is_empty()
                || u.name.to_lowercase().contains(&needle)
                || u.package_id.to_lowercase().contains(&needle)
        })
        .map(|(i, _)| i)
        .collect();

    if s.winget_upgrades.is_empty() {
        container = container.child(ui::empty_state(&t, &k, &s.t("winget.empty_long"), None));
    } else if visible.is_empty() {
        container =
            container.child(ui::empty_state(&t, &k, &s.t("tracked.no_matching"), None));
    } else {
        container = container.child(winget_table(s, &k, visible));
    }

    container
}

fn version_or_dash(v: &str) -> String {
    if v.is_empty() {
        "—".to_string()
    } else {
        v.to_string()
    }
}

/// The standard rune-kit table over the visible winget upgrades: sortable
/// columns, per-row checkbox and actions, virtualised rows.
fn winget_table(s: &AppState, k: &rune_kit::Kit, visible: Vec<usize>) -> El {
    let v1 = visible.clone();
    let v2 = visible.clone();
    let v3 = visible.clone();
    let kb = k.clone();

    Table::new(
        |s: &AppState| &s.winget_table,
        |s: &mut AppState| &mut s.winget_table,
        move |_| v1.len(),
        move |s: &AppState, i| Cow::Borrowed(s.winget_upgrades[v3[i]].package_id.as_str()),
    )
    .key("winget-table")
    .name(s.t("winget.title"))
    .zebra(true)
    .column(
        TableColumn::new("select", "")
            .label(s.t("winget.col_select"))
            .width(40.0),
    )
    .column(
        TableColumn::new("name", s.t("winget.col_name"))
            .flex(2.0)
            .min(120.0)
            .sortable(),
    )
    .column(
        TableColumn::new("package", s.t("winget.col_id"))
            .flex(1.5)
            .min(110.0)
            .sortable(),
    )
    .column(
        TableColumn::new("current", s.t("winget.col_current"))
            .width(100.0)
            .sortable(),
    )
    .column(
        TableColumn::new("available", s.t("winget.col_available"))
            .width(100.0)
            .sortable(),
    )
    .column(
        TableColumn::new("status", "")
            .label(s.t("general.status"))
            .width(150.0),
    )
    // The actions cell holds "Upgrade" + "Details" — with the long
    // "App Details" label the cell content overflowed the column and painted
    // past the page edge; the short label + tighter width keep it inside.
    .column(TableColumn::new("actions", "").width(190.0))
    .cell(move |s: &AppState, i, col| {
        let u: &WingetUpgrade = &s.winget_upgrades[v2[i]];
        match col {
            "select" => {
                let idx = v2[i];
                Cell::el(
                    rune_kit::Checkbox::new(u.selected)
                        .label(u.name.clone())
                        .hide_label()
                        .on_toggle(move |s: &mut AppState| {
                            if let Some(up) = s.winget_upgrades.get_mut(idx) {
                                up.selected = !up.selected;
                            }
                        })
                        .build(&kb),
                )
            }
            "name" => Cell::text(&u.name),
            "package" => Cell::text(&u.package_id).mono(),
            "current" => Cell::text(version_or_dash(&u.current_version)),
            "available" => Cell::text(version_or_dash(&u.available_version)),
            "status" => {
                // A package inside the running batch shows "Upgrading..." —
                // per-row proof the operation is in progress.
                if s.winget_upgrading.iter().any(|id| id == &u.package_id) {
                    Cell::el(ui::badge(
                        &kb,
                        &s.t("status.winget_row_upgrading"),
                        ui::BadgeVariant::Accent,
                    ))
                } else {
                    let has_update = u.current_version != u.available_version;
                    let (badge_text, variant) = if has_update {
                        (
                            s.t("tracked.status_update_available"),
                            ui::BadgeVariant::Accent,
                        )
                    } else {
                        (s.t("tracked.status_up_to_date"), ui::BadgeVariant::Success)
                    };
                    Cell::el(ui::badge(&kb, &badge_text, variant))
                }
            }
            _ => {
                let pid = u.package_id.clone();
                let pid2 = u.package_id.clone();
                let has_update = u.current_version != u.available_version;
                Cell::el(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(
                            Button::new(s.t("winget.upgrade_one"))
                                .variant(ButtonVariant::Neutral)
                                .disabled(!has_update || s.is_busy)
                                .on_press(move |s: &mut AppState| {
                                    s.dispatch(HostCommand::WingetUpgradeOne {
                                        package_id: pid.clone(),
                                    });
                                })
                                .build(&kb),
                        )
                        .child(
                            // Short label: the full "Сведения о приложении"
                            // did not fit the actions column and overflowed.
                            Button::new(s.t("catalog.details"))
                                .variant(ButtonVariant::Ghost)
                                .on_press(move |s: &mut AppState| {
                                    if let Some(app) = s
                                        .tracked_apps
                                        .iter()
                                        .find(|a| {
                                            a.winget_package_id.as_deref() == Some(pid2.as_str())
                                        })
                                        .cloned()
                                    {
                                        s.dispatch(HostCommand::AppDetails { key: app.name });
                                    } else {
                                        s.status_message =
                                            Some(format!("{}: {}", s.t("tracked.empty"), pid2));
                                    }
                                })
                                .build(&kb),
                        ),
                )
            }
        }
    })
    .on_sort(|s: &mut AppState, col, dir, _| {
        let desc = matches!(dir, SortDir::Descending);
        match col {
            "name" => s.winget_upgrades.sort_by_key(|u| u.name.to_lowercase()),
            "package" => s
                .winget_upgrades
                .sort_by_key(|u| u.package_id.to_lowercase()),
            "current" => s
                .winget_upgrades
                .sort_by(|a, b| a.current_version.cmp(&b.current_version)),
            "available" => s
                .winget_upgrades
                .sort_by(|a, b| a.available_version.cmp(&b.available_version)),
            _ => {}
        }
        if desc {
            s.winget_upgrades.reverse();
        }
    })
    .build(s, k)
    // The table brings its own scroll viewport and now owns the page scroll:
    // it grows into the remaining height of the bounded page column; the min
    // floor keeps it from collapsing if the parent chain is ever unbounded.
    .grow(1.0)
    .min_h(240.0)
}
