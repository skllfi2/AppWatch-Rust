//! Winget page — scan, search, select and upgrade WinGet packages; install by ID.
//! Ported from C# AppWatch.App.Views.WingetPage.

use crate::components::ui;
use crate::{AppState, HostCommand, WingetUpgrade};
use rune::{Cx, El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant};

/// Winget view — list available upgrades with selection and install controls.
pub fn winget_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let selected_count = s.winget_upgrades.iter().filter(|u| u.selected).count();
    let has_upgrades = !s.winget_upgrades.is_empty();

    let mut container = col().w_full().gap(16.0);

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

    // Status + counts.
    container = container.child(
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(ui::metric_chip(
                format!("{}: {}", s.t("winget.title"), s.winget_upgrades.len()),
                &t,
            ))
            .child(ui::metric_chip(
                format!("{}: {}", s.t("winget.col_select"), selected_count),
                &t,
            ))
            .child(
                text(
                    s.status_message
                        .clone()
                        .unwrap_or_else(|| s.t("winget.subtitle")),
                )
                .font(ui::CAPTION)
                .color(if s.is_busy {
                    rune::tok::accent(3, is_dark)
                } else {
                    t.text_secondary
                }),
            ),
    );

    // Search + install-by-ID row.
    container = container.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .flex_wrap()
            .child(
                text_input(&s.winget_search, rune::tok::type_::BODY)
                    .key("winget-search")
                    .label(s.t("winget.search_placeholder"))
                    .placeholder(s.t("winget.search_placeholder"), t.text_secondary)
                    .color(t.text)
                    .fill(t.control_track)
                    .border(1.0, t.card_border)
                    .radius(8.0)
                    .px(10.0)
                    .h(36.0)
                    .grow(1.0)
                    .on_edit(|s: &mut AppState| &mut s.winget_search),
            )
            .child(
                text_input(&s.package_input, rune::tok::type_::BODY)
                    .key("winget-install-id")
                    .label(s.t("winget.btn_install"))
                    .placeholder(s.t("winget.col_id"), t.text_secondary)
                    .color(t.text)
                    .fill(t.control_track)
                    .border(1.0, t.card_border)
                    .radius(8.0)
                    .px(10.0)
                    .h(36.0)
                    .grow(1.0)
                    .on_edit(|s: &mut AppState| &mut s.package_input),
            )
            .child(
                Button::new(s.t("winget.btn_install"))
                    .variant(ButtonVariant::Neutral)
                    .disabled(s.is_busy)
                    .on_press(|s: &mut AppState| {
                        let package_id = s.package_input.text.trim().to_string();
                        if package_id.is_empty() {
                            s.status_message = Some(s.t("winget.empty_long"));
                        } else {
                            s.dispatch(HostCommand::WingetInstall { package_id });
                        }
                    })
                    .build(&k),
            ),
    );

    // Filter rows by search text.
    let needle = s.winget_search.text.trim().to_lowercase();
    let upgrades: Vec<(usize, &WingetUpgrade)> = s
        .winget_upgrades
        .iter()
        .enumerate()
        .filter(|(_, u)| {
            needle.is_empty()
                || u.name.to_lowercase().contains(&needle)
                || u.package_id.to_lowercase().contains(&needle)
        })
        .collect();

    if upgrades.is_empty() {
        container = container.child(
            col()
                .w_full()
                .padding(24.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(12.0)
                .child(
                    text(if s.winget_upgrades.is_empty() {
                        s.t("winget.empty_long")
                    } else {
                        s.t("tracked.no_matching")
                    })
                    .color(t.text_secondary),
                ),
        );
    }

    for (idx, upgrade) in upgrades {
        container = container.child(winget_entry(s, &t, &k, is_dark, idx, upgrade));
    }

    container
}

/// Render a single WinGet upgrade entry row.
fn winget_entry(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    idx: usize,
    upgrade: &WingetUpgrade,
) -> El {
    let has_update = upgrade.current_version != upgrade.available_version;
    let package_id = upgrade.package_id.clone();
    let package_id2 = upgrade.package_id.clone();

    let select_btn = Button::new(if upgrade.selected { "✓" } else { "○" })
        .variant(if upgrade.selected {
            ButtonVariant::Submit
        } else {
            ButtonVariant::Outline
        })
        .pressed(upgrade.selected)
        .help(s.t("winget.col_select"))
        .on_press(move |s: &mut AppState| {
            if let Some(u) = s.winget_upgrades.get_mut(idx) {
                u.selected = !u.selected;
            }
        })
        .build(k);

    let _ = is_dark;
    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(10.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(select_btn)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(&upgrade.name).font(ui::CARD_TITLE).color(t.text))
                        .child(
                            text(&upgrade.package_id)
                                .font(ui::CAPTION)
                                .color(t.text_secondary),
                        ),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(format!(
                                "{}: {}",
                                s.t("winget.col_current"),
                                if upgrade.current_version.is_empty() {
                                    "—"
                                } else {
                                    &upgrade.current_version
                                }
                            ))
                            .font(ui::CAPTION)
                            .color(t.text_secondary),
                        )
                        .child(
                            text(format!(
                                "{}: {}",
                                s.t("winget.col_available"),
                                if upgrade.available_version.is_empty() {
                                    "—"
                                } else {
                                    &upgrade.available_version
                                }
                            ))
                            .font(ui::CAPTION)
                            .color(if has_update {
                                rune::tok::accent(3, is_dark)
                            } else {
                                t.text_secondary
                            }),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .child(
                    Button::new(s.t("winget.upgrade_selected"))
                        .variant(ButtonVariant::Neutral)
                        .disabled(!has_update || s.is_busy)
                        .on_press(move |s: &mut AppState| {
                            s.dispatch(HostCommand::WingetUpgradeOne {
                                package_id: package_id.clone(),
                            });
                        })
                        .build(k),
                )
                .child(
                    Button::new(s.t("tracked.btn_app_details"))
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut AppState| {
                            if let Some(app) = s
                                .tracked_apps
                                .iter()
                                .find(|a| {
                                    a.winget_package_id.as_deref() == Some(package_id2.as_str())
                                })
                                .cloned()
                            {
                                s.dispatch(HostCommand::AppDetails { key: app.name });
                            } else {
                                s.status_message =
                                    Some(format!("{}: {}", s.t("tracked.empty"), package_id2));
                            }
                        })
                        .build(k),
                ),
        )
}
