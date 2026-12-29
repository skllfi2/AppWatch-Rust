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
            text(s.ts(
                "about.counts",
                &[
                    ("tracked", &s.tracked_apps.len().to_string()),
                    ("catalog", &s.catalog_entries.len().to_string()),
                ],
            ))
            .font(ui::CAPTION)
            .color(t.text_secondary),
        ],
    ));

    // Quick actions — diagnostics entry points only. Update checks, the data
    // folder, sound/notification tests and icon refresh live on their own
    // pages (Tracked Apps / Settings); duplicating them here was the audit's
    // "About overload" finding. The status message stays on the sidebar
    // footer (single channel), so no inline status card here either.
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
            Button::new(s.t("settings.self_update_title"))
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut AppState| {
                    dialogs::open_self_update_dialog(s);
                })
                .build(&k),
        );
    container = container.child(actions);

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
    );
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
    );
    // Grow wrappers (min 300 pt each): the w_full cards fill their wrappers,
    // so the pair shares the row side by side. Putting grow directly on the
    // w_full cards wrapped them one-per-line (a 100%-wide item monopolises
    // its flex line) — the two columns used to stack vertically.
    container = container.child(
        row()
            .w_full()
            .gap(12.0)
            .flex_wrap()
            .child(col().grow(1.0).min_w(300.0).child(license_card))
            .child(col().grow(1.0).min_w(300.0).child(links_card)),
    );

    container
}
