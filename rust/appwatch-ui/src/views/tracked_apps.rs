//! Tracked Apps page — search, filters, sort, cards/compact list and per-app actions.
//! Ported from C# AppWatch.App.Views.TrackedAppsPage (+ TrackedAppItem).
//!
//! Card chrome follows the OpenCode desktop density rules: two-to-three primary actions stay
//! visible, everything else lives in a standard `rune_kit::Menu` behind an overflow (⋯) button —
//! never a wall of ghost buttons. Filters and sort use `rune_kit::SegmentedControl`.

use crate::components::ui;
use crate::views::dialogs;
use crate::{AppState, DialogKind, DialogState, HostCommand, SortMode, TrackedFilter, UpdateStage};
use appwatch_core::models::{TrackedApp, UpdateStatus};
use rune::{Cx, El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Menu, MenuItem};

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

/// Overflow (⋯) trigger button shared by the header and every card.
fn overflow_trigger(
    s: &AppState,
    k: &rune_kit::Kit,
    open: bool,
    toggle: impl Fn(&mut AppState) + 'static,
) -> El {
    IconButton::new(&rune_theme_opencode::icons::OUTLINE_DOTS)
        .variant(if open {
            IconButtonVariant::Neutral
        } else {
            IconButtonVariant::Ghost
        })
        .label(s.t("tracked.more_actions"))
        .help(s.t("tracked.more_actions"))
        .on_press(toggle)
        .build(k)
}

/// Header overflow menu: system scan, batch import, stars import, icon refresh.
fn header_menu(s: &AppState, k: &rune_kit::Kit, layer: &mut Vec<El>) -> El {
    let menu = Menu::new("tracked-header-menu")
        .open(s.header_menu_open)
        .on_close(|s: &mut AppState| s.header_menu_open = false)
        .item(
            MenuItem::new(s.t("tracked.btn_scan_system")).on_select(|s: &mut AppState| {
                s.header_menu_open = false;
                s.dialog = Some(DialogState::simple(
                    DialogKind::SystemScan,
                    None,
                    String::new(),
                ));
            }),
        )
        .item(
            MenuItem::new(s.t("tracked.btn_batch_import")).on_select(|s: &mut AppState| {
                s.header_menu_open = false;
                s.dialog = Some(DialogState::simple(
                    DialogKind::BatchImport,
                    None,
                    String::new(),
                ));
            }),
        )
        .item(
            MenuItem::new(s.t("tracked.btn_import_from_stars")).on_select(|s: &mut AppState| {
                s.header_menu_open = false;
                s.dialog = Some(DialogState::simple(
                    DialogKind::ImportFromStars,
                    None,
                    String::new(),
                ));
            }),
        )
        .separator()
        .item(
            MenuItem::new(s.t("tracked.refresh")).on_select(|s: &mut AppState| {
                s.header_menu_open = false;
                s.refresh_icons();
            }),
        );
    let trigger = overflow_trigger(s, k, s.header_menu_open, |s: &mut AppState| {
        s.header_menu_open = !s.header_menu_open
    });
    menu.trigger(trigger).build(k, layer)
}

/// Menu item that dispatches a per-app [`HostCommand`] and closes the card menu.
fn app_command_item(
    name: &str,
    label: String,
    disabled: bool,
    build: impl Fn(String) -> HostCommand + 'static,
) -> MenuItem {
    let n = name.to_string();
    MenuItem::new(label)
        .disabled(disabled)
        .on_select(move |s: &mut AppState| {
            s.card_menu_open = None;
            s.dispatch(build(n.clone()));
        })
}

