//! Onboarding wizard — welcome screen shown on first launch.
//! Ported from C# AppWatch.App.Views.Onboarding.

use crate::components::ui;
use crate::{AppState, HostCommand};
use rune::{Cx, El, col, row, text};
use rune_kit::{Button, ButtonVariant};

/// Onboarding wizard — welcome, 4 feature slides, Get Started / Skip.
pub fn onboarding_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let (is_dark, t) = ui::appearance(s, cx);
    let k = ui::kit(is_dark);

    let mut container = col().w_full().gap(16.0);

    container = container.child(ui::page_header(
        &t,
        s.t("onboarding.title"),
        s.t("onboarding.description"),
    ));

    let features = [
        "onboarding.feature1",
        "onboarding.feature2",
        "onboarding.feature3",
        "onboarding.feature4",
    ];
    for (i, key) in features.iter().enumerate() {
        container = container.child(
            row()
                .w_full()
                .padding(14.0)
                .gap(12.0)
                .items_center()
                .fill(t.card)
                .border(1.0, t.card_border)
                .radius(k.radius.xl)
                .child(
                    col()
                        .w(32.0)
                        .h(32.0)
                        .center()
                        .radius(16.0)
                        .fill(t.control_track)
                        .shrink()
                        .child(
                            text(format!("{}", i + 1))
                                .font(ui::CARD_TITLE)
                                .color(rune::tok::accent(0, is_dark)),
                        ),
                )
                .child(
                    text(s.t(key))
                        .font(rune::tok::type_::BODY)
                        .color(t.text)
                        .grow(1.0),
                ),
        );
    }

    container = container.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                Button::new(s.t("onboarding.btn_start"))
                    .variant(ButtonVariant::Submit)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::OnboardingComplete);
                    })
                    .build(&k),
            )
            .child(
                Button::new(s.t("onboarding.btn_skip"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut AppState| {
                        s.dispatch(HostCommand::OnboardingSkip);
                    })
                    .build(&k),
            ),
    );

    container
}
