//! App Details page — status, release notes, version history, rollback, pin/skip.
//! Ported from C# AppWatch.App.Views.AppDetailsDialog.

use crate::components::ui;
use crate::views::dialogs;
use crate::views::tracked_apps::{effective_status, latest_version};
use crate::{AppState, HostCommand};
use appwatch_core::models::{TrackedApp, UpdateHistoryEntry, UpdateStatus};
use rune::{Cx, El, col, row, text};
use rune_kit::{Button, ButtonVariant};

/// App Details view — selected app's status, notes, history and version controls.
pub fn app_details_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let app = s
        .selected_app
        .as_deref()
        .and_then(|key| {
            s.tracked_apps
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(key))
        })
        .cloned();

    let mut container = col().w_full().gap(16.0);

    container = container.child(match &app {
        Some(a) => ui::page_header(
            &t,
            format!("{} — {}", s.t("app_details.title"), a.name),
            a.description
                .clone()
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| s.t("app_details.no_description")),
        ),
        None => ui::page_header(&t, s.t("app_details.title"), s.t("app_details.subtitle")),
    });

    match &app {
        Some(a) => {
            container = container
                .child(app_detail_card(s, &t, &k, is_dark, a))
                .child(release_notes_card(s, &t, &k, a))
                .child(pin_skip_card(s, &t, &k, a))
                .child(version_history_card(s, &t, &k, is_dark));
        }
        None => {
            container = container.child(
                col()
                    .w_full()
                    .padding(24.0)
                    .gap(10.0)
                    .fill(t.card)
                    .border(1.0, t.card_border)
                    .radius(12.0)
                    .child(
                        text(s.t("app_details.no_app_selected"))
                            .font(ui::CARD_TITLE)
                            .color(t.text),
                    )
                    .child(text(s.t("app_details.select_from_tracked")).color(t.text_secondary))
                    .child(
                        row()
                            .gap(8.0)
                            .flex_wrap()
                            .child(
                                Button::new(s.t("nav.apps"))
                                    .variant(ButtonVariant::Submit)
                                    .on_press(|s: &mut AppState| s.active_tab = 0)
                                    .build(&k),
                            )
                            .child(
                                Button::new(s.t("nav.catalog"))
                                    .variant(ButtonVariant::Neutral)
                                    .on_press(|s: &mut AppState| s.active_tab = 2)
                                    .build(&k),
                            ),
                    ),
            );
        }
    }

    container
}

fn status_text(s: &AppState, status: Option<UpdateStatus>) -> String {
    match status {
        Some(UpdateStatus::UpdateAvailable) => s.t("app_details.update_available"),
        Some(UpdateStatus::UpToDate) => s.t("app_details.up_to_date"),
        Some(UpdateStatus::Pinned) => s.t("app_details.pinned"),
        Some(UpdateStatus::Disabled) => s.t("app_details.disabled"),
        Some(UpdateStatus::NoMatchingAsset) => s.t("app_details.no_matching_asset"),
        Some(UpdateStatus::Error) => s.t("app_details.error"),
        None => s.t("app_details.not_checked"),
    }
}

