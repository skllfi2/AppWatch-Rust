//! Updates page — available updates summary with QuickCheck, Update All, Stop and progress.
//! Ported from C# AppWatch.App.Views.UpdatesPage.

use crate::components::ui;
use crate::views::tracked_apps::{effective_status, latest_version, progress_block};
use crate::{AppState, HostCommand};
use appwatch_core::models::{TrackedApp, UpdateStatus};
use rune::{Cx, El, col, row, text};
use rune_kit::{Button, ButtonVariant};

/// Updates view — list of apps with available updates and update controls.
pub fn updates_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let mut container = col().w_full().gap(16.0);

    container = container.child(ui::page_header(
        &t,
        s.t("updates.title"),
        s.t("updates.subtitle"),
    ));

    let updates: Vec<&TrackedApp> = s
        .tracked_apps
        .iter()
        .filter(|a| effective_status(s, a) == Some(UpdateStatus::UpdateAvailable))
        .collect();
    let errors: Vec<&TrackedApp> = s
        .tracked_apps
        .iter()
        .filter(|a| effective_status(s, a) == Some(UpdateStatus::Error))
        .collect();
    let up_to_date = s
        .tracked_apps
        .iter()
        .filter(|a| effective_status(s, a) == Some(UpdateStatus::UpToDate))
        .count();

    let actions = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(
            Button::new(s.t("updates.btn_quick_check"))
                .variant(ButtonVariant::Submit)
                .disabled(s.is_busy)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::CheckAllUpdates);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("updates.btn_update_all"))
                .variant(ButtonVariant::Neutral)
                .disabled(s.is_busy || updates.is_empty())
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::UpdateAll);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("updates.btn_stop"))
                .variant(ButtonVariant::Danger)
                .disabled(!s.is_busy)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::StopUpdateAll);
                })
                .build(&k),
        );
    container = container.child(actions);

    // Metrics row (theme SVG glyphs, never emoji).
    let metrics = row()
        .w_full()
        .gap(12.0)
        .flex_wrap()
        .items_center()
        .child(ui::stat_card(
            &t,
            &s.t("tracked.filter_updates"),
            &updates.len().to_string(),
            Some(&rune_theme_opencode::icons::ARROW_UP),
        ))
        .child(ui::stat_card(
            &t,
            &s.t("tracked.filter_errors"),
            &errors.len().to_string(),
            Some(&rune_kit::glyphs::WARNING),
        ))
        .child(ui::stat_card(
            &t,
            &s.t("tracked.filter_up_to_date"),
            &up_to_date.to_string(),
            Some(&rune_kit::glyphs::CIRCLE_CHECK),
        ))
        .child(ui::stat_card(
            &t,
            &s.t("tracked.filter_all"),
            &s.tracked_apps.len().to_string(),
            Some(&rune_theme_opencode::icons::BULLET_LIST),
        ));
    container = container.child(metrics);

    container = container.child(ui::divider(&k));

    if s.is_busy {
        // Indeterminate progress while the operation's fraction is unknown.
        container = container.child(ui::modern_card(
            &t,
            None,
            vec![
                text(format!(
                    "{}…",
                    s.status_message
                        .clone()
                        .unwrap_or_else(|| s.t("updates.checking"))
                ))
                .color(t.text),
                ui::progress_bar(&k, None, Some(&s.t("updates.checking"))),
            ],
        ));
    }

    if updates.is_empty() {
        container = container.child(
            col()
                .w_full()
                .padding(24.0)
                .gap(8.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(12.0)
                .child(
                    text(s.t("updates.empty"))
                        .font(ui::CARD_TITLE)
                        .color(t.text),
                )
                .child(text(s.t("updates.empty_hint")).color(t.text_secondary)),
        );
    } else {
        for app in &updates {
            container = container.child(update_card(s, &t, &k, is_dark, app));
        }
    }

    container
}

/// Render a single update card.
fn update_card(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    app: &TrackedApp,
) -> El {
    let current = app
        .current_version
        .clone()
        .unwrap_or_else(|| "—".to_string());
    let latest = latest_version(s, app).unwrap_or_else(|| "—".to_string());
    let n_update = app.name.clone();
    let n_check = app.name.clone();
    let n_details = app.name.clone();

    let mut body = col().grow(1.0).gap(6.0);
    body = body
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(ui::app_avatar(s, &app.name, is_dark, t))
                .child(text(&app.name).font(ui::CARD_TITLE).color(t.text)),
        )
        .child(
            row()
                .gap(10.0)
                .flex_wrap()
                .items_center()
                .child(
                    text(
                        s.t("tracked.current_version")
                            .replace("{version}", &current),
                    )
                    .font(ui::CAPTION)
                    .color(t.text_secondary),
                )
                .child(
                    text(s.t("tracked.latest_version").replace("{version}", &latest))
                        .font(ui::CAPTION)
                        .color(rune::tok::accent(3, is_dark)),
                )
                .child(ui::badge(
                    k,
                    &s.t("tracked.status_update_available"),
                    ui::BadgeVariant::Accent,
                )),
        );
    if let Some(pb) = progress_block(s, k, &app.name) {
        body = body.child(pb);
    }

    let actions = row()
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
            Button::new(s.t("tracked.btn_app_details"))
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::AppDetails {
                        key: n_details.clone(),
                    });
                })
                .build(k),
        );

    // Use modern_card for consistent styling
    ui::modern_card(t, None, vec![body, actions])
}
