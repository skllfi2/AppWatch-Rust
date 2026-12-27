//! Package Tools page — install/manage WinGet, Scoop and Chocolatey packages.
//! Ported from C# AppWatch.App.Views.PackageToolsPage.

use crate::components::ui;
use crate::{AppState, HostCommand};
use rune::{Cx, El, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant};

/// Package Tools view — package managers (winget, scoop, choco) and global packages.
pub fn package_tools_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let mut container = col().w_full().gap(16.0);

    container = container.child(ui::page_header(
        &t,
        s.t("package_tools.title"),
        s.t("package_tools.subtitle"),
    ));

    // Install a package via one of the supported managers.
    let mut tool_row = row().w_full().gap(6.0).flex_wrap().items_center();
    for (tool, key) in [
        ("winget", "nav.winget"),
        ("scoop", "package_tools.scoop"),
        ("choco", "package_tools.choco"),
    ] {
        let active = s.package_tool == tool;
        tool_row = tool_row.child(
            Button::new(s.t(key))
                .variant(if active {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Outline
                })
                .pressed(active)
                .on_press(move |s: &mut AppState| {
                    s.package_tool = tool.to_string();
                })
                .build(&k),
        );
    }

    let install_card = col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
        .child(ui::section_title(&t, s.t("package_tools.btn_install")))
        .child(tool_row)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(
                    text_input(&s.package_input, rune::tok::type_::BODY)
                        .key("package-install-input")
                        .label(s.t("package_tools.btn_install"))
                        .placeholder(
                            s.t("package_tools.placeholder_install_global"),
                            t.text_secondary,
                        )
                        .color(t.text)
                        .fill(t.control_track)
                        .border(1.0, t.card_border)
                        .radius(8.0)
                        .px(10.0)
                        .h(36.0)
                        .grow(1.0)
                        .on_edit(|s: &mut AppState| &mut s.package_input),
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
        );
    container = container.child(install_card);
    container = container.child(ui::divider(&t));

    // Package managers themselves.
    container = container.child(ui::section_title(&t, s.t("package_tools.global")));
    let managers = [
        ("scoop", "package_tools.scoop"),
        ("choco", "package_tools.choco"),
    ];
    for (tool, key) in managers {
        let tool_clone = tool.to_string();
        let icon = match tool {
            "scoop" => "📦",
            "choco" => "🍫",
            _ => "📦",
        };
        container = container.child(
            row()
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .items_center()
                .flex_wrap()
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            row()
                                .gap(8.0)
                                .items_center()
                                .child(text(icon).font(ui::CARD_TITLE).color(t.text))
                                .child(text(s.t(key)).font(ui::CARD_TITLE).color(t.text)),
                        )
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

    // Update everything WinGet knows about.
    container = container.child(
        row()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .items_center()
            .flex_wrap()
            .fill(t.card)
            .border(1.0, t.card_border)
            .radius(10.0)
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

    if let Some(msg) = &s.status_message {
        container = container.child(ui::caption(&t, msg.clone()));
    }

    container
}
