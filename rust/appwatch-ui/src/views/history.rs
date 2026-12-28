//! History page — update journal with filters, search, Clear.
//! Ported from C# AppWatch.App.Views.HistoryPage.
//!
//! The journal is a standard `rune_kit::Table` (virtualised, sortable,
//! keyboard-navigable) instead of a stack of hand-rolled cards.

use crate::components::ui;
use crate::{AppState, HistoryFilter, HostCommand};
use appwatch_core::models::UpdateHistoryEntry;
use rune::{Cx, El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Cell, SortDir, Table, TableColumn};
use std::borrow::Cow;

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
                .on_pick(|s: &mut AppState, i, _| {
                    match i {
                        1 => s.dispatch(HostCommand::HistoryFilterErrors),
                        2 => s.dispatch(HostCommand::HistoryFilterSuccess),
                        _ => s.dispatch(HostCommand::HistoryFilterAll),
                    };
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
    // Visible entries index the master journal (the table re-sorts the master
    // list itself; these indices are recomputed every frame).
    let visible: Vec<usize> = s
        .update_history
        .iter()
        .enumerate()
        .filter(|(_, e)| match s.history_filter {
            HistoryFilter::All => true,
            HistoryFilter::Errors => !e.success,
            HistoryFilter::Success => e.success,
        })
        .filter(|(_, e)| {
            needle.is_empty()
                || e.app_name.to_lowercase().contains(&needle)
                || e.from_version.to_lowercase().contains(&needle)
                || e.to_version.to_lowercase().contains(&needle)
        })
        .map(|(i, _)| i)
        .collect();

    // Metrics row (theme SVG glyphs, never emoji).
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
                Some(&rune_theme_opencode::icons::OUTLINE_LIST_CHANGELOG),
            ))
            .child(ui::stat_card(
                &t,
                &s.t("history.col_shown"),
                &visible.len().to_string(),
                Some(&rune_kit::glyphs::EYE),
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
    } else if visible.is_empty() {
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
        container = container.child(history_table(s, &k, visible));
    }

    container
}

/// Truncated one-line note for the table's notes column (`Cell::text` adds the
/// full-text tooltip on truncation).
fn entry_note(e: &UpdateHistoryEntry) -> String {
    let notes = e
        .release_notes
        .as_deref()
        .filter(|n| !n.is_empty())
        .or(e.detail.as_deref())
        .unwrap_or("");
    notes.chars().take(280).collect()
}

/// The standard rune-kit table over the visible journal entries.
fn history_table(s: &AppState, k: &rune_kit::Kit, visible: Vec<usize>) -> El {
    let v1 = visible.clone();
    let v2 = visible.clone();
    let v3 = visible.clone();
    let kb = k.clone();

    Table::new(
        |s: &AppState| &s.history_table,
        |s: &mut AppState| &mut s.history_table,
        move |_| v1.len(),
        move |s: &AppState, i| {
            let e = &s.update_history[v2[i]];
            Cow::Owned(format!("{}-{}", e.timestamp.timestamp_micros(), e.app_name))
        },
    )
    .key("history-table")
    .name(s.t("history.title"))
    .zebra(true)
    .column(
        TableColumn::new("app", s.t("winget.col_name"))
            .flex(1.5)
            .min(120.0)
            .sortable(),
    )
    .column(TableColumn::new("transition", s.t("history.col_version")).width(170.0))
    .column(
        TableColumn::new("status", "")
            .label(s.t("general.status"))
            .width(140.0),
    )
    .column(
        TableColumn::new("date", s.t("history.col_date"))
            .width(160.0)
            .sortable(),
    )
    .column(
        TableColumn::new("notes", s.t("history.col_notes"))
            .flex(2.0)
            .min(160.0),
    )
    .column(TableColumn::new("actions", "").width(170.0))
    .cell(move |s: &AppState, i, col| {
        let e: &UpdateHistoryEntry = &s.update_history[v3[i]];
        match col {
            "app" => Cell::text(&e.app_name),
            "transition" => Cell::text(format!("{} → {}", e.from_version, e.to_version)).mono(),
            "status" => {
                let (badge_text, variant) = if e.success {
                    (s.t("history.status_success"), ui::BadgeVariant::Success)
                } else {
                    (s.t("history.status_error"), ui::BadgeVariant::Danger)
                };
                Cell::el(ui::badge(&kb, &badge_text, variant))
            }
            "date" => Cell::text(e.timestamp.format("%Y-%m-%d %H:%M:%S").to_string()),
            "notes" => Cell::text(entry_note(e)),
            _ => {
                let n = e.app_name.clone();
                Cell::el(
                    Button::new(s.t("tracked.btn_app_details"))
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut AppState| {
                            s.dispatch(HostCommand::AppDetails { key: n.clone() });
                        })
                        .build(&kb),
                )
            }
        }
    })
    .on_sort(|s: &mut AppState, col, dir, _| {
        let desc = matches!(dir, SortDir::Descending);
        match col {
            "app" => s.update_history.sort_by_key(|e| e.app_name.to_lowercase()),
            "date" => s.update_history.sort_by_key(|e| e.timestamp),
            _ => {}
        }
        if desc {
            s.update_history.reverse();
        }
    })
    .build(s, k)
    // The table brings its own scroll viewport; bound it so it does not collapse
    // inside the page-level scroll column.
    .h(560.0)
}
