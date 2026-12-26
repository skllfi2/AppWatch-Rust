//! Catalog page — search, category filters, entries and catalog sources.
//! Ported from C# AppWatch.App.Views.CatalogPage.

use crate::components::ui;
use crate::views::dialogs;
use crate::{
    AppState, CatalogEntry, DialogKind, DialogState, HostCommand, category_from_key, category_key,
};
use appwatch_core::models::AppCategory;
use rune::{Cx, El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant};

/// Catalog view — browse and install applications from seed, user, and remote sources.
pub fn catalog_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let mut container = col().w_full().gap(16.0);

    container = container.child(ui::page_header(
        &t,
        s.t("catalog.title"),
        s.t("catalog.subtitle"),
    ));

    // Toolbar: search + primary actions.
    let toolbar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(
            text_input(&s.catalog_search, rune::tok::type_::BODY)
                .key("catalog-search")
                .label(s.t("catalog.search_placeholder"))
                .placeholder(s.t("catalog.search_placeholder"), t.text_secondary)
                .color(t.text)
                .fill(t.control_track)
                .border(1.0, t.card_border)
                .radius(8.0)
                .px(10.0)
                .h(36.0)
                .grow(1.0)
                .on_edit(|s: &mut AppState| &mut s.catalog_search),
        )
        .child(
            Button::new(s.t("tracked.add"))
                .variant(ButtonVariant::Submit)
                .on_press(|s: &mut AppState| {
                    dialogs::open_add_dialog(s, true);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("catalog.import_from_stars"))
                .variant(ButtonVariant::Neutral)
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
            Button::new(s.t("catalog.clear_user"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::CatalogClearMy);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("catalog.refresh_all"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    let names: Vec<String> = s
                        .config
                        .catalog_sources
                        .iter()
                        .map(|src| src.name.clone())
                        .collect();
                    for name in names {
                        s.dispatch(HostCommand::CatalogRefreshSource { name });
                    }
                    s.reload_catalog();
                })
                .build(&k),
        );
    container = container.child(toolbar);

    // Category pills derived from the entries actually present.
    let mut cats: Vec<(&'static str, AppCategory)> = Vec::new();
    for e in &s.catalog_entries {
        let cat = category_from_key(&e.category);
        let key = category_key(cat);
        if !cats.iter().any(|(k, _)| *k == key) {
            cats.push((key, cat));
        }
    }
    cats.sort_by_key(|a| ui::category_label(s, a.1));

    let mut pills = row().w_full().gap(6.0).flex_wrap().items_center();
    pills = pills.child(
        Button::new(s.t("catalog.category_all"))
            .variant(if s.catalog_category.is_none() {
                ButtonVariant::Submit
            } else {
                ButtonVariant::Outline
            })
            .pressed(s.catalog_category.is_none())
            .on_press(|s: &mut AppState| {
                s.catalog_category = None;
            })
            .build(&k),
    );
    for (_key, cat) in &cats {
        let active = s.catalog_category == Some(*cat);
        let cat = *cat;
        pills = pills.child(
            Button::new(ui::category_label(s, cat))
                .variant(if active {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Outline
                })
                .pressed(active)
                .on_press(move |s: &mut AppState| {
                    s.catalog_category = Some(cat);
                })
                .build(&k),
        );
    }
    container = container.child(pills);

    // Filter entries by category + search text using fuzzy search.
    let query = s.catalog_search.text.trim();
    let mut entries: Vec<&CatalogEntry> = s
        .catalog_entries
        .iter()
        .filter(|e| {
            let cat_ok = s
                .catalog_category
                .is_none_or(|c| category_from_key(&e.category) == c);
            
            // Use CatalogSearch for fuzzy matching if query is not empty
            if query.is_empty() {
                cat_ok
            } else {
                let score = appwatch_core::catalog_search::CatalogSearch::score(
                    Some(query),
                    Some(&e.name),
                    Some(&e.description),
                );
                cat_ok && score > 0
            }
        })
        .collect();

    // Sort by search score (descending) if query is not empty
    if !query.is_empty() {
        entries.sort_by(|a, b| {
            let score_a = appwatch_core::catalog_search::CatalogSearch::score(
                Some(query),
                Some(&a.name),
                Some(&a.description),
            );
            let score_b = appwatch_core::catalog_search::CatalogSearch::score(
                Some(query),
                Some(&b.name),
                Some(&b.description),
            );
            score_b.cmp(&score_a)
        });
    }

    // Metrics: total, shown, installed, remote sources.
    let installed = s
        .tracked_apps
        .iter()
        .filter(|a| {
            s.catalog_entries
                .iter()
                .any(|e| e.name.eq_ignore_ascii_case(&a.name))
        })
        .count();
    let metrics = row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .items_center()
        .child(ui::metric_chip(
            format!("{}: {}", s.t("catalog.title"), s.catalog_entries.len()),
            &t,
        ))
        .child(ui::metric_chip(
            format!("{}: {}", s.t("catalog.col_name"), entries.len()),
            &t,
        ))
        .child(ui::metric_chip(
            format!("{}: {}", s.t("catalog.installed"), installed),
            &t,
        ))
        .child(ui::metric_chip(
            format!(
                "{}: {}",
                s.t("catalog.add_source"),
                s.config.catalog_sources.len() + 2
            ),
            &t,
        ));
    container = container.child(metrics);

    // Entries.
    if entries.is_empty() {
        container = container.child(
            col()
                .w_full()
                .padding(24.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(12.0)
                .child(
                    text(if s.catalog_entries.is_empty() {
                        s.t("catalog.empty_long")
                    } else {
                        s.t("catalog.empty")
                    })
                    .color(t.text_secondary),
                ),
        );
    }
    for entry in entries {
        container = container.child(catalog_entry(s, &t, &k, is_dark, entry));
    }

    // Sources management.
    container = container.child(ui::section_title(&t, s.t("catalog.add_source").to_string()));
    container = container.child(sources_section(s, &t, &k));

    container
}

/// Remote + built-in catalog sources and the "add source" form.
fn sources_section(s: &AppState, t: &rune::tok::Theme, k: &rune_kit::Kit) -> El {
    let mut box_col = col().w_full().gap(10.0);

    // Built-in sources summary.
    let seed_count = s
        .catalog_entries
        .iter()
        .filter(|e| e.source == "seed")
        .count();
    let user_count = s
        .catalog_entries
        .iter()
        .filter(|e| e.source == "user" || e.source.starts_with("user:"))
        .count();
    box_col = box_col.child(
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(ui::metric_chip(format!("seed: {seed_count}"), t))
            .child(ui::metric_chip(format!("user: {user_count}"), t)),
    );

    // Configured remote sources.
    if s.config.catalog_sources.is_empty() {
        box_col = box_col.child(ui::caption(t, s.t("catalog.empty")));
    }
    for src in &s.config.catalog_sources {
        let name_toggle = src.name.clone();
        let name_refresh = src.name.clone();
        let name_remove = src.name.clone();
        box_col = box_col.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(&src.name).font(ui::CARD_TITLE).color(t.text))
                        .child(text(&src.url).font(ui::CAPTION).color(t.text_secondary)),
                )
                .child(
                    Button::new(s.t("catalog.btn_toggle_source"))
                        .variant(if src.enabled {
                            ButtonVariant::Submit
                        } else {
                            ButtonVariant::Outline
                        })
                        .pressed(src.enabled)
                        .on_press(move |s: &mut AppState| {
                            s.dispatch(HostCommand::CatalogToggleSource {
                                name: name_toggle.clone(),
                            });
                        })
                        .build(k),
                )
                .child(
                    Button::new(s.t("catalog.btn_refresh_source"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(move |s: &mut AppState| {
                            s.dispatch(HostCommand::CatalogRefreshSource {
                                name: name_refresh.clone(),
                            });
                        })
                        .build(k),
                )
                .child(
                    Button::new(s.t("catalog.btn_remove_source"))
                        .variant(ButtonVariant::Danger)
                        .on_press(move |s: &mut AppState| {
                            s.dispatch(HostCommand::CatalogRemoveSource {
                                name: name_remove.clone(),
                            });
                        })
                        .build(k),
                ),
        );
    }

    // Add source form.
    let form = col().w_full().gap(8.0).child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                col()
                    .grow(1.0)
                    .gap(4.0)
                    .child(ui::caption(t, s.t("catalog.source_name")))
                    .child(
                        text_input(&s.new_source_name, rune::tok::type_::BODY)
                            .key("new-source-name")
                            .label(s.t("catalog.source_name"))
                            .placeholder(s.t("catalog.source_name_placeholder"), t.text_secondary)
                            .color(t.text)
                            .fill(t.control_track)
                            .border(1.0, t.card_border)
                            .radius(8.0)
                            .px(10.0)
                            .h(34.0)
                            .on_edit(|s: &mut AppState| &mut s.new_source_name),
                    ),
            )
            .child(
                col()
                    .grow(1.0)
                    .gap(4.0)
                    .child(ui::caption(t, s.t("catalog.source_url")))
                    .child(
                        text_input(&s.new_source_url, rune::tok::type_::BODY)
                            .key("new-source-url")
                            .label(s.t("catalog.source_url"))
                            .placeholder(s.t("catalog.source_url_placeholder"), t.text_secondary)
                            .color(t.text)
                            .fill(t.control_track)
                            .border(1.0, t.card_border)
                            .radius(8.0)
                            .px(10.0)
                            .h(34.0)
                            .on_edit(|s: &mut AppState| &mut s.new_source_url),
                    ),
            )
            .child(
                Button::new(s.t("catalog.btn_add_source_submit"))
                    .variant(ButtonVariant::Submit)
                    .on_press(|s: &mut AppState| {
                        let name = s.new_source_name.text.trim().to_string();
                        let url = s.new_source_url.text.trim().to_string();
                        let res = s.dispatch(HostCommand::CatalogAddSource { name, url });
                        if let crate::CommandResult::Error { message } = res {
                            s.status_message = Some(message);
                        }
                    })
                    .build(k),
            ),
    );
    box_col = box_col.child(form);

    box_col
        .w_full()
        .padding(16.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
}

