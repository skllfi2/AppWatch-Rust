//! Catalog page — search, category filters, entries and catalog sources.
//! Ported from C# AppWatch.App.Views.CatalogPage.

use crate::components::ui;
use crate::views::dialogs;
use crate::{
    AppState, CatalogEntry, DialogKind, DialogState, HostCommand, category_from_key, category_key,
};
use appwatch_core::models::AppCategory;
use rune::{Cx, El, col, row, text};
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
            rune_kit::TextInput::new(&s.catalog_search)
                .label(s.t("catalog.search_placeholder"))
                .placeholder(s.t("catalog.search_placeholder"))
                .on_edit(|s: &mut AppState| &mut s.catalog_search)
                // No .width(None): 100% width would wrap the toolbar buttons.
                .build(&k)
                .key("catalog-search")
                .grow(1.0),
        )
        .child(
            // View-mode toggle shared with the Tracked Apps page (one global
            // preference): cards vs compact rows.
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
        )
        // No "add tracked app" button here: manual adding lives on the Apps
        // page only (the catalog is discovery — "Установить" turns an entry
        // into a tracked app, and tracked entries link back to App Details).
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
                    // Destructive: confirm before removing user entries.
                    dialogs::open_confirm_dialog(s, DialogKind::ConfirmClearCatalog, "");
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

    // Category filter — one standard segmented control (same pattern as the
    // Tracked Apps filters), not a row of pressed-state buttons.
    let mut pill_labels: Vec<String> = vec![s.t("catalog.category_all")];
    for (_key, cat) in &cats {
        pill_labels.push(ui::category_label(s, *cat));
    }
    let pill_labels: Vec<&str> = pill_labels.iter().map(String::as_str).collect();
    let selected_idx = match s.catalog_category {
        None => 0,
        Some(cat) => cats.iter().position(|(_, c)| *c == cat).map_or(0, |p| p + 1),
    };
    let cats_for_pick = cats.clone();
    let category_control = rune_kit::SegmentedControl::new(&pill_labels, Some(selected_idx))
        .on_pick(move |s: &mut AppState, i, _| {
            s.catalog_category = if i == 0 {
                None
            } else {
                cats_for_pick.get(i - 1).map(|(_, c)| *c)
            };
        })
        .fit()
        .build(&k);
    container = container.child(category_control);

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
    // Metrics row (theme SVG glyphs, never emoji).
    let metrics = row()
        .w_full()
        .gap(12.0)
        .flex_wrap()
        .items_center()
        .child(ui::stat_card(
            &t,
            &s.t("catalog.total"),
            &s.catalog_entries.len().to_string(),
            Some(&rune_theme_opencode::icons::BULLET_LIST),
        ))
        .child(ui::stat_card(
            &t,
            &s.t("catalog.shown"),
            &entries.len().to_string(),
            Some(&rune_kit::glyphs::EYE),
        ))
        .child(ui::stat_card(
            &t,
            &s.t("catalog.installed"),
            &installed.to_string(),
            Some(&rune_kit::glyphs::CIRCLE_CHECK),
        ))
        .child(ui::stat_card(
            &t,
            &s.t("catalog.sources"),
            &(s.config.catalog_sources.len() + 2).to_string(),
            Some(&rune_theme_opencode::icons::LINK),
        ));
    container = container.child(metrics);

    container = container.child(ui::divider(&k));

    // Entries.
    if entries.is_empty() {
        let msg = if s.catalog_entries.is_empty() {
            s.t("catalog.empty_long")
        } else {
            s.t("catalog.empty")
        };
        container = container.child(ui::empty_state(&t, &k, &msg, None));
    }
    for entry in entries {
        container = container.child(if s.view_mode_cards {
            catalog_entry(s, &t, &k, is_dark, entry)
        } else {
            catalog_entry_compact(s, &t, &k, is_dark, entry)
        });
    }

    // Sources management.
    container = container.child(ui::section_title(&t, s.t("catalog.add_source").to_string()));
    container = container.child(sources_section(s, &t, &k));

    container
}

