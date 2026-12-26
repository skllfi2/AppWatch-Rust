//! Tracked Apps page — search, filters, sort, cards/compact list and per-app actions.
//! Ported from C# AppWatch.App.Views.TrackedAppsPage (+ TrackedAppItem).

use crate::components::ui;
use crate::views::dialogs;
use crate::{AppState, DialogKind, DialogState, HostCommand, SortMode, TrackedFilter, UpdateStage};
use appwatch_core::models::{TrackedApp, UpdateStatus};
use rune::{Cx, El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant};

/// Effective update status of an app: latest check result wins over stored state.
pub fn effective_status(s: &AppState, app: &TrackedApp) -> Option<UpdateStatus> {
    s.update_result(&app.name)
        .map(|r| r.status)
        .or(app.last_check_status)
}

/// Latest version known for an app, if any.
pub fn latest_version(s: &AppState, app: &TrackedApp) -> Option<String> {
    s.update_result(&app.name)
        .and_then(|r| r.new_release.map(|rel| rel.tag_name))
}

fn matches_filter(s: &AppState, app: &TrackedApp, status: Option<UpdateStatus>) -> bool {
    match s.tracked_filter {
        TrackedFilter::All => true,
        TrackedFilter::Updates => status == Some(UpdateStatus::UpdateAvailable),
        TrackedFilter::Errors => status == Some(UpdateStatus::Error),
        TrackedFilter::UpToDate => status == Some(UpdateStatus::UpToDate),
        TrackedFilter::Disabled => !app.enabled,
    }
}

fn status_rank(status: Option<UpdateStatus>) -> u8 {
    match status {
        Some(UpdateStatus::UpdateAvailable) => 0,
        Some(UpdateStatus::Error) => 1,
        Some(UpdateStatus::Pinned) => 2,
        Some(UpdateStatus::UpToDate) => 3,
        Some(UpdateStatus::NoMatchingAsset) => 4,
        Some(UpdateStatus::Disabled) => 5,
        _ => 6,
    }
}