/// Render a single catalog entry card.
fn catalog_entry(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    is_dark: bool,
    entry: &CatalogEntry,
) -> El {
    let is_installed = s
        .tracked_apps
        .iter()
        .any(|a| a.name.eq_ignore_ascii_case(&entry.name));
    let name_install = entry.name.clone();
    let name_details = entry.name.clone();
    let name_remove = entry.name.clone();
    let source = entry.source.clone();

    let source_label = if source == "seed" {
        "seed".to_string()
    } else if source == "user" || source.starts_with("user:") {
        "user".to_string()
    } else {
        source
            .strip_prefix("remote:")
            .unwrap_or(&source)
            .to_string()
    };

    let mut badges = row().gap(6.0).flex_wrap().items_center();
    badges = badges
        .child(
            text(ui::category_label(s, category_from_key(&entry.category)))
                .font(ui::CAPTION)
                .color(t.text_secondary)
                .fill(t.control_track)
                .radius(10.0)
                .px(8.0)
                .py(3.0),
        )
        .child(
            text(source_label)
                .font(ui::CAPTION)
                .color(t.text_secondary)
                .fill(t.control_track)
                .radius(10.0)
                .px(8.0)
                .py(3.0),
        );
    if is_installed {
        badges = badges.child(
            text(s.t("catalog.installed"))
                .font(ui::CAPTION)
                .color(rune::tok::accent(4, is_dark))
                .fill(t.control_track)
                .radius(10.0)
                .px(8.0)
                .py(3.0),
        );
    }

    let mut actions = row().gap(6.0).flex_wrap().items_center();
    actions = actions
        .child(
            Button::new(s.t("catalog.install"))
                .variant(ButtonVariant::Submit)
                .disabled(s.is_busy)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::CatalogInstall {
                        name: name_install.clone(),
                    });
                })
                .build(k),
        )
        .child(
            Button::new(s.t("catalog.details"))
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::AppDetails {
                        key: name_details.clone(),
                    });
                })
                .build(k),
        );
    if source != "seed" {
        actions = actions.child(
            Button::new(s.t("catalog.btn_remove_source"))
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::CatalogRemoveFromCatalog {
                        entry_id: name_remove.clone(),
                    });
                })
                .build(k),
        );
    }

    col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(ui::monogram(&entry.name, is_dark, t))
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(&entry.name).font(ui::CARD_TITLE).color(t.text))
                        .child(
                            text(format!(
                                "{}: {}",
                                s.t("catalog.col_package"),
                                entry.package_id
                            ))
                            .font(ui::CAPTION)
                            .color(t.text_secondary),
                        ),
                ),
        )
        .child(
            text(if entry.description.is_empty() {
                "—"
            } else {
                entry.description.as_str()
            })
            .font(rune::tok::type_::BODY)
            .color(t.text_secondary),
        )
        .child(badges)
        .child(actions)
}
