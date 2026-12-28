//! About page — system info, license, links, quick diagnostics and self-update.
//! Ported from C# AppWatch.App.Views.AboutPage.

use crate::components::ui;
use crate::views::dialogs;
use crate::{AppState, HostCommand};
use rune::{Cx, El, col, row, text};
use rune_kit::{Button, ButtonVariant};

/// About view — system information, license, links, release notes, diagnostics.
pub fn about_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let mut container = col().w_full().gap(16.0);

    container = container.child(ui::page_header(
        &t,
        s.t("about.title"),
        s.t("about.subtitle"),
    ));

    // System info card.
    let version = s
        .t("about.version")
        .replace("{version}", env!("CARGO_PKG_VERSION"));
    let config_path = s
        .t("about.config_path")
        .replace("{path}", &s.paths.config_file.display().to_string());
    let data_path = s
        .t("about.data_path")
        .replace("{path}", &s.paths.data_root.display().to_string());
    container = container.child(ui::modern_card(
        &t,
        Some(&s.t("about.system_info")),
        vec![
            text(version).color(t.text),
            text(s.t("about.platform")).color(t.text_secondary),
            text(config_path).font(ui::CAPTION).color(t.text_secondary),
            text(data_path).font(ui::CAPTION).color(t.text_secondary),
            text(format!(
                "{}: {} / {}",
                s.t("tracked.title"),
                s.tracked_apps.len(),
                s.t("catalog.title")
            ))
            .font(ui::CAPTION)
            .color(t.text_secondary),
        ],
    ));

    // Quick actions.
    let actions = row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .items_center()
        .child(
            Button::new(s.t("about.btn_copy_system_info"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsCopySystemInfo);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("about.btn_check_updates"))
                .variant(ButtonVariant::Submit)
                .disabled(s.is_busy)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::CheckAllUpdates);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("settings.open_data_folder"))
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsOpenDataFolder);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("settings.self_update.check"))
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsSelfUpdateCheck);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("settings.self_update_title"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    dialogs::open_self_update_dialog(s);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("settings.test_sound"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsTestSound);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("settings.notification.test"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsTestNotification);
                })
                .build(&k),
        )
        .child(
            Button::new(s.t("settings.refresh_icons_now"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut AppState| {
                    s.dispatch(HostCommand::SettingsRefreshIconsNow);
                })
                .build(&k),
        );
    container = container.child(actions);

    if let Some(msg) = &s.status_message {
        container = container.child(
            col()
                .w_full()
                .padding(12.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(10.0)
                .child(text(msg.clone()).font(ui::CAPTION).color(t.text_secondary)),
        );
    }

    // License + links.
    let license_card = ui::modern_card(
        &t,
        Some(&s.t("about.license")),
        vec![
            text(s.t("about.license_text")).color(t.text),
            text(s.t("about.copyright"))
                .font(ui::CAPTION)
                .color(t.text_secondary),
        ],
    )
    .grow(1.0);
    // Real interactive links (rune_kit::Link), not dead text rows.
    const REPO: &str = "https://github.com/skllfi2/AppWatch-Rust";
    let links_card = ui::modern_card(
        &t,
        Some(&s.t("about.links")),
        vec![
            rune_kit::Link::new(s.t("about.github_repo"))
                .href(REPO)
                .build(&k),
            rune_kit::Link::new(s.t("about.release_notes"))
                .href(format!("{REPO}/releases"))
                .build(&k),
            rune_kit::Link::new(s.t("about.report_issue"))
                .href(format!("{REPO}/issues"))
                .build(&k),
            rune_kit::Link::new(s.t("about.request_feature"))
                .href(format!("{REPO}/issues/new/choose"))
                .build(&k),
        ],
    )
    .grow(1.0);
    container = container.child(
        row()
            .w_full()
            .gap(12.0)
            .flex_wrap()
            .child(license_card)
            .child(links_card),
    );

    container
}
