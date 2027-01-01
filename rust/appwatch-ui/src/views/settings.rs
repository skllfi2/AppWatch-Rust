//! Settings page — language, theme, autostart, update policy, notifications,
//! PAT, tray, portable dir and self-update.
//! Ported from C# AppWatch.App.Views.SettingsPage.

use crate::components::ui;
use crate::views::dialogs;
use crate::{AppState, DialogKind, HostCommand, Language, Tab, UiSound};
use appwatch_core::models::AppTheme;
use rune::{Cx, El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant};

/// A titled settings card using modern_card component.
fn card(s: &AppState, t: &rune::tok::Theme, title_key: &str, desc: &str, children: Vec<El>) -> El {
    let mut header_children = vec![
        text(s.t(title_key)).font(ui::CARD_TITLE).color(t.text),
        text(desc).font(ui::CAPTION).color(t.text_secondary),
    ];
    header_children.extend(children);

    ui::modern_card(t, None, header_children)
}

/// OpenCode-style settings row (mirrors `features/settings/src/rows.rs::
/// setting_row` in OpenCode desktop): title + description on the left, the
/// control right-aligned and centred against the text.
///
/// The text column shrinks and the description wraps: without `min_w(0)` +
/// `shrink` a long hint's max-content width pushes the right-hand control
/// past the card edge (the VirusTotal row's switch landed off-screen).
fn setting_row(t: &rune::tok::Theme, title: &str, desc: &str, control: El) -> El {
    row()
        .w_full()
        .gap(16.0)
        .py(10.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(4.0)
                .child(text(title).font(rune::tok::type_::BODY).color(t.text))
                .child(text(desc).font(ui::CAPTION).color(t.text_secondary).wrap()),
        )
        .child(control.shrink())
}

/// OpenCode-style settings switch: delegates to the shared `ui::switch`
/// (`.web()` variant of `rune_kit::Switch`, 4 pt row padding).
fn settings_switch(k: &rune_kit::Kit, key: &str, label: &str, on: bool, cmd: HostCommand) -> El {
    ui::switch(k, key, label, on, move |s: &mut AppState| {
        s.dispatch(cmd.clone());
    })
}

/// OpenCode-style settings card (`rows.rs::list` + `section`): a titled card
/// whose rows sit flush against each other, separated by thin rules.
fn settings_card(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    title_key: &str,
    desc: &str,
    rows: Vec<El>,
) -> El {
    let mut list = col().w_full();
    for (i, row_el) in rows.into_iter().enumerate() {
        if i > 0 {
            list = list.child(ui::divider(k));
        }
        list = list.child(row_el);
    }
    ui::modern_card(
        t,
        None,
        vec![
            text(s.t(title_key)).font(ui::CARD_TITLE).color(t.text),
            text(desc).font(ui::CAPTION).color(t.text_secondary),
            list,
        ],
    )
}

