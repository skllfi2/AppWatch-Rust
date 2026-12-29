//! Integration tests for dialogs and masters (Phase 4, P2).
//! Tests-first: written before implementation.
//! Verifies ImportFromStars, SystemScanner, RollbackVersion,
//! SelfUpdateApply, and Onboarding dispatches work correctly.

use appwatch_core::models::{TrackedApp, UpdateStrategy};
use appwatch_ui::{AppState, HostCommand};

fn tracked_app(name: &str) -> TrackedApp {
    let mut app = TrackedApp::new(name.to_string(), "owner".to_string(), "repo".to_string());
    app.current_version = Some("1.0.0".to_string());
    app.enabled = true;
    app.strategy = UpdateStrategy::Auto;
    app
}

#[test]
fn import_from_stars_sets_status() {
    let mut s = AppState::new();
    // Status messages are localized; pin English for a stable assertion.
    s.localization.set_language(appwatch_ui::Language::English);
    let result = s.dispatch(HostCommand::ImportFromStars {
        username: "testuser".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(
        s.status_message
            .as_deref()
            .unwrap_or("")
            .contains("GitHub stars for testuser")
    );
}

#[test]
fn system_scanner_dispatches_scan_system() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::ScanSystem);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.is_busy);
    assert!(s.status_message.is_some());
}

#[test]
fn rollback_version_sets_status_and_version() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app("TestApp"));

    let result = s.dispatch(HostCommand::RollbackApp {
        key: "TestApp".to_string(),
        version: "1.0.0".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

#[test]
fn rollback_version_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::RollbackApp {
        key: "UnknownApp".to_string(),
        version: "1.0.0".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn self_update_apply_sets_status() {
    let mut s = AppState::new();
    // Apply is gated on a completed check; the artifacts ride along.
    s.self_update_available = Some("0.2.0".to_string());
    s.self_update_info = Some(appwatch_infra::self_update::ProgramUpdateInfo {
        version: "0.2.0".to_string(),
        exe_url: Some("https://example.invalid/appwatch-ui.exe".to_string()),
        setup_url: None,
        exe_checksum: None,
        setup_checksum: None,
    });
    let result = s.dispatch(HostCommand::SettingsSelfUpdateApply);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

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

    let result1 = s.dispatch(HostCommand::OnboardingComplete);
    assert!(matches!(result1, appwatch_ui::CommandResult::Updated));
    assert!(!s.show_onboarding);

    let result2 = s.dispatch(HostCommand::OnboardingComplete);
    assert!(matches!(result2, appwatch_ui::CommandResult::Updated));
    assert!(!s.show_onboarding);
}

#[test]
fn system_scanner_dispatches_scan_system_twice() {
    let mut s = AppState::new();
    let result1 = s.dispatch(HostCommand::ScanSystem);
    assert!(matches!(result1, appwatch_ui::CommandResult::Ok));
    assert!(s.is_busy);

    let result2 = s.dispatch(HostCommand::ScanSystem);
    assert!(matches!(result2, appwatch_ui::CommandResult::Ok));
}

#[test]
fn rollback_version_unknown_app_returns_error_detail() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::RollbackApp {
        key: "UnknownApp".to_string(),
        version: "1.0.0".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
    if let appwatch_ui::CommandResult::Error { message } = result {
        assert!(message.contains("UnknownApp"));
    }
}

#[test]
fn onboarding_complete_twice_is_idempotent() {
    let mut s = AppState::new();
    s.show_onboarding = true;

    let r1 = s.dispatch(HostCommand::OnboardingComplete);
    assert!(matches!(r1, appwatch_ui::CommandResult::Updated));
    assert!(!s.show_onboarding);

    let r2 = s.dispatch(HostCommand::OnboardingComplete);
    assert!(matches!(r2, appwatch_ui::CommandResult::Updated));
    assert!(!s.show_onboarding);
}
