//! Modal dialogs — Add/Edit App, Import from Stars, confirmations, rollback, self-update.
//! Rendered as an overlay layer above the main shell (mounted through `rune_kit::root`).

use crate::components::ui;
use crate::{AppState, DialogKind, DialogState, HostCommand};
use appwatch_core::models::{AppCategory, TrackedApp, UpdateKind};
use appwatch_infra::updater_view::UpdatePhase;
use rune::{El, col, row, text};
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
                s.close_dialog();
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
                s.close_dialog();
            },
        ),
        DialogKind::ConfirmClearHistory => confirm_dialog(
            s,
            d,
            k,
            t,
            layer,
            "confirm-clear-history",
            "dialog.clear_history_title",
            "dialog.clear_history_message",
            ButtonVariant::Danger,
            "history.btn_clear",
            |s: &mut AppState| {
                s.dispatch(HostCommand::HistoryClear);
                s.close_dialog();
            },
        ),
        DialogKind::ConfirmClearCatalog => confirm_dialog(
            s,
            d,
            k,
            t,
            layer,
            "confirm-clear-catalog",
            "dialog.clear_catalog_title",
            "dialog.clear_catalog_message",
            ButtonVariant::Danger,
            "catalog.clear_user",
            |s: &mut AppState| {
                s.dispatch(HostCommand::CatalogClearMy);
                s.close_dialog();
            },
        ),
        DialogKind::ConfirmRestoreBackup => confirm_dialog(
            s,
            d,
            k,
            t,
            layer,
            "confirm-restore-backup",
            "dialog.confirm_restore_title",
            "dialog.confirm_restore_message",
            ButtonVariant::Danger,
            "settings.restore_full_backup",
            |s: &mut AppState| {
                s.dispatch(HostCommand::SettingsRestoreFullBackup);
                s.close_dialog();
            },
        ),
        DialogKind::ConfirmClearVersionCache => confirm_dialog(
            s,
            d,
            k,
            t,
            layer,
            "confirm-clear-version-cache",
            "dialog.confirm_clear_cache_title",
            "dialog.confirm_clear_cache_message",
            ButtonVariant::Danger,
            "settings.clear_version_cache",
            |s: &mut AppState| {
                s.dispatch(HostCommand::SettingsClearVersionCache);
                s.close_dialog();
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
                .on_press(|s: &mut AppState| s.close_dialog())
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
        // Kit default is body_padded=false — without it the body content sits
        // flush against the dialog edges (audit finding: "некорректный UI").
        .body_padded(true)
        .on_close(|s: &mut AppState| s.close_dialog())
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
                .on_press(|s: &mut AppState| s.close_dialog())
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
                    s.close_dialog();
                })
                .build(k),
        );

    Dialog::new("rollback-dialog", s.t("dialog.rollback_version"))
        .open(true)
        .width(460.0)
        .fit()
        // Kit default is body_padded=false — without it the body content sits
        // flush against the dialog edges (audit finding: "некорректный UI").
        .body_padded(true)
        .on_close(|s: &mut AppState| s.close_dialog())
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
                .on_press(|s: &mut AppState| s.close_dialog())
                .build(k),
        )
        .child(
            Button::new(s.t(action_key))
                .variant(ButtonVariant::Submit)
                .on_press(move |s: &mut AppState| {
                    on_action(s);
                    s.close_dialog();
                })
                .build(k),
        );

    Dialog::new(key, s.t(title_key))
        .open(true)
        .width(460.0)
        .fit()
        // Kit default is body_padded=false — without it the body content sits
        // flush against the dialog edges (audit finding: "некорректный UI").
        .body_padded(true)
        .on_close(|s: &mut AppState| s.close_dialog())
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Self-update dialog: one flow — Check → Download (progress bar) → Ready /
/// DownloadRequired → "Restart and install" / "Open download". Error → text +
/// Retry (re-check).
fn self_update_dialog(
    s: &AppState,
    _d: &DialogState,
    k: &Kit,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
) {
    let mirror = s.update_mirror();
    let phase = mirror
        .as_ref()
        .map(|m| m.phase)
        .unwrap_or(UpdatePhase::Disabled);
    let version = mirror
        .as_ref()
        .and_then(|m| m.version.clone())
        .unwrap_or_default();
    let progress = mirror.as_ref().and_then(|m| m.progress);

    // Body: phase-driven status text.
    let message = match phase {
        UpdatePhase::Downloading => match progress {
            Some(p) => s.ts(
                "status.self_update_downloading",
                &[("version", &version), ("pct", &format!("{:.0}", p * 100.0))],
            ),
            None => s.ts("status.self_update_downloading", &[("version", &version)]),
        },
        UpdatePhase::Ready => s.ts("status.self_update_ready", &[("version", &version)]),
        UpdatePhase::DownloadRequired => s.ts(
            "status.self_update_download_required",
            &[("version", &version)],
        ),
        UpdatePhase::Checking => s.t("status.self_update_checking"),
        UpdatePhase::Installing => s.t("status.self_update_applying"),
        UpdatePhase::UpToDate => s.t("status.self_update_uptodate"),
        UpdatePhase::Installed => s.ts(
            "status.self_update_toast_installed",
            &[("version", &version)],
        ),
        UpdatePhase::Error => mirror
            .as_ref()
            .and_then(|m| m.error.clone())
            .unwrap_or_default(),
        UpdatePhase::Disabled | UpdatePhase::Idle | UpdatePhase::Starting => {
            s.t("status.self_update_unavailable")
        }
    };

    let mut body = col()
        .w_full()
        .gap(8.0)
        .child(text(message.clone()).color(t.text));
    if let Some(p) = progress {
        body = body.child(ui::progress_bar(k, Some(p), Some(message.as_str())));
    }

    // Check / install / open download, gated by real machine state.
    let can_install = matches!(phase, UpdatePhase::Ready | UpdatePhase::DownloadRequired);
    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.close"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.close_dialog())
                .build(k),
        )
        .child(
            Button::new(s.t("settings.self_update.check"))
                .variant(ButtonVariant::Neutral)
                .disabled(s.is_busy && phase != UpdatePhase::Error)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SelfUpdateCheck);
                })
                .build(k),
        )
        .child(
            Button::new(if can_install {
                match phase {
                    UpdatePhase::Ready => s.t("self_update.btn.install_restart"),
                    UpdatePhase::DownloadRequired => s.t("self_update.btn.open_download"),
                    _ => s.t("settings.self_update.apply"),
                }
            } else {
                s.t("settings.self_update.apply")
            })
            .variant(ButtonVariant::Submit)
            .disabled(s.is_busy || !can_install)
            .on_press(|s: &mut AppState| {
                s.dispatch(HostCommand::SelfUpdateInstall);
            })
            .build(k),
        );

    Dialog::new("self-update", s.t("dialog.self_update"))
        .open(true)
        .width(520.0)
        .fit()
        .body_padded(true)
        .on_close(|s: &mut AppState| s.close_dialog())
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Import tracked apps from a GitHub user's starred repositories.
fn import_stars_dialog(
    s: &AppState,
    d: &DialogState,
    k: &Kit,
    _is_dark: bool,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
) {
    let mut body = col()
        .w_full()
        .gap(8.0)
        .child(text(s.t("dialog.stars_hint")).color(t.text_secondary))
        .child(
            // Kit TextField: visible label + field chrome come from the kit.
            rune_kit::TextField::new(s.t("dialog.stars_username"), &d.name)
                .placeholder(s.t("dialog.stars_username_ph"))
                .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").name)
                .build(k)
                .key("stars-username"),
        );
    if let Some(err) = &d.error {
        // Semantic danger color instead of a brittle `tok::accent(index)`.
        body = body.child(text(err.clone()).color(k.c.danger.fg));
    }

    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.cancel"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.close_dialog())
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
        .body_padded(true)
        .on_close(|s: &mut AppState| s.close_dialog())
        .child(body)
        .footer(footer)
        .build(k, layer);
}

