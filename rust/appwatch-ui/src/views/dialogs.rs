//! Modal dialogs — Add/Edit App, Import from Stars, confirmations, rollback, self-update.
//! Rendered as an overlay layer above the main shell (mounted through `rune_kit::root`).

use crate::components::ui;
use crate::{AppState, DialogKind, DialogState, HostCommand};
use appwatch_core::models::{AppCategory, TrackedApp, UpdateKind};
use rune::{El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Dialog, Kit};

/// Update kinds offered in the Add/Edit App form.
const UPDATE_KINDS: [(UpdateKind, &str); 6] = [
    (UpdateKind::PortableZip, "kind.portable_zip"),
    (UpdateKind::PortableExe, "kind.portable_exe"),
    (UpdateKind::Installer, "kind.installer"),
    (UpdateKind::WingetPackage, "kind.winget"),
    (UpdateKind::External, "kind.external"),
    (UpdateKind::FeedOrWeb, "kind.feed"),
];

/// Append the active modal dialog (if any) to the overlay layer.
pub fn dialog_layer(
    s: &AppState,
    k: &Kit,
    is_dark: bool,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
) {
    let Some(d) = &s.dialog else {
        return;
    };
    match d.kind {
        DialogKind::AddEditApp => add_edit_dialog(s, d, k, is_dark, t, layer),
        DialogKind::ImportFromStars => import_stars_dialog(s, d, k, is_dark, t, layer),
        DialogKind::ConfirmRemove => confirm_dialog(
            s,
            d,
            k,
            t,
            layer,
            "confirm-remove",
            "dialog.delete_title",
            "dialog.delete_message",
            ButtonVariant::Danger,
            "tracked.btn_remove",
            |s: &mut AppState| {
                if let Some(key) = s.dialog.as_ref().and_then(|d| d.target_key.clone()) {
                    s.dispatch(HostCommand::RemoveTrackedApp { key });
                }
                s.dialog = None;
            },
        ),
        DialogKind::ConfirmUninstall => confirm_dialog(
            s,
            d,
            k,
            t,
            layer,
            "confirm-uninstall",
            "dialog.uninstall_title",
            "dialog.uninstall_message",
            ButtonVariant::Danger,
            "tracked.btn_uninstall",
            |s: &mut AppState| {
                if let Some(key) = s.dialog.as_ref().and_then(|d| d.target_key.clone()) {
                    s.dispatch(HostCommand::UninstallApp { key });
                }
                s.dialog = None;
            },
        ),
        DialogKind::Rollback => rollback_dialog(s, d, k, t, layer),
        DialogKind::SystemScan => action_dialog(
            s,
            d,
            k,
            t,
            layer,
            "system-scan",
            "dialog.system_scanner",
            "dialog.system_scanner.desc",
            "tracked.btn_scan_system",
            |s: &mut AppState| {
                s.dispatch(HostCommand::ScanSystem);
            },
        ),
        DialogKind::BatchImport => action_dialog(
            s,
            d,
            k,
            t,
            layer,
            "batch-import",
            "dialog.batch_import",
            "dialog.batch_import.desc",
            "tracked.btn_batch_import",
            |s: &mut AppState| {
                s.dispatch(HostCommand::BatchImport);
            },
        ),
        DialogKind::SelfUpdate => self_update_dialog(s, d, k, t, layer),
        DialogKind::AppDetails => {}
    }
}