/// App detail card: versions, status and primary actions.
fn app_detail_card(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    app: &TrackedApp,
) -> El {
    let unknown = s.t("app_details.unknown");
    let current = app
        .current_version
        .clone()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| unknown.clone());
    let latest = latest_version(s, app).unwrap_or_else(|| current.clone());
    let status = effective_status(s, app);
    let n_update = app.name.clone();
    let n_check = app.name.clone();
    let n_rollback = app.name.clone();
    let n_edit = app.name.clone();
    let n_remove = app.name.clone();

    let actions = row()
        .w_full()
        .gap(6.0)
        .flex_wrap()
        .items_center()
        .child(
            Button::new(s.t("tracked.btn_update"))
                .variant(ButtonVariant::Submit)
                .disabled(s.is_busy)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::UpdateApp {
                        key: n_update.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("app_details.check_for_updates"))
                .variant(ButtonVariant::Neutral)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::CheckAppUpdates {
                        key: n_check.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("app_details.rollback_to_previous"))
                .variant(ButtonVariant::Neutral)
                .on_press(move |s: &mut AppState| {
                    dialogs::open_rollback_dialog(s, &n_rollback);
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.edit"))
                .variant(ButtonVariant::Outline)
                .on_press(move |s: &mut AppState| {
                    if let Some(app) = s
                        .tracked_apps
                        .iter()
                        .find(|a| a.name.eq_ignore_ascii_case(&n_edit))
                        .cloned()
                    {
                        dialogs::open_edit_dialog(s, &app);
                    }
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_remove"))
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut AppState| {
                    dialogs::open_confirm_dialog(s, crate::DialogKind::ConfirmRemove, &n_remove);
                })
                .build(k),
        );

    // Enabled / auto-apply consent toggles — standard rune-kit switches.
    let enabled_label = s.t("app_details.enabled");
    let auto_label = s.t("app_details.auto_apply");
    let n_enabled = app.name.clone();
    let n_auto = app.name.clone();
    let toggles = row()
        .w_full()
        .gap(16.0)
        .flex_wrap()
        .items_center()
        .child(
            col()
                .gap(2.0)
                .child(
                    text(enabled_label.clone())
                        .font(ui::CAPTION)
                        .color(t.text_secondary),
                )
                .child(ui::switch(
                    k,
                    "app-details-enabled-switch",
                    &enabled_label,
                    app.enabled,
                    move |s: &mut AppState| {
                        if let Some(tracked) = s
                            .tracked_apps
                            .iter_mut()
                            .find(|a| a.name.eq_ignore_ascii_case(&n_enabled))
                        {
                            tracked.enabled = !tracked.enabled;
                        }
                        let _ = s.save_config();
                    },
                )),
        )
        .child(
            col()
                .gap(2.0)
                .child(
                    text(auto_label.clone())
                        .font(ui::CAPTION)
                        .color(t.text_secondary),
                )
                .child(ui::switch(
                    k,
                    "app-details-auto-apply-switch",
                    &auto_label,
                    app.auto_apply_consent,
                    move |s: &mut AppState| {
                        if let Some(tracked) = s
                            .tracked_apps
                            .iter_mut()
                            .find(|a| a.name.eq_ignore_ascii_case(&n_auto))
                        {
                            tracked.auto_apply_consent = !tracked.auto_apply_consent;
                        }
                        let _ = s.save_config();
                    },
                )),
        );

    let mut body = col().grow(1.0).gap(6.0);
    body = body
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(ui::app_avatar(s, &app.name, is_dark, t))
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(&app.name).font(ui::CARD_TITLE).color(t.text))
                        .child(
                            text(if app.repo_owner.is_empty() {
                                app.winget_package_id.clone().unwrap_or_default()
                            } else {
                                format!("{}/{}", app.repo_owner, app.repo_name)
                            })
                            .font(ui::CAPTION)
                            .color(t.text_secondary),
                        ),
                ),
        )
        .child(
            row()
                .gap(10.0)
                .flex_wrap()
                .items_center()
                .child(
                    text(format!(
                        "{}: {}",
                        s.t("app_details.current_version"),
                        current
                    ))
                    .font(ui::CAPTION)
                    .color(t.text_secondary),
                )
                .child(
                    text(format!("{}: {}", s.t("app_details.latest_version"), latest))
                        .font(ui::CAPTION)
                        .color(t.text_secondary),
                )
                .child(ui::badge(
                    k,
                    &status_text(s, status),
                    ui::status_badge_variant(status),
                )),
        )
        .child(actions)
        .child(toggles);

    if app.pinned_version.is_some() || app.skipped_version.is_some() {
        let mut info = String::new();
        if let Some(v) = &app.pinned_version {
            info.push_str(&format!("{}: {v}", s.t("app_details.pinned")));
        }
        if let Some(v) = &app.skipped_version {
            if !info.is_empty() {
                info.push_str(" · ");
            }
            info.push_str(&format!("{}: {v}", s.t("app_details.skipped")));
        }
        body = body.child(text(info).font(ui::CAPTION).color(t.text_secondary));
    }

    col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
        .child(body)
}

/// Release notes card (latest release body, toggleable).
fn release_notes_card(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    app: &TrackedApp,
) -> El {
    let result_notes = s
        .update_result(&app.name)
        .and_then(|r| r.new_release.and_then(|rel| rel.body));
    let history_notes = s
        .update_history
        .iter()
        .rev()
        .find(|e| e.app_name.eq_ignore_ascii_case(&app.name))
        .and_then(|e| e.release_notes.clone());
    let notes = result_notes.or(history_notes);

    let mut card = col()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(
                    text(s.t("app_details.latest_release_notes"))
                        .font(ui::CARD_TITLE)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    Button::new(s.t("app_details.view_release_notes"))
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut AppState| {
                            s.details_show_notes = !s.details_show_notes;
                        })
                        .build(k),
                ),
        );

    if s.details_show_notes {
        card = card.child(match notes {
            Some(notes) if !notes.is_empty() => {
                let readable = appwatch_core::markdown_cleaner::to_readable_text(Some(&notes));
                let readable = if readable.is_empty() { notes } else { readable };
                text(readable).color(t.text_secondary).w_full()
            }
            _ => text(s.t("app_details.no_release_notes")).color(t.text_secondary),
        });
    }

    card
}