/// Remote + built-in catalog sources and the "add source" form.
fn sources_section(s: &AppState, t: &rune::tok::Theme, k: &rune_kit::Kit) -> El {
    let mut children: Vec<El> = Vec::new();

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
    children.push(
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(ui::metric_chip(k, format!("seed: {seed_count}")))
            .child(ui::metric_chip(k, format!("user: {user_count}"))),
    );

    // Configured remote sources.
    if s.config.catalog_sources.is_empty() {
        children.push(ui::caption(t, s.t("catalog.empty")));
    }
    for src in &s.config.catalog_sources {
        let name_toggle = src.name.clone();
        let name_refresh = src.name.clone();
        let name_remove = src.name.clone();
        children.push(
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
                .child(ui::switch(
                    k,
                    &format!("source-switch-{name_toggle}"),
                    &src.name,
                    src.enabled,
                    move |s: &mut AppState| {
                        s.dispatch(HostCommand::CatalogToggleSource {
                            name: name_toggle.clone(),
                        });
                    },
                ))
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
                )
                // Stable identity for the dynamic source list (rune
                // reassigns identity of unkeyed siblings otherwise).
                .key(format!("catalog-source-{}", src.name)),
        );
    }

    // Add source form.
    let form = col().w_full().gap(8.0).child(
        row()
            .w_full()
            .gap(8.0)
            // Kit TextField: the visible label is part of the component.
            .child(
                col()
                    .grow(1.0)
                    .child(
                        rune_kit::TextField::new(s.t("catalog.source_name"), &s.new_source_name)
                            .placeholder(s.t("catalog.source_name_placeholder"))
                            .on_edit(|s: &mut AppState| &mut s.new_source_name)
                            .build(&k)
                            .key("new-source-name"),
                    ),
            )
            .child(
                col()
                    .grow(1.0)
                    .child(
                        rune_kit::TextField::new(s.t("catalog.source_url"), &s.new_source_url)
                            .placeholder(s.t("catalog.source_url_placeholder"))
                            .on_edit(|s: &mut AppState| &mut s.new_source_url)
                            .build(&k)
                            .key("new-source-url"),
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
                            s.notify(message);
                        }
                    })
                    .build(k),
            ),
    );
    children.push(form);

    // Use modern_card for consistent styling
    ui::modern_card(t, None, children)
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

    // Use ui::badge for consistent styling
    let mut badges = row().gap(6.0).flex_wrap().items_center();
    badges = badges
        .child(ui::badge(
            k,
            &ui::category_label(s, category_from_key(&entry.category)),
            ui::BadgeVariant::Subtle,
        ))
        .child(ui::badge(k, &source_label, ui::BadgeVariant::Subtle));
    if is_installed {
        badges = badges.child(ui::badge(
            k,
            &s.t("catalog.tracked_badge"),
            ui::BadgeVariant::Success,
        ));
    }

    let mut actions = row().gap(6.0).flex_wrap().items_center();
    if is_installed {
        // Already tracked: the catalog's job ends here — the primary action
        // jumps to the tracked entry (App Details) instead of offering a
        // duplicate "install".
        actions = actions.child(
            Button::new(s.t("catalog.details"))
                .variant(ButtonVariant::Submit)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::AppDetails {
                        key: name_details.clone(),
                    });
                })
                .build(k),
        );
    } else {
        actions = actions.child(
            Button::new(s.t("catalog.install"))
                .variant(ButtonVariant::Submit)
                .disabled(s.is_busy)
                .on_press(move |s: &mut AppState| {
                    s.dispatch(HostCommand::CatalogInstall {
                        name: name_install.clone(),
                    });
                })
                .build(k),
        );
    }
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

    // Use modern_card for consistent styling
    let header = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(ui::app_avatar(s, &entry.name, is_dark, t))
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
        );

    let description_text = text(if entry.description.is_empty() {
        "—"
    } else {
        entry.description.as_str()
    })
    .font(rune::tok::type_::BODY)
    .color(t.text_secondary);

    // Badges left, actions right: one footer row instead of two stacked ones.
    let footer = row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .items_center()
        .child(badges)
        .child(row().grow(1.0).justify_end().child(actions));

    ui::modern_card(t, None, vec![header, description_text, footer])
        .key(format!("catalog-entry-{}", entry.name))
}

/// Compact one-line catalog entry — the Catalog twin of the Tracked page's
/// compact rows (shares the global view-mode toggle). Avatar, name, package
/// id and badges on the left, the single action on the right.
fn catalog_entry_compact(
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
    let name_action = entry.name.clone();

    let mut info = row().gap(8.0).items_center().flex_wrap();
    info = info
        .child(ui::app_avatar(s, &entry.name, is_dark, t))
        .child(text(&entry.name).font(ui::CARD_TITLE).color(t.text))
        .child(
            text(&entry.package_id)
                .font(ui::CAPTION)
                .color(t.text_secondary),
        )
        .child(ui::badge(
            k,
            &ui::category_label(s, category_from_key(&entry.category)),
            ui::BadgeVariant::Subtle,
        ));
    if is_installed {
        info = info.child(ui::badge(
            k,
            &s.t("catalog.tracked_badge"),
            ui::BadgeVariant::Success,
        ));
    }

    // Tracked entries link to App Details; fresh ones install (start tracking).
    let action = if is_installed {
        Button::new(s.t("catalog.details"))
            .variant(ButtonVariant::Neutral)
            .on_press(move |s: &mut AppState| {
                s.dispatch(HostCommand::AppDetails {
                    key: name_action.clone(),
                });
            })
            .build(k)
    } else {
        Button::new(s.t("catalog.install"))
            .variant(ButtonVariant::Neutral)
            .disabled(s.is_busy)
            .on_press(move |s: &mut AppState| {
                s.dispatch(HostCommand::CatalogInstall {
                    name: name_action.clone(),
                });
            })
            .build(k)
    };

    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(k.radius.xl)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(info)
                .child(row().grow(1.0).justify_end().child(action)),
        )
        .key(format!("catalog-compact-{}", entry.name))
}
