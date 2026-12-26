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
                Button::new(s.t("history.filter_all"))
                    .variant(if s.history_filter == HistoryFilter::All {
                        ButtonVariant::Submit
                    } else {
                        ButtonVariant::Outline
                    })
                    .pressed(s.history_filter == HistoryFilter::All)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::HistoryFilterAll);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("history.filter_errors"))
                    .variant(if s.history_filter == HistoryFilter::Errors {
                        ButtonVariant::Submit
                    } else {
                        ButtonVariant::Outline
                    })
                    .pressed(s.history_filter == HistoryFilter::Errors)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::HistoryFilterErrors);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("history.filter_success"))
                    .variant(if s.history_filter == HistoryFilter::Success {
                        ButtonVariant::Submit
                    } else {
                        ButtonVariant::Outline
                    })
                    .pressed(s.history_filter == HistoryFilter::Success)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::HistoryFilterSuccess);
                    })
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

    container = container.child(
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(ui::metric_chip(
                format!("{}: {}", s.t("history.filter_all"), s.update_history.len()),
                &t,
            ))
            .child(ui::metric_chip(
                format!("{}: {}", s.t("history.col_shown"), history.len()),
                &t,
            )),
    );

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
            container = container.child(history_entry(s, &t, is_dark, entry));
        }
    }

    container
}

/// Render a single history entry.
fn history_entry(
    s: &AppState,
    t: &rune::tok::Theme,
    is_dark: bool,
    entry: &UpdateHistoryEntry,
) -> El {
    let status_key = if entry.success {
        "history.status_success"
    } else {
        "history.status_error"
    };
    let status_color = if entry.success {
        rune::tok::accent(4, is_dark)
    } else {
        rune::tok::accent(2, is_dark)
    };
    let n_details = entry.app_name.clone();

    let mut card = col()
        .w_full()
        .padding(14.0)
        .gap(6.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(10.0)
        .child(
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
                .child(
                    text(s.t(status_key))
                        .font(ui::CAPTION)
                        .color(status_color)
                        .fill(t.control_track)
                        .radius(10.0)
                        .px(8.0)
                        .py(3.0),
                ),
        )
        .child(
            text(format!("{} → {}", entry.from_version, entry.to_version))
                .font(ui::CAPTION)
                .color(t.text_secondary),
        )
        .child(
            text(entry.timestamp.format("%Y-%m-%d %H:%M:%S").to_string())
                .font(ui::CAPTION)
                .color(t.text_secondary),
        );

    if let Some(notes) = &entry.release_notes
        && !notes.is_empty()
    {
        let trimmed: String = notes.chars().take(280).collect();
        card = card.child(
            text(trimmed)
                .font(rune::tok::type_::BODY)
                .color(t.text_secondary),
        );
    }
    if let Some(detail) = &entry.detail {
        card = card.child(
            text(detail.clone())
                .font(ui::CAPTION)
                .color(t.text_secondary),
        );
    }

    card.child(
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
    )
}