/// Pin / skip controls card.
fn pin_skip_card(s: &AppState, t: &rune::tok::Theme, k: &rune_kit::Kit, app: &TrackedApp) -> El {
    let is_pinned = app.pinned_version.is_some();
    let is_skipped = app.skipped_version.is_some();
    let n_pin = app.name.clone();
    let n_skip = app.name.clone();

    col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
        .child(
            text(s.t("app_details.version_controls"))
                .font(ui::CARD_TITLE)
                .color(t.text),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(
                    Button::new(if is_pinned {
                        s.t("app_details.unpin_version")
                    } else {
                        s.t("app_details.pin_current_version")
                    })
                    .variant(if is_pinned {
                        ButtonVariant::Submit
                    } else {
                        ButtonVariant::Outline
                    })
                    .on_press(move |s: &mut AppState| {
                        if let Some(tracked) = s
                            .tracked_apps
                            .iter_mut()
                            .find(|a| a.name.eq_ignore_ascii_case(&n_pin))
                        {
                            if tracked.pinned_version.is_some() {
                                tracked.pinned_version = None;
                            } else {
                                tracked.pinned_version = tracked.current_version.clone();
                            }
                        }
                        let _ = s.save_config();
                    })
                    .build(k),
                )
                .child(
                    Button::new(if is_skipped {
                        s.t("app_details.unskip_version")
                    } else {
                        s.t("app_details.skip_this_version")
                    })
                    .variant(if is_skipped {
                        ButtonVariant::Submit
                    } else {
                        ButtonVariant::Outline
                    })
                    .on_press(move |s: &mut AppState| {
                        if let Some(tracked) = s
                            .tracked_apps
                            .iter_mut()
                            .find(|a| a.name.eq_ignore_ascii_case(&n_skip))
                        {
                            if tracked.skipped_version.is_some() {
                                tracked.skipped_version = None;
                            } else {
                                tracked.skipped_version = tracked.current_version.clone();
                            }
                        }
                        let _ = s.save_config();
                    })
                    .build(k),
                ),
        )
}

/// Version history card from real `update_history` for the selected app (newest first).
fn version_history_card(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    _is_dark: bool,
) -> El {
    let app_name = s.selected_app.as_deref().unwrap_or("");
    let mut entries: Vec<&UpdateHistoryEntry> = s
        .update_history
        .iter()
        .filter(|e| e.app_name.eq_ignore_ascii_case(app_name))
        .collect();
    entries.sort_by_key(|a| std::cmp::Reverse(a.timestamp));

    let mut card = col()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
        .child(
            text(s.t("app_details.version_history"))
                .font(ui::CARD_TITLE)
                .color(t.text),
        );

    if entries.is_empty() {
        card = card.child(text(s.t("app_details.history_empty")).color(t.text_secondary));
    } else {
        for entry in entries.iter().take(10) {
            let delta = appwatch_core::models::now_utc()
                .signed_duration_since(entry.timestamp)
                .num_seconds()
                .max(0);
            let age = if delta < 3600 {
                format!("{}m", delta / 60)
            } else if delta < 86400 {
                format!("{}h", delta / 3600)
            } else {
                format!("{}d", delta / 86400)
            };
            let st_text = s.t(if entry.success {
                "history.status_success"
            } else {
                "history.status_error"
            });
            let st_variant = if entry.success {
                ui::BadgeVariant::Success
            } else {
                ui::BadgeVariant::Danger
            };
            card = card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .flex_wrap()
                    .child(
                        text(format!("{} → {}", entry.from_version, entry.to_version))
                            .font(rune::tok::type_::BODY)
                            .color(t.text),
                    )
                    .child(ui::badge(k, &st_text, st_variant))
                    .child(
                        text(format!(
                            "{age} · {}",
                            entry.timestamp.format("%Y-%m-%d %H:%M")
                        ))
                        .font(ui::CAPTION)
                        .color(t.text_secondary),
                    ),
            );
        }
    }

    card
}