/// Simple confirmation dialog with Cancel + confirm buttons.
#[allow(clippy::too_many_arguments)]
fn confirm_dialog(
    s: &AppState,
    d: &DialogState,
    k: &Kit,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
    key: &str,
    title_key: &str,
    message_key: &str,
    variant: ButtonVariant,
    action_key: &str,
    on_confirm: fn(&mut AppState),
) {
    let target = d.target_key.clone().unwrap_or_default();
    let message = s.t(message_key).replace("{name}", &target);
    let body = col().w_full().gap(8.0).child(text(message).color(t.text));

    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.cancel"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.dialog = None)
                .build(k),
        )
        .child(
            Button::new(s.t(action_key))
                .variant(variant)
                .on_press(on_confirm)
                .build(k),
        );

    Dialog::new(key, s.t(title_key))
        .open(true)
        .width(460.0)
        .fit()
        .on_close(|s: &mut AppState| s.dialog = None)
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Rollback dialog: shows the current version and asks for confirmation.
fn rollback_dialog(
    s: &AppState,
    d: &DialogState,
    k: &Kit,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
) {
    let target = d.target_key.clone().unwrap_or_default();
    let version = s
        .tracked_apps
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&target))
        .and_then(|a| a.current_version.clone())
        .unwrap_or_default();
    let can_rollback = !version.is_empty();
    let message = if can_rollback {
        format!(
            "{} ({})",
            s.t("dialog.confirm_rollback"),
            s.t("tracked.current_version")
                .replace("{version}", &version)
        )
    } else {
        s.t("tracked.status_unknown")
    };

    let body = col().w_full().gap(8.0).child(text(message).color(t.text));
    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.cancel"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.dialog = None)
                .build(k),
        )
        .child(
            Button::new(s.t("tracked.btn_rollback"))
                .variant(ButtonVariant::Danger)
                .disabled(!can_rollback)
                .on_press(move |s: &mut AppState| {
                    let key = s
                        .dialog
                        .as_ref()
                        .and_then(|d| d.target_key.clone())
                        .unwrap_or_default();
                    let version = s
                        .tracked_apps
                        .iter()
                        .find(|a| a.name.eq_ignore_ascii_case(&key))
                        .and_then(|a| a.current_version.clone())
                        .unwrap_or_default();
                    if !version.is_empty() {
                        s.dispatch(HostCommand::RollbackApp { key, version });
                    }
                    s.dialog = None;
                })
                .build(k),
        );

    Dialog::new("rollback-dialog", s.t("dialog.rollback_version"))
        .open(true)
        .width(460.0)
        .fit()
        .on_close(|s: &mut AppState| s.dialog = None)
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Dialog that triggers one host action (system scan, batch import, ...).
#[allow(clippy::too_many_arguments)]
fn action_dialog(
    s: &AppState,
    d: &DialogState,
    k: &Kit,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
    key: &str,
    title_key: &str,
    message_key: &str,
    action_key: &str,
    on_action: fn(&mut AppState),
) {
    let message = d.message.clone().unwrap_or_else(|| s.t(message_key));
    let body = col().w_full().gap(8.0).child(text(message).color(t.text));
    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.close"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.dialog = None)
                .build(k),
        )
        .child(
            Button::new(s.t(action_key))
                .variant(ButtonVariant::Submit)
                .on_press(move |s: &mut AppState| {
                    on_action(s);
                    s.dialog = None;
                })
                .build(k),
        );

    Dialog::new(key, s.t(title_key))
        .open(true)
        .width(460.0)
        .fit()
        .on_close(|s: &mut AppState| s.dialog = None)
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Self-update dialog with Check / Apply buttons.
fn self_update_dialog(
    s: &AppState,
    d: &DialogState,
    k: &Kit,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
) {
    let message = s
        .status_message
        .clone()
        .unwrap_or_else(|| s.t("self_update.desc"));
    let body = col().w_full().gap(8.0).child(text(message).color(t.text));
    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.close"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.dialog = None)
                .build(k),
        )
        .child(
            Button::new(s.t("settings.self_update.check"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsSelfUpdateCheck);
                })
                .build(k),
        )
        .child(
            Button::new(s.t("settings.self_update.apply"))
                .variant(ButtonVariant::Submit)
                .disabled(
                    s.is_busy
                        || !(d.message.as_deref() == Some("available")
                            || s.status_message
                                .as_deref()
                                .is_some_and(|m| m.contains("self-update available"))),
                )
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsSelfUpdateApply);
                })
                .build(k),
        );

    Dialog::new("self-update", s.t("dialog.self_update"))
        .open(true)
        .width(480.0)
        .fit()
        .on_close(|s: &mut AppState| s.dialog = None)
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Import tracked apps from a GitHub user's starred repositories.
fn import_stars_dialog(
    s: &AppState,
    d: &DialogState,
    k: &Kit,
    is_dark: bool,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
) {
    let mut body = col()
        .w_full()
        .gap(8.0)
        .child(text(s.t("dialog.stars_hint")).color(t.text_secondary))
        .child(ui::labeled_input(
            s.t("dialog.stars_username"),
            ui::style_input(
                text_input(&d.name, rune::tok::type_::BODY)
                    .key("stars-username")
                    .label(s.t("dialog.stars_username"))
                    .placeholder(s.t("dialog.stars_username_ph"), t.text_secondary)
                    .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").name),
                t,
                is_dark,
            ),
            t,
        ));
    if let Some(err) = &d.error {
        body = body.child(text(err.clone()).color(rune::tok::accent(2, is_dark)));
    }

    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.cancel"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.dialog = None)
                .build(k),
        )
        .child(
            Button::new(s.t("catalog.import_from_stars"))
                .variant(ButtonVariant::Submit)
                .on_press(|s: &mut AppState| s.submit_import_stars_dialog())
                .build(k),
        );

    Dialog::new("import-stars", s.t("dialog.import_from_stars"))
        .open(true)
        .width(520.0)
        .fit()
        .on_close(|s: &mut AppState| s.dialog = None)
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Add / Edit tracked app form.
fn add_edit_dialog(
    s: &AppState,
    d: &DialogState,
    k: &Kit,
    is_dark: bool,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
) {
    let adding = d.editing_key.is_none();
    let title = if adding {
        s.t("dialog.add_title")
    } else {
        format!("{}: {}", s.t("dialog.edit_title"), d.name.text)
    };

    let field = |label_key: &str, input: El| {
        ui::labeled_input(
            s.t(label_key),
            ui::style_input(input.label(s.t(label_key)), t, is_dark),
            t,
        )
    };
    let placeholder_of = |ph_key: &str| s.t(ph_key);

    let name_input = text_input(&d.name, rune::tok::type_::BODY)
        .placeholder(placeholder_of("dialog.field_name_ph"), t.text_secondary)
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").name);
    let owner_input = text_input(&d.owner, rune::tok::type_::BODY)
        .placeholder(placeholder_of("dialog.field_owner_ph"), t.text_secondary)
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").owner);
    let repo_input = text_input(&d.repo, rune::tok::type_::BODY)
        .placeholder(placeholder_of("dialog.field_repo_ph"), t.text_secondary)
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").repo);
    let description_input = text_input(&d.description, rune::tok::type_::BODY)
        .placeholder(
            placeholder_of("dialog.field_description_ph"),
            t.text_secondary,
        )
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").description);
    let executable_input = text_input(&d.executable, rune::tok::type_::BODY)
        .placeholder(
            placeholder_of("dialog.field_executable_ph"),
            t.text_secondary,
        )
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").executable);
    let install_dir_input = text_input(&d.install_dir, rune::tok::type_::BODY)
        .placeholder(
            placeholder_of("dialog.field_install_dir_ph"),
            t.text_secondary,
        )
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").install_dir);
    let winget_input = text_input(&d.winget_id, rune::tok::type_::BODY)
        .placeholder(placeholder_of("dialog.field_winget_ph"), t.text_secondary)
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").winget_id);

    let mut body = col()
        .w_full()
        .gap(12.0)
        .child(field("dialog.field_name", name_input))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .child(field("dialog.field_owner", owner_input)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .child(field("dialog.field_repo", repo_input)),
                ),
        )
        .child(ui::caption(t, s.t("dialog.repo_hint")))
        .child(field("dialog.field_description", description_input))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .child(field("dialog.field_executable", executable_input)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .child(field("dialog.field_winget", winget_input)),
                ),
        )
        .child(field("dialog.field_install_dir", install_dir_input));

    // Category selector — standard rune-kit Select (listbox), not a row of buttons.
    let cat_opts: Vec<(AppCategory, String)> = ui::CATEGORIES
        .iter()
        .map(|(c, key)| (*c, s.t(key)))
        .collect();
    let cat_labels: Vec<&str> = cat_opts.iter().map(|(_, l)| l.as_str()).collect();
    let cat_current = cat_opts
        .iter()
        .find(|(c, _)| *c == d.category)
        .map(|(_, l)| l.as_str());
    let cat_select = rune_kit::Select::new("dialog-category", &cat_labels)
        .appearance(rune_kit::SelectAppearance::Field)
        .fill()
        .label(s.t("dialog.field_category"))
        .current(cat_current)
        .open_state(&d.category_picker, |s: &mut AppState| {
            &mut s.dialog.as_mut().expect("dialog open").category_picker
        })
        .on_choose(move |s: &mut AppState, v, _| {
            if let Some((cat, _)) = cat_opts.iter().find(|(_, l)| l == v)
                && let Some(d) = s.dialog.as_mut()
            {
                d.category = *cat;
            }
        })
        .build(k, layer);
    body = body
        .child(ui::section_title(t, s.t("dialog.field_category")))
        .child(cat_select);

    // Update source selector — standard rune-kit Select (listbox).
    let kind_opts: Vec<(UpdateKind, String)> = UPDATE_KINDS
        .iter()
        .map(|(kind, key)| (*kind, s.t(key)))
        .collect();
    let kind_labels: Vec<&str> = kind_opts.iter().map(|(_, l)| l.as_str()).collect();
    let kind_current = kind_opts
        .iter()
        .find(|(kind, _)| *kind == d.update_kind)
        .map(|(_, l)| l.as_str());
    let kind_select = rune_kit::Select::new("dialog-update-kind", &kind_labels)
        .appearance(rune_kit::SelectAppearance::Field)
        .fill()
        .label(s.t("dialog.field_update_kind"))
        .current(kind_current)
        .open_state(&d.kind_picker, |s: &mut AppState| {
            &mut s.dialog.as_mut().expect("dialog open").kind_picker
        })
        .on_choose(move |s: &mut AppState, v, _| {
            if let Some((kind, _)) = kind_opts.iter().find(|(_, l)| l == v)
                && let Some(d) = s.dialog.as_mut()
            {
                d.update_kind = *kind;
            }
        })
        .build(k, layer);
    body = body
        .child(ui::section_title(t, s.t("dialog.field_update_kind")))
        .child(kind_select);

    if let Some(err) = &d.error {
        body = body.child(
            text(err.clone())
                .key("dialog-error")
                .font(rune::tok::type_::LABEL)
                .color(rune::tok::accent(2, is_dark)),
        );
    }

    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.cancel"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.dialog = None)
                .build(k),
        )
        .child(
            Button::new(s.t("app.save"))
                .variant(ButtonVariant::Submit)
                .on_press(|s: &mut AppState| s.save_app_dialog())
                .build(k),
        );

    Dialog::new("add-edit-app", title)
        .open(true)
        .description(s.t("dialog.add_edit_app.desc"))
        .width(600.0)
        .height(620.0)
        .body_scrollable(true)
        .on_close(|s: &mut AppState| s.dialog = None)
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Parse a GitHub repository reference ("owner/repo", full URL, ...) into (owner, repo).
pub fn parse_repo_reference(raw: &str) -> Option<(String, String)> {
    let mut s = raw.trim().trim_end_matches('/').to_string();
    if s.is_empty() {
        return None;
    }
    for prefix in [
        "https://github.com/",
        "http://github.com/",
        "https://www.github.com/",
        "github.com/",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
            break;
        }
    }
    s = s.trim_end_matches(".git").to_string();
    let mut parts = s.split('/').filter(|p| !p.is_empty());
    let owner = parts.next()?.to_string();
    let repo = parts.next()?.to_string();
    if owner.contains(' ') || repo.contains(' ') {
        return None;
    }
    Some((owner, repo))
}

/// Convenience constructor used by views that open the Add/Edit dialog.
pub fn open_add_dialog(s: &mut AppState, for_catalog: bool) {
    let mut d = DialogState::add_app();
    d.add_to_catalog = for_catalog;
    s.dialog = Some(d);
}

/// Convenience constructor for edit dialogs.
pub fn open_edit_dialog(s: &mut AppState, app: &TrackedApp) {
    s.dialog = Some(DialogState::edit_app(app));
}

/// Convenience constructor for confirmation dialogs.
pub fn open_confirm_dialog(s: &mut AppState, kind: DialogKind, key: &str) {
    s.dialog = Some(DialogState::simple(
        kind,
        Some(key.to_string()),
        String::new(),
    ));
}

/// Open the rollback confirmation for `key`.
pub fn open_rollback_dialog(s: &mut AppState, key: &str) {
    s.dialog = Some(DialogState::simple(
        DialogKind::Rollback,
        Some(key.to_string()),
        String::new(),
    ));
}

/// Open the self-update dialog.
pub fn open_self_update_dialog(s: &mut AppState) {
    s.dialog = Some(DialogState::simple(
        DialogKind::SelfUpdate,
        None,
        String::new(),
    ));
}