/// Settings view.
pub fn settings_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit_for(s, cx, is_dark);

    let mut container = col().w_full().gap(16.0);
    container = container.child(ui::page_header(
        &t,
        s.t("settings.title"),
        s.t("settings.subtitle"),
    ));

    // ---- General ----
    let lang_label = match s.language {
        Language::English => s
            .t("settings.language.current")
            .replace("{name}", "English")
            .replace("{code}", "en"),
        Language::Russian => s
            .t("settings.language.current")
            .replace("{name}", "Русский")
            .replace("{code}", "ru"),
    };
    // Language and theme are choices from a fixed set — standard rune-kit
    // segmented controls, not cycle-through buttons.
    let lang_idx = match s.language {
        Language::English => 0,
        Language::Russian => 1,
    };
    let language_control = rune_kit::SegmentedControl::new(
        &[
            Language::English.name().to_string(),
            Language::Russian.name().to_string(),
        ],
        Some(lang_idx),
    )
    .on_pick(|s: &mut AppState, i, _| {
        let lang = if i == 1 {
            Language::Russian
        } else {
            Language::English
        };
        s.dispatch(HostCommand::SetLanguage { lang });
    })
    .fit()
    .build(&k);
    let theme_value = match s.theme {
        AppTheme::System => s.t("settings.theme.system"),
        AppTheme::Dark => s.t("settings.theme.dark"),
        AppTheme::Light => s.t("settings.theme.light"),
    };
    let theme_idx = match s.theme {
        AppTheme::System => 0,
        AppTheme::Dark => 1,
        AppTheme::Light => 2,
    };
    let theme_control = rune_kit::SegmentedControl::new(
        &[
            s.t("settings.theme.system"),
            s.t("settings.theme.dark"),
            s.t("settings.theme.light"),
        ],
        Some(theme_idx),
    )
    .on_pick(|s: &mut AppState, i, _| {
        let theme = match i {
            1 => AppTheme::Dark,
            2 => AppTheme::Light,
            _ => AppTheme::System,
        };
        s.dispatch(HostCommand::SetTheme { theme });
    })
    .fit()
    .build(&k);
    let autostart_label = s.t("settings.autostart.label");
    let general_rows = vec![
        setting_row(&t, &s.t("settings.language"), &lang_label, language_control),
        setting_row(&t, &s.t("settings.theme"), &theme_value, theme_control),
        setting_row(
            &t,
            &autostart_label,
            &s.t("settings.autostart.hint"),
            settings_switch(
                &k,
                "autostart-switch",
                &autostart_label,
                s.autostart_enabled,
                HostCommand::SettingsSave {
                    language: None,
                    theme: None,
                    auto_check_enabled: None,
                    auto_apply_updates: None,
                    check_interval_hours: None,
                    install_root: None,
                    github_token: None,
                    show_onboarding: None,
                    toast_notifications_enabled: None,
                    sound_effects_enabled: None,
                    auto_refresh_icons: None,
                    autostart_enabled: Some(!s.autostart_enabled),
                    strict_verification: None,
                    vt_check_enabled: None,
                    vt_api_key: None,
                    self_update_install_on_quit: None,
                },
            ),
        ),
    ];
    container = container.child(settings_card(
        s,
        &t,
        &k,
        "settings.general",
        &s.t("settings.general_desc"),
        general_rows,
    ));
    container = container.child(ui::divider(&k));

    // ---- Updates ----
    let auto_check_label = s.t("settings.auto_check");
    let auto_apply_label = s.t("settings.auto_apply");
    // Background check interval — preset segments. The monitor reads the
    // value when it starts, so changes apply after a restart (the hint says
    // so); values outside the presets map to the 24 h segment.
    const INTERVAL_HOURS: [i32; 5] = [6, 12, 24, 72, 168];
    let interval_idx = INTERVAL_HOURS
        .iter()
        .position(|&h| h == s.config.check_interval_hours)
        .unwrap_or(2);
    let hour_suffix = s.t("settings.interval_hours_suffix");
    let day_suffix = s.t("settings.interval_days_suffix");
    let interval_labels = [
        format!("6 {hour_suffix}"),
        format!("12 {hour_suffix}"),
        format!("24 {hour_suffix}"),
        format!("3 {day_suffix}"),
        format!("7 {day_suffix}"),
    ];
    let interval_labels: Vec<&str> = interval_labels.iter().map(String::as_str).collect();
    let interval_control = rune_kit::SegmentedControl::new(&interval_labels, Some(interval_idx))
        .on_pick(|s: &mut AppState, i, _| {
            let hours = INTERVAL_HOURS[i.min(INTERVAL_HOURS.len() - 1)];
            s.dispatch(HostCommand::SettingsSave {
                language: None,
                theme: None,
                auto_check_enabled: None,
                auto_apply_updates: None,
                check_interval_hours: Some(hours),
                install_root: None,
                github_token: None,
                show_onboarding: None,
                toast_notifications_enabled: None,
                sound_effects_enabled: None,
                auto_refresh_icons: None,
                autostart_enabled: None,
                strict_verification: None,
                vt_check_enabled: None,
                vt_api_key: None,
                self_update_install_on_quit: None,
            });
        })
        .fit()
        .build(&k);
    // VirusTotal API key — edited in place (masked like the PAT field),
    // persisted on Enter via on_action. The explicit label gives the field
    // the accessible name screen readers require (rune a11y warning).
    let vt_key_input = rune_kit::TextInput::new(&s.vt_key_input)
        .secure()
        .label(s.t("settings.vt_api_key"))
        .on_edit(|s: &mut AppState| &mut s.vt_key_input)
        .on_action(|s: &mut AppState, _tx| {
            s.dispatch(HostCommand::SettingsSave {
                language: None,
                theme: None,
                auto_check_enabled: None,
                auto_apply_updates: None,
                check_interval_hours: None,
                install_root: None,
                github_token: None,
                show_onboarding: None,
                toast_notifications_enabled: None,
                sound_effects_enabled: None,
                auto_refresh_icons: None,
                autostart_enabled: None,
                strict_verification: None,
                vt_check_enabled: None,
                vt_api_key: Some(s.vt_key_input.text.clone()),
                self_update_install_on_quit: None,
            });
        })
        .build(&k)
        .key("vt-api-key-input");
    let updates_rows = vec![
        setting_row(
            &t,
            &auto_check_label,
            &s.t("settings.auto_check.hint"),
            settings_switch(
                &k,
                "auto-check-switch",
                &auto_check_label,
                s.auto_check_enabled,
                HostCommand::SettingsSave {
                    language: None,
                    theme: None,
                    auto_check_enabled: Some(!s.auto_check_enabled),
                    auto_apply_updates: None,
                    check_interval_hours: None,
                    install_root: None,
                    github_token: None,
                    show_onboarding: None,
                    toast_notifications_enabled: None,
                    sound_effects_enabled: None,
                    auto_refresh_icons: None,
                    autostart_enabled: None,
                    strict_verification: None,
                    vt_check_enabled: None,
                    vt_api_key: None,
                    self_update_install_on_quit: None,
                },
            ),
        ),
        setting_row(
            &t,
            &auto_apply_label,
            &s.t("settings.auto_apply.hint"),
            settings_switch(
                &k,
                "auto-apply-switch",
                &auto_apply_label,
                s.auto_apply_updates,
                HostCommand::SettingsSave {
                    language: None,
                    theme: None,
                    auto_check_enabled: None,
                    auto_apply_updates: Some(!s.auto_apply_updates),
                    check_interval_hours: None,
                    install_root: None,
                    github_token: None,
                    show_onboarding: None,
                    toast_notifications_enabled: None,
                    sound_effects_enabled: None,
                    auto_refresh_icons: None,
                    autostart_enabled: None,
                    strict_verification: None,
                    vt_check_enabled: None,
                    vt_api_key: None,
                    self_update_install_on_quit: None,
                },
            ),
        ),
        setting_row(
            &t,
            &s.t("settings.check_interval"),
            &s.t("settings.check_interval.hint"),
            interval_control,
        ),
        // ---- Download integrity hardening ----
        setting_row(
            &t,
            &s.t("settings.strict_verification"),
            &s.t("settings.strict_verification.hint"),
            settings_switch(
                &k,
                "strict-verification-switch",
                &s.t("settings.strict_verification"),
                s.config.strict_verification,
                HostCommand::SettingsSave {
                    language: None,
                    theme: None,
                    auto_check_enabled: None,
                    auto_apply_updates: None,
                    check_interval_hours: None,
                    install_root: None,
                    github_token: None,
                    show_onboarding: None,
                    toast_notifications_enabled: None,
                    sound_effects_enabled: None,
                    auto_refresh_icons: None,
                    autostart_enabled: None,
                    strict_verification: Some(!s.config.strict_verification),
                    vt_check_enabled: None,
                    vt_api_key: None,
                    self_update_install_on_quit: None,
                },
            ),
        ),
        setting_row(
            &t,
            &s.t("settings.vt_check"),
            &s.t("settings.vt_check.hint"),
            settings_switch(
                &k,
                "vt-check-switch",
                &s.t("settings.vt_check"),
                s.config.vt_check_enabled,
                HostCommand::SettingsSave {
                    language: None,
                    theme: None,
                    auto_check_enabled: None,
                    auto_apply_updates: None,
                    check_interval_hours: None,
                    install_root: None,
                    github_token: None,
                    show_onboarding: None,
                    toast_notifications_enabled: None,
                    sound_effects_enabled: None,
                    auto_refresh_icons: None,
                    autostart_enabled: None,
                    strict_verification: None,
                    vt_check_enabled: Some(!s.config.vt_check_enabled),
                    vt_api_key: None,
                    self_update_install_on_quit: None,
                },
            ),
        ),
        setting_row(
            &t,
            &s.t("settings.vt_api_key"),
            &s.t("settings.vt_api_key.hint"),
            vt_key_input,
        ),
    ];
    container = container.child(settings_card(
        s,
        &t,
        &k,
        "settings.updates",
        &s.t("settings.updates_desc"),
        updates_rows,
    ));

    // ---- Notifications & behavior ----
    let toast_label = s.t("settings.toast_notifications.label");
    let win11_label = s.t("settings.win11_style");
    let sound_label = s.t("settings.sound_effects.label");
    let icons_label = s.t("settings.auto_refresh_icons.label");
    let test_buttons = row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .items_center()
        .py(10.0)
        .child(
            Button::new(s.t("settings.test_sound"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsTestSound);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("settings.notification.test"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut AppState| {
                    let title = s.t("notification.title");
                    let body = s.t("notification.test_desc");
                    s.dispatch(HostCommand::NotificationShow { title, body });
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("settings.refresh_icons_now"))
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsRefreshIconsNow);
                })
                .build(&k),
        );
    let behavior_rows = vec![
        setting_row(
            &t,
            &toast_label,
            &s.t("settings.toast_notifications.hint"),
            settings_switch(
                &k,
                "toast-notifications-switch",
                &toast_label,
                s.config.toast_notifications_enabled,
                HostCommand::SettingsSave {
                    language: None,
                    theme: None,
                    auto_check_enabled: None,
                    auto_apply_updates: None,
                    check_interval_hours: None,
                    install_root: None,
                    github_token: None,
                    show_onboarding: None,
                    toast_notifications_enabled: Some(!s.config.toast_notifications_enabled),
                    sound_effects_enabled: None,
                    auto_refresh_icons: None,
                    autostart_enabled: None,
                    strict_verification: None,
                    vt_check_enabled: None,
                    vt_api_key: None,
                    self_update_install_on_quit: None,
                },
            ),
        ),
        // «Windows 11 Style» (Fluent / Mica): the hot-toggle — the DWM backdrop
        // attribute flips through Rune's public API (`Tx::set_window_backdrop`),
        // the view swaps to the translucent palettes on the next frame, and the
        // window's HWND is never recreated (it is created transparent from the
        // start; see main.rs). Below Windows 11 22H2 the backdrop never
        // activates and the view keeps the standard opaque theme on its own —
        // the safe fallback. The backdrop request goes through the shared
        // `win11::requested_backdrop`, the same function the startup path uses,
        // so the two can never drift apart.
        setting_row(
            &t,
            &win11_label,
            &s.t("settings.win11_style.hint"),
            ui::switch_tx(
                &k,
                "win11-style-switch",
                &win11_label,
                s.win11_style,
                |s: &mut AppState, tx: &mut Tx| {
                    // rune-kit Switch semantics: flip our own state on press.
                    s.win11_style = !s.win11_style;
                    tx.set_window_backdrop(crate::win11::requested_backdrop(s.win11_style));
                    // Gated inside by the "Sound effects" setting.
                    s.ui_sound(UiSound::Invoke);
                    let _ = s.save_config();
                    tx.instant();
                },
            ),
        ),
        setting_row(
            &t,
            &sound_label,
            &s.t("settings.sound_effects.hint"),
            settings_switch(
                &k,
                "sound-effects-switch",
                &sound_label,
                s.config.sound_effects_enabled,
                HostCommand::SettingsSave {
                    language: None,
                    theme: None,
                    auto_check_enabled: None,
                    auto_apply_updates: None,
                    check_interval_hours: None,
                    install_root: None,
                    github_token: None,
                    show_onboarding: None,
                    toast_notifications_enabled: None,
                    sound_effects_enabled: Some(!s.config.sound_effects_enabled),
                    auto_refresh_icons: None,
                    autostart_enabled: None,
                    strict_verification: None,
                    vt_check_enabled: None,
                    vt_api_key: None,
                    self_update_install_on_quit: None,
                },
            ),
        ),
        setting_row(
            &t,
            &icons_label,
            &s.t("settings.auto_refresh_icons.hint"),
            settings_switch(
                &k,
                "auto-refresh-icons-switch",
                &icons_label,
                s.config.auto_refresh_icons,
                HostCommand::SettingsSave {
                    language: None,
                    theme: None,
                    auto_check_enabled: None,
                    auto_apply_updates: None,
                    check_interval_hours: None,
                    install_root: None,
                    github_token: None,
                    show_onboarding: None,
                    toast_notifications_enabled: None,
                    sound_effects_enabled: None,
                    auto_refresh_icons: Some(!s.config.auto_refresh_icons),
                    autostart_enabled: None,
                    strict_verification: None,
                    vt_check_enabled: None,
                    vt_api_key: None,
                    self_update_install_on_quit: None,
                },
            ),
        ),
        test_buttons,
    ];
    container = container.child(settings_card(
        s,
        &t,
        &k,
        "settings.behavior",
        &s.t("settings.behavior_desc"),
        behavior_rows,
    ));
    container = container.child(ui::divider(&k));

    // ---- GitHub PAT ----
    let pat_is_set = s.github_token_encrypted.is_some();
    let pat_status_text = if pat_is_set {
        s.t("settings.pat_set")
    } else {
        s.t("settings.pat_set_placeholder")
    };
    let pat_children = vec![
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(ui::badge(
                &k,
                &pat_status_text,
                if pat_is_set {
                    ui::BadgeVariant::Success
                } else {
                    ui::BadgeVariant::Warning
                },
            )),
        // Kit TextInput with `.secure()`: the token is masked while typing
        // (the old hand-styled field showed it in plain text).
        rune_kit::TextInput::new(&s.pat_input)
            .secure()
            .label(s.t("settings.pat_input"))
            .placeholder(s.t("settings.pat_hint"))
            .width(None)
            .on_edit(|s: &mut AppState| &mut s.pat_input)
            .build(&k)
            .key("github-pat-input")
            .w_full(),
        row()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(
                Button::new(s.t("settings.pat_save"))
                    .variant(ButtonVariant::Submit)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::SettingsSavePat);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("settings.pat_clear"))
                    .variant(ButtonVariant::Ghost)
                    .disabled(!pat_is_set)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::SettingsClearPat);
                    })
                    .build(&k),
            ),
    ];
    container = container.child(card(
        s,
        &t,
        "settings.github_pat",
        &s.t("settings.pat_hint"),
        pat_children,
    ));

    // ---- Tray ----
    let tray_children = vec![
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(
                Button::new(s.t("settings.tray.show"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::TrayShow);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("settings.tray.hide"))
                    .variant(ButtonVariant::Outline)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::TrayHide);
                    })
                    .build(&k),
            ),
    ];
    let tray_card = card(
        s,
        &t,
        "settings.tray.title",
        &s.t("settings.tray.desc"),
        tray_children,
    );

    // ---- Portable install ----
    let portable_dir: String = s
        .config
        .install_root
        .clone()
        .unwrap_or_else(|| s.paths.data_root.to_string_lossy().to_string());
    let portable_children = vec![
        text(format!(
            "{}: {}",
            s.t("settings.install_root.label"),
            portable_dir
        ))
        .key("install-root")
        .font(ui::CAPTION)
        .color(t.text_secondary),
        row()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(
                Button::new(s.t("settings.browse_portable"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::SettingsBrowsePortableDir);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("settings.reset_portable"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::SettingsResetPortableDir);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("settings.open_data_folder"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::SettingsOpenDataFolder);
                    })
                    .build(&k),
            ),
    ];
    let portable_card = card(
        s,
        &t,
        "settings.portable",
        &s.t("settings.install_root_desc"),
        portable_children,
    );

    // ---- Self-update ----
    let self_update_children = vec![
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_center()
            .child(
                Button::new(s.t("settings.self_update.check"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut AppState| {
                        // Open the self-update dialog and run the feed check there.
                        crate::updater::dispatch_check(s);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("settings.go_to_updates"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut AppState| {
                        s.active_tab = Tab::Updates;
                    })
                    .build(&k),
            ),
    ];
    container = container.child(card(
        s,
        &t,
        "settings.self_update_title",
        &s.t("settings.self_update.hint"),
        self_update_children,
    ));

    // ---- Data & maintenance ----
    let maintenance_rows = vec![
        setting_row(
            &t,
            &s.t("settings.export_import_title"),
            &s.t("settings.export_import_desc"),
            row()
                .gap(8.0)
                .flex_wrap()
                .items_center()
                .child(
                    Button::new(s.t("settings.export_apps"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(|s: &mut AppState| {
                            s.dispatch(HostCommand::SettingsExportApps);
                        })
                        .build(&k),
                )
                .child(
                    Button::new(s.t("settings.import_apps"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(|s: &mut AppState| {
                            s.dispatch(HostCommand::SettingsImportApps);
                        })
                        .build(&k),
                ),
        ),
        setting_row(
            &t,
            &s.t("settings.backup_title"),
            &s.t("settings.backup_desc"),
            row()
                .gap(8.0)
                .flex_wrap()
                .items_center()
                .child(
                    Button::new(s.t("settings.export_full_backup"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(|s: &mut AppState| {
                            s.dispatch(HostCommand::SettingsExportFullBackup);
                        })
                        .build(&k),
                )
                .child(
                    Button::new(s.t("settings.restore_full_backup"))
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut AppState| {
                            // Replaces the whole config — confirm first.
                            dialogs::open_confirm_dialog(s, DialogKind::ConfirmRestoreBackup, "");
                        })
                        .build(&k),
                ),
        ),
        setting_row(
            &t,
            &s.t("settings.clean_title"),
            &s.t("settings.clean_desc"),
            row()
                .gap(8.0)
                .flex_wrap()
                .items_center()
                .child(
                    Button::new(s.t("settings.clean_temp"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(|s: &mut AppState| {
                            s.dispatch(HostCommand::SettingsCleanTempFiles);
                        })
                        .build(&k),
                )
                .child(
                    Button::new(s.t("settings.clear_version_cache"))
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut AppState| {
                            // Deletes archived versions (rollback breaks) — confirm.
                            dialogs::open_confirm_dialog(
                                s,
                                DialogKind::ConfirmClearVersionCache,
                                "",
                            );
                        })
                        .build(&k),
                ),
        ),
    ];
    container = container.child(settings_card(
        s,
        &t,
        &k,
        "settings.data_maintenance_title",
        &s.t("settings.data_maintenance_desc"),
        maintenance_rows,
    ));

    // ---- Onboarding toggle ----
    let onboarding_label = s.t("settings.onboarding.label");
    let onboarding_cmd = if s.show_onboarding {
        HostCommand::OnboardingSkip
    } else {
        HostCommand::SettingsSave {
            language: None,
            theme: None,
            auto_check_enabled: None,
            auto_apply_updates: None,
            check_interval_hours: None,
            install_root: None,
            github_token: None,
            show_onboarding: Some(true),
            toast_notifications_enabled: None,
            sound_effects_enabled: None,
            auto_refresh_icons: None,
            autostart_enabled: None,
            strict_verification: None,
            vt_check_enabled: None,
            vt_api_key: None,
            self_update_install_on_quit: None,
        }
    };
    let onboarding_rows = vec![setting_row(
        &t,
        &onboarding_label,
        &s.t("settings.onboarding_desc"),
        settings_switch(
            &k,
            "onboarding-switch",
            &onboarding_label,
            s.show_onboarding,
            onboarding_cmd,
        ),
    )];
    let onboarding_card = settings_card(
        s,
        &t,
        &k,
        "settings.onboarding",
        &s.t("settings.onboarding_desc"),
        onboarding_rows,
    );

    // ---- Advanced (collapsed by default) ----
    // Rarely-touched controls (tray, portable install, onboarding) move out of
    // the main scroll into one disclosure — the page drops from nine stacked
    // cards to six plus a header.
    let advanced = rune_kit::Collapsible::new(s.t("settings.advanced_title"), s.advanced_open)
        .key("settings-advanced")
        .on_toggle(|s: &mut AppState| {
            s.advanced_open = !s.advanced_open;
        })
        .child(
            col()
                .w_full()
                .gap(12.0)
                .pt(8.0)
                .child(tray_card)
                .child(portable_card)
                .child(onboarding_card),
        )
        .build(&k);
    container = container.child(advanced);

    container
}
