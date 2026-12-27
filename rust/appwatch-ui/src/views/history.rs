//! History page — update journal with filters, search, Clear.
//! Ported from C# AppWatch.App.Views.HistoryPage.

use crate::components::ui;
use crate::{AppState, HistoryFilter, HostCommand};
use appwatch_core::models::UpdateHistoryEntry;
use rune::{Cx, El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant};

/// History view — update history journal with search + status filter.
pub fn history_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let mut container = col().w_full().gap(16.0);

    container = container.child(ui::page_header(
        &t,
        s.t("history.title"),
        s.t("history.subtitle"),
    ));

    // Search + filters + clear.
    container = container.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .flex_wrap()
            .child(
                text_input(&s.history_search, rune::tok::type_::BODY)
                    .key("history-search")
                    .label(s.t("history.search_placeholder"))
                    .placeholder(s.t("history.search_placeholder"), t.text_secondary)
                    .color(t.text)
                    .fill(t.control_track)
                    .border(1.0, t.card_border)
                    .radius(8.0)
                    .px(10.0)
                    .h(36.0)
                    .grow(1.0)
                    .on_edit(|s: &mut AppState| &mut s.history_search),
            )
            .child(
                // Segmented control with sliding indicator (rune-kit) instead of
                // three separate on/off buttons.
                rune_kit::SegmentedControl::new(
                    &[
                        s.t("history.filter_all"),
                        s.t("history.filter_errors"),
                        s.t("history.filter_success"),
                    ],
                    Some(match s.history_filter {
                        HistoryFilter::All => 0,
                        HistoryFilter::Errors => 1,
                        HistoryFilter::Success => 2,
                    }),
                )
                .on_pick(|s: &mut AppState, i, _| match i {
                    1 => {
                        s.dispatch(HostCommand::HistoryFilterErrors);
                    }
                    2 => {
                        s.dispatch(HostCommand::HistoryFilterSuccess);
                    }
                    _ => {
                        s.dispatch(HostCommand::HistoryFilterAll);
                    }
                })
                .fit()
                .build(&k),
            )
            .child(
                Button::new(s.t("history.btn_clear"))
                    .variant(ButtonVariant::Danger)
                    .disabled(s.update_history.is_empty())
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::HistoryClear);
                    })
                    .build(&k),
            ),
    );

    let needle = s.history_search.text.trim().to_lowercase();
    let history: Vec<&UpdateHistoryEntry> = s
        .update_history
        .iter()
        .filter(|e| match s.history_filter {
            HistoryFilter::All => true,
            HistoryFilter::Errors => !e.success,
            HistoryFilter::Success => e.success,
        })
        .filter(|e| {
            needle.is_empty()
                || e.app_name.to_lowercase().contains(&needle)
                || e.from_version.to_lowercase().contains(&needle)
                || e.to_version.to_lowercase().contains(&needle)
        })
        .collect();

    // Use stat_card for better visual presentation
    container = container.child(
        row()
            .w_full()
            .gap(12.0)
            .flex_wrap()
            .items_center()
            .child(ui::stat_card(
                &t,
                &s.t("history.filter_all"),
                &s.update_history.len().to_string(),
                Some("📜"),
            ))
            .child(ui::stat_card(
                &t,
                &s.t("history.col_shown"),
                &history.len().to_string(),
                Some("👁️"),
            )),
    );

    container = container.child(ui::divider(&k));

    if s.update_history.is_empty() {
        container = container.child(
            col()
                .w_full()
                .padding(24.0)
                .gap(8.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(12.0)
                .child(
                    text(s.t("history.empty"))
                        .font(ui::CARD_TITLE)
                        .color(t.text),
                )
                .child(text(s.t("history.empty_hint")).color(t.text_secondary)),
        );
    } else if history.is_empty() {
        container = container.child(
            col()
                .w_full()
                .padding(24.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(12.0)
                .child(text(s.t("tracked.no_matching")).color(t.text_secondary)),
        );
    } else {
        for entry in &history {
            container = container.child(history_entry(s, &t, &k, is_dark, entry));
        }
    }

    container
}

/// Render a single history entry.
fn history_entry(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    entry: &UpdateHistoryEntry,
) -> El {
    let status_text = if entry.success {
        s.t("history.status_success")
    } else {
        s.t("history.status_error")
    };
    let status_variant = if entry.success {
        ui::BadgeVariant::Success
    } else {
        ui::BadgeVariant::Danger
    };
    let n_details = entry.app_name.clone();

    let mut children = vec![
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .flex_wrap()
            .child(
                text(format!("{} — {}", entry.app_name, entry.to_version))
                    .font(ui::CARD_TITLE)
                    .color(t.text),
            )
            .child(ui::badge(k, &status_text, status_variant)),
        text(format!("{} → {}", entry.from_version, entry.to_version))
            .font(ui::CAPTION)
            .color(t.text_secondary),
        text(entry.timestamp.format("%Y-%m-%d %H:%M:%S").to_string())
            .font(ui::CAPTION)
            .color(t.text_secondary),
    ];

    if let Some(notes) = &entry.release_notes
        && !notes.is_empty()
    {
        let trimmed: String = notes.chars().take(280).collect();
        children.push(
            text(trimmed)
                .font(rune::tok::type_::BODY)
                .color(t.text_secondary),
        );
    }
    if let Some(detail) = &entry.detail {
        children.push(
            text(detail.clone())
                .font(ui::CAPTION)
                .color(t.text_secondary),
        );
    }

    children.push(
        row().w_full().gap(6.0).flex_wrap().child(
            Button::new(s.t("tracked.btn_app_details"))
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::AppDetails {
                        key: n_details.clone(),
                    });
                })
                .build(&ui::kit(is_dark)),
        ),
    );

    // Use modern_card for consistent styling
    ui::modern_card(t, None, children)
}