/// Card overflow menu: every per-app action that is not primary.
fn card_menu(s: &AppState, k: &rune_kit::Kit, app: &TrackedApp, layer: &mut Vec<El>) -> El {
    let name = app.name.clone();
    let open = s.card_menu_open.as_deref() == Some(name.as_str());
    let busy = s.is_busy;

    let menu = Menu::new(format!("card-menu-{name}"))
        .open(open)
        .on_close(|s: &mut AppState| s.card_menu_open = None)
        // Launch / install
        .item(app_command_item(
            &name,
            s.t("tracked.btn_launch"),
            false,
            |key| HostCommand::LaunchApp { key },
        ))
        .item(app_command_item(
            &name,
            s.t("tracked.btn_install"),
            busy,
            |key| HostCommand::InstallApp { key },
        ))
        .separator()
        // Version control
        .item({
            let n = name.clone();
            MenuItem::new(s.t("tracked.edit")).on_select(move |s: &mut AppState| {
                s.card_menu_open = None;
                if let Some(app) = s
                    .tracked_apps
                    .iter()
                    .find(|a| a.name.eq_ignore_ascii_case(&n))
                    .cloned()
                {
                    dialogs::open_edit_dialog(s, &app);
                }
            })
        })
        .item(app_command_item(
            &name,
            s.t("tracked.btn_skip"),
            false,
            |key| HostCommand::SkipVersion { key },
        ))
        .item(app_command_item(
            &name,
            s.t("tracked.btn_pin"),
            false,
            |key| HostCommand::PinCurrent { key },
        ))
        .item({
            let n = name.clone();
            MenuItem::new(s.t("tracked.btn_rollback")).on_select(move |s: &mut AppState| {
                s.card_menu_open = None;
                dialogs::open_rollback_dialog(s, &n);
            })
        })
        .separator()
        // Shortcuts and maintenance
        .item(app_command_item(
            &name,
            s.t("tracked.btn_desktop_shortcut"),
            false,
            |key| HostCommand::CreateDesktopShortcut { key },
        ))
        .item(app_command_item(
            &name,
            s.t("tracked.btn_start_menu_shortcut"),
            false,
            |key| HostCommand::CreateStartMenuShortcut { key },
        ))
        .item(app_command_item(
            &name,
            s.t("tracked.btn_reset_rules"),
            false,
            |key| HostCommand::ResetRules { key },
        ))
        .item(app_command_item(
            &name,
            s.t("tracked.refresh"),
            false,
            |key| HostCommand::RefreshIcon { key },
        ))
        .separator()
        // Destructive
        .item({
            let n = name.clone();
            MenuItem::new(s.t("tracked.btn_remove"))
                .danger(true)
                .on_select(move |s: &mut AppState| {
                    s.card_menu_open = None;
                    dialogs::open_confirm_dialog(s, DialogKind::ConfirmRemove, &n);
                })
        })
        .item({
            let n = name.clone();
            MenuItem::new(s.t("tracked.btn_uninstall"))
                .danger(true)
                .on_select(move |s: &mut AppState| {
                    s.card_menu_open = None;
                    dialogs::open_confirm_dialog(s, DialogKind::ConfirmUninstall, &n);
                })
        });

    let trigger = overflow_trigger(s, k, open, {
        let name = name.clone();
        move |s: &mut AppState| {
            s.card_menu_open = if s.card_menu_open.as_deref() == Some(name.as_str()) {
                None
            } else {
                Some(name.clone())
            };
        }
    });
    menu.trigger(trigger).build(k, layer)
}

/// Primary actions visible on every card: Check, Update, Details + overflow menu.
fn card_actions(s: &AppState, k: &rune_kit::Kit, app: &TrackedApp, layer: &mut Vec<El>) -> El {
    let status = effective_status(s, app);
    let n_check = app.name.clone();
    let n_update = app.name.clone();
    let n_details = app.name.clone();

    row()
        .w_full()
        .gap(6.0)
        .flex_wrap()
        .items_center()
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
            Button::new(s.t("tracked.btn_app_details"))
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::AppDetails {
                        key: n_details.clone(),
                    });
                })
                .build(k),
        )
        .child(card_menu(s, k, app, layer))
}

