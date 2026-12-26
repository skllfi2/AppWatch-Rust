//! Onboarding wizard tests (Phase: full feature parity).
//! Tests-first: written before implementation.
//! Compilation checked via `cargo check` (no execution due to Smart App Control).

use appwatch_ui::{AppState, HostCommand};

#[test]
fn onboarding_complete_hides_onboarding() {
    let mut s = AppState::new();
    s.show_onboarding = true;

    let result = s.dispatch(HostCommand::OnboardingComplete);
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert!(!s.show_onboarding);
}

#[test]
fn onboarding_skip_hides_onboarding() {
    let mut s = AppState::new();
    s.show_onboarding = true;

    let result = s.dispatch(HostCommand::OnboardingSkip);
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert!(!s.show_onboarding);
}

#[test]
fn onboarding_complete_is_idempotent() {
    let mut s = AppState::new();
    s.show_onboarding = true;

    let r1 = s.dispatch(HostCommand::OnboardingComplete);
    assert!(matches!(r1, appwatch_ui::CommandResult::Updated));
    assert!(!s.show_onboarding);

    let r2 = s.dispatch(HostCommand::OnboardingComplete);
    assert!(matches!(r2, appwatch_ui::CommandResult::Updated));
    assert!(!s.show_onboarding);
}

#[test]
fn tray_show_hide_commands() {
    let mut s = AppState::new();

    let r1 = s.dispatch(HostCommand::TrayShow);
    assert!(matches!(r1, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());

    let r2 = s.dispatch(HostCommand::TrayHide);
    assert!(matches!(r2, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

#[test]
fn notification_show_command() {
    let mut s = AppState::new();

    let r = s.dispatch(HostCommand::NotificationShow {
        title: "Test".to_string(),
        body: "Hello".to_string(),
    });
    assert!(matches!(r, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

#[test]
fn notification_summary_command() {
    let mut s = AppState::new();

    let r = s.dispatch(HostCommand::NotificationSummary { count: 3 });
    assert!(matches!(r, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}