/// Add / Edit tracked app form.
fn add_edit_dialog(
    s: &AppState,
    d: &DialogState,
    k: &Kit,
    _is_dark: bool,
    t: &rune::tok::Theme,
    layer: &mut Vec<El>,
) {
    let adding = d.editing_key.is_none();
    let title = if adding {
        s.t("dialog.add_title")
    } else {
        format!("{}: {}", s.t("dialog.edit_title"), d.name.text)
    };

    // Kit TextField: each field draws its own visible label + bordered input;
    // the old hand-styled `labeled_input`/`style_input` wrappers are gone.
    let name_field = rune_kit::TextField::new(s.t("dialog.field_name"), &d.name)
        .placeholder(s.t("dialog.field_name_ph"))
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").name)
        .build(k);
    let owner_field = rune_kit::TextField::new(s.t("dialog.field_owner"), &d.owner)
        .placeholder(s.t("dialog.field_owner_ph"))
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").owner)
        .build(k);
    let repo_field = rune_kit::TextField::new(s.t("dialog.field_repo"), &d.repo)
        .placeholder(s.t("dialog.field_repo_ph"))
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").repo)
        .build(k);
    let description_field =
        rune_kit::TextField::new(s.t("dialog.field_description"), &d.description)
            .placeholder(s.t("dialog.field_description_ph"))
            .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").description)
            .build(k);
    let executable_field = rune_kit::TextField::new(s.t("dialog.field_executable"), &d.executable)
        .placeholder(s.t("dialog.field_executable_ph"))
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").executable)
        .build(k);
    let install_dir_field =
        rune_kit::TextField::new(s.t("dialog.field_install_dir"), &d.install_dir)
            .placeholder(s.t("dialog.field_install_dir_ph"))
            .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").install_dir)
            .build(k);
    let winget_field = rune_kit::TextField::new(s.t("dialog.field_winget"), &d.winget_id)
        .placeholder(s.t("dialog.field_winget_ph"))
        .on_edit(|s: &mut AppState| &mut s.dialog.as_mut().expect("dialog open").winget_id)
        .build(k);

    let mut body = col()
        .w_full()
        .gap(12.0)
        .child(name_field)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(col().grow(1.0).child(owner_field))
                .child(col().grow(1.0).child(repo_field)),
        )
        .child(ui::caption(t, s.t("dialog.repo_hint")))
        .child(description_field)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(col().grow(1.0).child(executable_field))
                .child(col().grow(1.0).child(winget_field)),
        )
        .child(install_dir_field);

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
    // Category + update kind share one row as two columns; each kit Select
    // draws its own visible label, so the section titles that used to sit
    // above them duplicated both labels ("Категория" twice).
    body = body.child(
        row()
            .w_full()
            .gap(10.0)
            .child(col().grow(1.0).child(cat_select))
            .child(col().grow(1.0).child(kind_select)),
    );

    if let Some(err) = &d.error {
        body = body.child(
            text(err.clone())
                .key("dialog-error")
                .font(rune::tok::type_::LABEL)
                .color(k.c.danger.fg),
        );
    }

    let footer = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(s.t("app.cancel"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| s.close_dialog())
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
        // body_padded + scrollable: the (true, true) kit branch keeps the
        // padding on an inner column so the bottom pad stays reachable at max
        // scroll. Without it the form sat flush against the dialog edges.
        .body_padded(true)
        .body_scrollable(true)
        .on_close(|s: &mut AppState| s.close_dialog())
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
    s.open_dialog(d);
}

/// Convenience constructor for edit dialogs.
pub fn open_edit_dialog(s: &mut AppState, app: &TrackedApp) {
    s.open_dialog(DialogState::edit_app(app));
}

/// Convenience constructor for confirmation dialogs.
pub fn open_confirm_dialog(s: &mut AppState, kind: DialogKind, key: &str) {
    s.open_dialog(DialogState::simple(
        kind,
        Some(key.to_string()),
        String::new(),
    ));
}

/// Open the rollback confirmation for `key`.
pub fn open_rollback_dialog(s: &mut AppState, key: &str) {
    s.open_dialog(DialogState::simple(
        DialogKind::Rollback,
        Some(key.to_string()),
        String::new(),
    ));
}

/// Open the self-update dialog.
pub fn open_self_update_dialog(s: &mut AppState) {
    s.open_dialog(DialogState::simple(
        DialogKind::SelfUpdate,
        None,
        String::new(),
    ));
}