/// Tracked Apps view — searchable, filterable, sortable app cards with actions.
pub fn tracked_apps_view(s: &AppState, cx: &mut Cx<AppState>, layer: &mut Vec<El>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let mut container = col().w_full().gap(16.0);

    // Header + primary actions (global ones only; per-app extras live in each card's menu).
    let header_actions = row()
        .w_full()
        .gap(6.0)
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
        .child(header_menu(s, &k, layer));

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
            // View-mode segmented control with sliding indicator (rune-kit).
            rune_kit::SegmentedControl::new(
                &[s.t("tracked.view_cards"), s.t("tracked.view_compact")],
                Some(usize::from(!s.view_mode_cards)),
            )
            .on_pick(|s: &mut AppState, i, _| match i {
                1 => {
                    s.dispatch(HostCommand::SetViewModeCompact);
                }
                _ => {
                    s.dispatch(HostCommand::SetViewModeCards);
                }
            })
            .fit()
            .build(&k),
        );
    container = container.child(search_row);

    // Filter pills → one standard segmented control (rune-kit).
    let filter_idx = match s.tracked_filter {
        TrackedFilter::All => 0,
        TrackedFilter::Updates => 1,
        TrackedFilter::Errors => 2,
        TrackedFilter::UpToDate => 3,
        TrackedFilter::Disabled => 4,
    };
    let filter_row = row().w_full().gap(8.0).items_center().flex_wrap().child(
        rune_kit::SegmentedControl::new(
            &[
                s.t("tracked.filter_all"),
                s.t("tracked.filter_updates"),
                s.t("tracked.filter_errors"),
                s.t("tracked.filter_up_to_date"),
                s.t("tracked.filter_disabled"),
            ],
            Some(filter_idx),
        )
        .on_pick(|s: &mut AppState, i, _| {
            match i {
                1 => s.dispatch(HostCommand::SetFilterUpdates),
                2 => s.dispatch(HostCommand::SetFilterErrors),
                3 => s.dispatch(HostCommand::SetFilterUpToDate),
                4 => s.dispatch(HostCommand::SetFilterDisabled),
                _ => s.dispatch(HostCommand::SetFilterAll),
            };
        })
        .fit()
        .build(&k),
    );
    container = container.child(filter_row);

    // Sort presets → one standard segmented control with a proper "Sort" caption.
    let sort_idx = match s.tracked_sort {
        SortMode::Name => 0,
        SortMode::Category => 1,
        SortMode::Source => 2,
        SortMode::Status => 3,
    };
    let sort_row = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(ui::caption(&t, s.t("tracked.sort")))
        .child(
            rune_kit::SegmentedControl::new(
                &[
                    s.t("tracked.sort_name"),
                    s.t("tracked.sort_category"),
                    s.t("tracked.sort_source"),
                    s.t("tracked.sort_status"),
                ],
                Some(sort_idx),
            )
            .on_pick(|s: &mut AppState, i, _| {
                match i {
                    1 => s.dispatch(HostCommand::SortByCategory),
                    2 => s.dispatch(HostCommand::SortBySource),
                    3 => s.dispatch(HostCommand::SortByStatus),
                    _ => s.dispatch(HostCommand::SortByName),
                };
            })
            .fit()
            .build(&k),
        );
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
            app_card(s, &t, &k, is_dark, app, layer)
        } else {
            app_compact_row(s, &t, &k, is_dark, app, layer)
        });
    }

    container
}

/// Two-line progress info for an app currently being updated.
pub fn progress_block(s: &AppState, k: &rune_kit::Kit, key: &str) -> Option<El> {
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
    Some(ui::progress_bar(k, Some(progress.fraction), Some(&label)))
}

/// Status badge using the rune-kit Badge component.
fn status_badge(s: &AppState, k: &rune_kit::Kit, status: Option<UpdateStatus>) -> El {
    let status_text = s.t(ui::status_key(status));
    ui::badge(k, &status_text, ui::status_badge_variant(status))
}

/// Render a full app card.
fn app_card(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    app: &TrackedApp,
    layer: &mut Vec<El>,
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
        .child(status_badge(s, k, status));

    let mut body = col().grow(1.0).gap(6.0);
    body = body.child(
        row()
            .w_full()
            .gap(8.0)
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
    if let Some(pb) = progress_block(s, k, &app.name) {
        body = body.child(pb);
    }

    let actions = card_actions(s, k, app, layer);

    // Use modern_card for consistent styling
    ui::modern_card(t, None, vec![body, actions])
}

/// Render a compact single-line-ish app row.
fn app_compact_row(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    app: &TrackedApp,
    layer: &mut Vec<El>,
) -> El {
    let status = effective_status(s, app);
    let current = app
        .current_version
        .clone()
        .unwrap_or_else(|| "—".to_string());

    let mut info = row().gap(8.0).items_center().flex_wrap();
    info = info
        .child(ui::app_avatar(s, &app.name, is_dark, t))
        .child(text(&app.name).font(ui::CARD_TITLE).color(t.text))
        .child(
            text(
                s.t("tracked.current_version")
                    .replace("{version}", &current),
            )
            .font(ui::CAPTION)
            .color(t.text_secondary),
        )
        .child(status_badge(s, k, status));

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(10.0)
        .child(info);
    if let Some(pb) = progress_block(s, k, &app.name) {
        card = card.child(pb);
    }
    card.child(card_actions(s, k, app, layer))
}
