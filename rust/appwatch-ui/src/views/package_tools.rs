//! Package Tools page — install/manage WinGet, Scoop and Chocolatey packages.
//! Ported from C# AppWatch.App.Views.PackageToolsPage.

use crate::components::ui;
use crate::{AppState, HostCommand};
use rune::{Cx, El, col, row, text};
use rune_kit::{Button, ButtonVariant};

/// Package Tools view — package managers (winget, scoop, choco) and global packages.
pub fn package_tools_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit_for(s, cx, is_dark);

    let mut container = col().w_full().gap(16.0);

    container = container.child(ui::page_header(
        &t,
        s.t("package_tools.title"),
        s.t("package_tools.subtitle"),
    ));

    // Page-level progress: the bulk-update button runs the same WinGet
    // upgrade pipeline, so a long batch needs visible proof on this page.
    if let Some(banner) = ui::busy_banner(s, &k) {
        container = container.child(banner);
    }

    // Install a package via one of the supported managers — one standard
    // segmented control instead of a row of toggle buttons.
    let tool_idx = match s.package_tool.as_str() {
        "scoop" => 1,
        "choco" => 2,
        _ => 0,
    };
    let tool_row = rune_kit::SegmentedControl::new(
        &[
            s.t("nav.winget"),
            s.t("package_tools.scoop"),
            s.t("package_tools.choco"),
        ],
        Some(tool_idx),
    )
    .on_pick(|s: &mut AppState, i, _| {
        s.package_tool = match i {
            1 => "scoop",
            2 => "choco",
            _ => "winget",
        }
        .to_string();
    })
    .fit()
    .build(&k);

    let install_card = ui::modern_card(
        &t,
        Some(&s.t("package_tools.btn_install")),
        vec![
            tool_row,
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(
                    rune_kit::TextInput::new(&s.package_input)
                        .label(s.t("package_tools.btn_install"))
                        .placeholder(s.t("package_tools.placeholder_install_global"))
                        .on_edit(|s: &mut AppState| &mut s.package_input)
                        // No .width(None): 100% width would wrap the button.
                        .build(&k)
                        .key("package-install-input")
                        .grow(1.0),
                )
                .child(
                    Button::new(s.t("package_tools.btn_install"))
                        .variant(ButtonVariant::Submit)
                        .disabled(s.is_busy)
                        .on_press(|s: &mut AppState| {
                            let name = s.package_input.text.trim().to_string();
                            if name.is_empty() {
                                s.status_message =
                                    Some(s.t("package_tools.placeholder_install_global"));
                            } else {
                                let tool = s.package_tool.clone();
                                s.dispatch(HostCommand::PackageToolsInstall { tool, name });
                            }
                        })
                        .build(&k),
                ),
        ],
    );
    container = container.child(install_card);
    container = container.child(ui::divider(&k));

    // Package managers + bulk update: one card with three rows. The old layout
    // spent a full-width bordered row (mostly empty space) on each lone button.
    let mut maintenance_rows: Vec<El> = Vec::new();
    let managers = [
        ("scoop", "package_tools.scoop"),
        ("choco", "package_tools.choco"),
    ];
    for (tool, key) in managers {
        let tool_clone = tool.to_string();
        maintenance_rows.push(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .flex_wrap()
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(s.t(key)).font(ui::CARD_TITLE).color(t.text))
                        .child(
                            text(format!("{}: {tool}", s.t("package_tools.btn_install")))
                                .font(ui::CAPTION)
                                .color(t.text_secondary),
                        ),
                )
                .child(
                    Button::new(s.t("package_tools.btn_install"))
                        .variant(ButtonVariant::Neutral)
                        .disabled(s.is_busy)
                        .on_press(move |s: &mut AppState| {
                            s.dispatch(HostCommand::PackageToolsInstall {
                                tool: tool_clone.clone(),
                                name: String::new(),
                            });
                        })
                        .build(&k),
                ),
        );
    }
    maintenance_rows.push(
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
                        text(s.t("package_tools.btn_update_selected"))
                            .font(ui::CARD_TITLE)
                            .color(t.text),
                    )
                    .child(
                        text(s.t("package_tools.subtitle"))
                            .font(ui::CAPTION)
                            .color(t.text_secondary),
                    ),
            )
            .child(
                Button::new(s.t("package_tools.btn_update_selected"))
                    .variant(ButtonVariant::Neutral)
                    .disabled(s.is_busy)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::PackageToolsUpdateSelected);
                    })
                    .build(&k),
            ),
    );
    container = container.child(ui::modern_card(
        &t,
        Some(&s.t("package_tools.global")),
        maintenance_rows,
    ));

    // The status message lives on the sidebar footer (single channel).
    container
}
