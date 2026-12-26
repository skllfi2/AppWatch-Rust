//! Settings page — language, theme, autostart, update policy, notifications,
//! PAT, tray, portable dir and self-update.
//! Ported from C# AppWatch.App.Views.SettingsPage.

use crate::components::ui;
use crate::views::dialogs;
use crate::{AppState, HostCommand, Language};
use appwatch_core::models::AppTheme;
use rune::{Cx, El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant};

/// A titled settings card.
fn card(s: &AppState, t: &rune::tok::Theme, title_key: &str, desc: &str, children: Vec<El>) -> El {
    let mut c = col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
        .child(
            col()
                .gap(2.0)
                .child(text(s.t(title_key)).font(ui::CARD_TITLE).color(t.text))
                .child(text(desc).font(ui::CAPTION).color(t.text_secondary)),
        );
    for child in children {
        c = c.child(child);
    }
    c
}

/// One labelled toggle row: label + description on the left, On/Off button on the right.
fn toggle_row(
    s: &AppState,
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    label: &str,
    desc: &str,
    on: bool,
    cmd: HostCommand,
) -> El {
    row()
        .w_full()
        .gap(10.0)
        .items_center()
        .flex_wrap()
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(label).font(rune::tok::type_::BODY).color(t.text))
                .child(text(desc).font(ui::CAPTION).color(t.text_secondary)),
        )
        .child(
            Button::new(if on {
                s.t("settings.auto_check.on")
            } else {
                s.t("settings.auto_check.off")
            })
            .variant(if on {
                ButtonVariant::Submit
            } else {
                ButtonVariant::Outline
            })
            .pressed(on)
            .on_press(move |s: &mut AppState| {
                s.dispatch(cmd.clone());
            })
            .build(k),
        )
}

/// Settings view.
pub fn settings_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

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
    let general_children = vec![
        row()
            .w_full()
            .gap(10.0)
            .items_center()
            .flex_wrap()
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(
                        text(s.t("settings.language"))
                            .font(rune::tok::type_::BODY)
                            .color(t.text),
                    )
                    .child(text(lang_label).font(ui::CAPTION).color(t.text_secondary)),
            )
            .child(
                Button::new(s.t("settings.language"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut AppState| {
                        let lang = match s.language {
                            Language::English => Language::Russian,
                            Language::Russian => Language::English,
                        };
                        s.dispatch(HostCommand::SetLanguage { lang });
                    })
                    .build(&k),
            ),
        row()
            .w_full()
            .gap(10.0)
            .items_center()
            .flex_wrap()
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(
                        text(s.t("settings.theme"))
                            .font(rune::tok::type_::BODY)
                            .color(t.text),
                    )
                    .child(
                        text(match s.theme {
                            AppTheme::System => s.t("settings.theme.system"),
                            AppTheme::Dark => s.t("settings.theme.dark"),
                            AppTheme::Light => s.t("settings.theme.light"),
                        })
                        .font(ui::CAPTION)
                        .color(t.text_secondary),
                    ),
            )
            .child(
                Button::new(s.t("settings.theme"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut AppState| {
                        let theme = match s.theme {
                            AppTheme::System => AppTheme::Dark,
                            AppTheme::Dark => AppTheme::Light,
                            AppTheme::Light => AppTheme::System,
                        };
                        s.dispatch(HostCommand::SetTheme { theme });
                    })
                    .build(&k),
            ),
        toggle_row(
            s,
            &t,
            &k,
            &s.t("settings.autostart.label"),
            &s.t("settings.autostart.hint"),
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
            },
        ),
    ];
    container = container.child(card(
        s,
        &t,
        "settings.general",
        &s.t("settings.general_desc"),
        general_children,
    ));

    // ---- Updates ----
    let updates_children = vec![
        toggle_row(
            s,
            &t,
            &k,
            &s.t("settings.auto_check"),
            &s.t("settings.auto_check.hint"),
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
            },
        ),
        toggle_row(
            s,
            &t,
            &k,
            &s.t("settings.auto_apply"),
            &s.t("settings.auto_apply.hint"),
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
            },
        ),
    ];
    container = container.child(card(
        s,
        &t,
        "settings.updates",
        &s.t("settings.updates_desc"),
        updates_children,
    ));

    // ---- Notifications & behavior ----
    let behavior_children = vec![
        toggle_row(
            s,
            &t,
            &k,
            &s.t("settings.toast_notifications.label"),
            &s.t("settings.toast_notifications.hint"),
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
            },
        ),
        toggle_row(
            s,
            &t,
            &k,
            &s.t("settings.sound_effects.label"),
            &s.t("settings.sound_effects.hint"),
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
            },
        ),
        toggle_row(
            s,
            &t,
            &k,
            &s.t("settings.auto_refresh_icons.label"),
            &s.t("settings.auto_refresh_icons.hint"),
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
            },
        ),
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_center()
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
            ),
    ];
    container = container.child(card(
        s,
        &t,
        "settings.behavior",
        &s.t("settings.behavior_desc"),
        behavior_children,
    ));

    // ---- GitHub PAT ----
    let pat_is_set = s.github_token_encrypted.is_some();
    let pat_children = vec![
        row().w_full().gap(8.0).flex_wrap().items_center().child(
            text(if pat_is_set {
                s.t("settings.pat_set")
            } else {
                s.t("settings.pat_set_placeholder")
            })
            .key("github-pat")
            .font(ui::CAPTION)
            .color(if pat_is_set {
                rune::tok::accent(4, is_dark)
            } else {
                t.text_secondary
            }),
        ),
        text_input(&s.pat_input, rune::tok::type_::BODY)
            .key("github-pat-input")
            .label(s.t("settings.pat_input"))
            .placeholder(s.t("settings.pat_hint"), t.text_secondary)
            .color(t.text)
            .fill(t.control_track)
            .border(1.0, t.card_border)
            .radius(8.0)
            .px(10.0)
            .h(36.0)
            .w_full()
            .on_edit(|s: &mut AppState| &mut s.pat_input),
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
    container = container.child(card(
        s,
        &t,
        "settings.tray.title",
        &s.t("settings.tray.title"),
        tray_children,
    ));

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
    container = container.child(card(
        s,
        &t,
        "settings.portable",
        &s.t("settings.install_root_desc"),
        portable_children,
    ));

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
                        dialogs::open_self_update_dialog(s);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("nav.updates"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut AppState| {
                        s.active_tab = 1;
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

    // ---- Onboarding toggle ----
    let onboarding_children = vec![toggle_row(
        s,
        &t,
        &k,
        &s.t("settings.onboarding.label"),
        &s.t("settings.onboarding_desc"),
        s.show_onboarding,
        if s.show_onboarding {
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
            }
        },
    )];
    container = container.child(card(
        s,
        &t,
        "settings.onboarding",
        &s.t("settings.onboarding_desc"),
        onboarding_children,
    ));

    container
}