/// Tracked Apps view — searchable, filterable, sortable app cards with actions.
pub fn tracked_apps_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let mut container = col().w_full().gap(16.0);

    // Header + primary actions.
    let header_actions = row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .items_center()
        .child(
            Button::new(s.t("tracked.add"))
                .variant(ButtonVariant::Submit)
                .on_press(|s: &mut AppState| {
                    dialogs::open_add_dialog(s, false);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("tracked.btn_quick_check"))
                .variant(ButtonVariant::Neutral)
                .disabled(s.is_busy)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::CheckAllUpdates);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("tracked.btn_update_all"))
                .variant(ButtonVariant::Neutral)
                .disabled(s.is_busy)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::UpdateAll);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("tracked.btn_stop"))
                .variant(ButtonVariant::Danger)
                .disabled(!s.is_busy)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::CancelCheck);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("tracked.btn_scan_system"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::ScanSystem);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("tracked.btn_batch_import"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::BatchImport);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("tracked.btn_import_from_stars"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    s.dialog = Some(DialogState::simple(
                        DialogKind::ImportFromStars,
                        None,
                        String::new(),
                    ));
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("tracked.refresh"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    s.refresh_icons();
                })
                .build(&k),
        );

    container = container
        .child(ui::page_header(
            &t,
            s.t("tracked.title"),
            s.t("tracked.subtitle"),
        ))
        .child(header_actions);

    // Search + view mode toggle.
    let search_text = if s.tracked_search.text.is_empty() {
        s.search_query.clone()
    } else {
        s.tracked_search.text.clone()
    };

    let search_row = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text_input(&s.tracked_search, rune::tok::type_::BODY)
                .key("tracked-search")
                .label(s.t("tracked.search_placeholder"))
                .placeholder(s.t("tracked.search_placeholder"), t.text_secondary)
                .color(t.text)
                .fill(t.control_track)
                .border(1.0, t.card_border)
                .radius(8.0)
                .px(10.0)
                .h(36.0)
                .grow(1.0)
                .on_edit(|s: &mut AppState| &mut s.tracked_search),
        )
        .child(
            Button::new(s.t("tracked.view_cards"))
                .variant(if s.view_mode_cards {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Ghost
                })
                .pressed(s.view_mode_cards)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SetViewModeCards);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("tracked.view_compact"))
                .variant(if !s.view_mode_cards {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Ghost
                })
                .pressed(!s.view_mode_cards)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SetViewModeCompact);
                })
                .build(&k),
        );
    container = container.child(search_row);

    // Filter pills.
    let filters: [(TrackedFilter, &str, HostCommand); 5] = [
        (
            TrackedFilter::All,
            "tracked.filter_all",
            HostCommand::SetFilterAll,
        ),
        (
            TrackedFilter::Updates,
            "tracked.filter_updates",
            HostCommand::SetFilterUpdates,
        ),
        (
            TrackedFilter::Errors,
            "tracked.filter_errors",
            HostCommand::SetFilterErrors,
        ),
        (
            TrackedFilter::UpToDate,
            "tracked.filter_up_to_date",
            HostCommand::SetFilterUpToDate,
        ),
        (
            TrackedFilter::Disabled,
            "tracked.filter_disabled",
            HostCommand::SetFilterDisabled,
        ),
    ];
    let mut filter_row = row().w_full().gap(6.0).flex_wrap().items_center();
    for (f, key, cmd) in filters {
        let active = s.tracked_filter == f;
        filter_row = filter_row.child(
            Button::new(s.t(key))
                .variant(if active {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Outline
                })
                .pressed(active)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(cmd.clone());
                })
                .build(&k),
        );
    }
    container = container.child(filter_row);

    // Sort presets.
    let sorts: [(SortMode, &str, HostCommand); 4] = [
        (SortMode::Name, "tracked.sort_name", HostCommand::SortByName),
        (
            SortMode::Category,
            "tracked.sort_category",
            HostCommand::SortByCategory,
        ),
        (
            SortMode::Source,
            "tracked.sort_source",
            HostCommand::SortBySource,
        ),
        (
            SortMode::Status,
            "tracked.sort_status",
            HostCommand::SortByStatus,
        ),
    ];
    let mut sort_row = row().w_full().gap(6.0).flex_wrap().items_center();
    sort_row = sort_row.child(ui::caption(&t, format!("{}:", s.t("tracked.sort_name"))));
    for (m, key, cmd) in sorts {
        let active = s.tracked_sort == m;
        sort_row = sort_row.child(
            Button::new(s.t(key))
                .variant(if active {
                    ButtonVariant::Neutral
                } else {
                    ButtonVariant::Ghost
                })
                .pressed(active)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(cmd.clone());
                })
                .build(&k),
        );
    }
    container = container.child(sort_row);

    // Filter + search + sort.
    let needle = search_text.to_lowercase();
    let mut apps: Vec<&TrackedApp> = s
        .tracked_apps
        .iter()
        .filter(|app| {
            let status = effective_status(s, app);
            matches_filter(s, app, status)
                && (needle.is_empty()
                    || app.name.to_lowercase().contains(&needle)
                    || app.repo_name.to_lowercase().contains(&needle)
                    || app.repo_owner.to_lowercase().contains(&needle)
                    || app
                        .description
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&needle))
        })
        .collect();
    match s.tracked_sort {
        SortMode::Name => apps.sort_by_key(|a| a.name.to_lowercase()),
        SortMode::Status => {
            apps.sort_by_key(|a| (status_rank(effective_status(s, a)), a.name.to_lowercase()));
        }
        SortMode::Source => {
            apps.sort_by_key(|a| (ui::source_label(s, a), a.name.to_lowercase()));
        }
        SortMode::Category => {
            apps.sort_by_key(|a| (ui::category_label(s, a.category), a.name.to_lowercase()));
        }
    }

    if s.tracked_apps.is_empty() {
        container = container.child(
            col()
                .w_full()
                .padding(24.0)
                .gap(8.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(12.0)
                .child(text(s.t("tracked.empty")).color(t.text_secondary))
                .child(
                    Button::new(s.t("tracked.add"))
                        .variant(ButtonVariant::Submit)
                        .on_press(|s: &mut AppState| {
                            dialogs::open_add_dialog(s, false);
                        })
                        .build(&k),
                ),
        );
    } else if apps.is_empty() {
        container = container.child(
            col()
                .w_full()
                .padding(24.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(12.0)
                .child(text(s.t("tracked.no_matching")).color(t.text_secondary)),
        );
    }

    for app in apps {
        container = container.child(if s.view_mode_cards {
            app_card(s, &t, &k, is_dark, app)
        } else {
            app_compact_row(s, &t, &k, is_dark, app)
        });
    }

    container
}

/// Two-line progress info for an app currently being updated.
pub fn progress_block(s: &AppState, t: &rune::tok::Theme, key: &str) -> Option<El> {
    let progress = {
        let guard = s.update_progress.lock().ok()?;
        guard.get(key).cloned()?
    };
    let stage = match progress.stage {
        UpdateStage::Downloading => "journal.stage.downloading",
        UpdateStage::Verifying => "journal.stage.verifying",
        UpdateStage::Applying => "journal.stage.applying",
        UpdateStage::HealthCheck => "journal.stage.health_check",
        UpdateStage::Done => "journal.stage.done",
    };
    let label = s.t(stage);
    Some(
        col()
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(text(label).font(ui::CAPTION).color(t.text_secondary))
                    .child(
                        text(format!("{:.0}%", progress.fraction * 100.0))
                            .font(ui::CAPTION)
                            .color(t.text_secondary),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .h(6.0)
                    .fill(t.control_track)
                    .radius(3.0)
                    .child(
                        row()
                            .h(6.0)
                            .w((progress.fraction.clamp(0.0, 1.0) * 180.0).max(4.0))
                            .fill(rune::tok::accent(0, true))
                            .radius(3.0),
                    ),
            ),
    )
}

/// Action buttons shared by cards and compact rows.
fn action_buttons(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    app: &TrackedApp,
    compact: bool,
) -> El {
    let name = app.name.clone();
    let n_check = name.clone();
    let n_update = name.clone();
    let n_details = name.clone();
    let n_launch = name.clone();
    let n_edit = name.clone();
    let n_remove = name.clone();
    let n_skip = name.clone();
    let n_pin = name.clone();
    let n_rollback = name.clone();
    let n_desktop = name.clone();
    let n_start = name.clone();
    let n_reset = name.clone();
    let n_icon = name.clone();
    let n_uninstall = name.clone();
    let n_install = name.clone();
    let status = effective_status(s, app);

    let mut primary = row().gap(6.0).flex_wrap().items_center();
    primary = primary
        .child(
            Button::new(s.t("tracked.btn_check"))
                .variant(ButtonVariant::Outline)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::CheckAppUpdates {
                        key: n_check.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_update"))
                .variant(if status == Some(UpdateStatus::UpdateAvailable) {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Neutral
                })
                .disabled(s.is_busy)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::UpdateApp {
                        key: n_update.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_stop"))
                .variant(ButtonVariant::Danger)
                .disabled(!s.is_busy)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::CancelCheck);
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_app_details"))
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::AppDetails {
                        key: n_details.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_launch"))
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::LaunchApp {
                        key: n_launch.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_install"))
                .variant(ButtonVariant::Ghost)
                .disabled(s.is_busy)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::InstallApp {
                        key: n_install.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.edit"))
                .variant(ButtonVariant::Ghost)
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
                    dialogs::open_confirm_dialog(s, DialogKind::ConfirmRemove, &n_remove);
                })
                .build(k),
        );

    let mut secondary = row().gap(6.0).flex_wrap().items_center();
    secondary = secondary
        .child(
            Button::new(s.t("tracked.btn_skip"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::SkipVersion {
                        key: n_skip.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_pin"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::PinCurrent { key: n_pin.clone() });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_rollback"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    dialogs::open_rollback_dialog(s, &n_rollback);
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_desktop_shortcut"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::CreateDesktopShortcut {
                        key: n_desktop.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_start_menu_shortcut"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::CreateStartMenuShortcut {
                        key: n_start.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_reset_rules"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::ResetRules {
                        key: n_reset.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.refresh"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::RefreshIcon {
                        key: n_icon.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_uninstall"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    dialogs::open_confirm_dialog(s, DialogKind::ConfirmUninstall, &n_uninstall);
                })
                .build(k),
        );

    let _ = (t, is_dark);
    if compact {
        row()
            .w_full()
            .gap(12.0)
            .items_center()
            .flex_wrap()
            .child(primary)
            .child(secondary)
    } else {
        col().w_full().gap(8.0).child(primary).child(secondary)
    }
}

/// Status badge text + colour.
fn status_badge(
    s: &AppState,
    t: &rune::tok::Theme,
    is_dark: bool,
    status: Option<UpdateStatus>,
) -> El {
    text(s.t(ui::status_key(status)))
        .font(ui::CAPTION)
        .color(ui::status_color(status, is_dark, t))
        .fill(t.control_track)
        .radius(10.0)
        .px(8.0)
        .py(3.0)
}

/// Render a full app card.
fn app_card(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    app: &TrackedApp,
) -> El {
    let status = effective_status(s, app);
    let current = app
        .current_version
        .clone()
        .unwrap_or_else(|| "—".to_string());
    let latest = latest_version(s, app);

    let mut meta = row().w_full().gap(10.0).flex_wrap().items_center();
    meta = meta.child(
        text(
            s.t("tracked.current_version")
                .replace("{version}", &current),
        )
        .font(ui::CAPTION)
        .color(t.text_secondary),
    );
    if let Some(latest) = &latest {
        meta = meta.child(
            text(s.t("tracked.latest_version").replace("{version}", latest))
                .font(ui::CAPTION)
                .color(rune::tok::accent(3, is_dark)),
        );
    }
    meta = meta
        .child(
            text(format!(
                "{} · {}",
                ui::source_label(s, app),
                ui::category_label(s, app.category)
            ))
            .font(ui::CAPTION)
            .color(t.text_secondary),
        )
        .child(status_badge(s, t, is_dark, status));

    let mut body = col().grow(1.0).gap(6.0);
    body = body.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(ui::monogram(&app.name, is_dark, t))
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
    );
    if let Some(desc) = &app.description
        && !desc.is_empty()
    {
        body = body.child(
            text(desc)
                .font(rune::tok::type_::BODY)
                .color(t.text_secondary),
        );
    }
    body = body.child(meta);
    if let Some(pb) = progress_block(s, t, &app.name) {
        body = body.child(pb);
    }

    let compact = !s.view_mode_cards;
    let actions = action_buttons(s, t, k, is_dark, app, compact);

    col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
        .child(body)
        .child(actions)
}

/// Render a compact single-line-ish app row.
fn app_compact_row(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    app: &TrackedApp,
) -> El {
    let status = effective_status(s, app);
    let current = app
        .current_version
        .clone()
        .unwrap_or_else(|| "—".to_string());

    let mut info = row().gap(8.0).items_center().flex_wrap();
    info = info
        .child(ui::monogram(&app.name, is_dark, t))
        .child(text(&app.name).font(ui::CARD_TITLE).color(t.text))
        .child(
            text(
                s.t("tracked.current_version")
                    .replace("{version}", &current),
            )
            .font(ui::CAPTION)
            .color(t.text_secondary),
        )
        .child(status_badge(s, t, is_dark, status));

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(10.0)
        .child(info);
    if let Some(pb) = progress_block(s, t, &app.name) {
        card = card.child(pb);
    }
    card.child(action_buttons(s, t, k, is_dark, app, true))
}
