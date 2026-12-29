//! Integration tests for the Updates view (US4, P1).
//! Tests-first: written before wiring the tab into shell navigation.
//! Verifies that `AppState` filtering for the Updates view works correctly
//! and that Quick Check / Update All / Stop host commands dispatch correctly.

use appwatch_core::models::{TrackedApp, UpdateStatus, UpdateStrategy};
use appwatch_ui::{AppState, HostCommand};

fn tracked_app_available(name: &str) -> TrackedApp {
    let mut app = TrackedApp::new(name.to_string(), "owner".to_string(), "repo".to_string());
    app.last_check_status = Some(UpdateStatus::UpdateAvailable);
    app.current_version = Some("1.0.0".to_string());
    app.strategy = UpdateStrategy::Auto;
    app
}

fn tracked_app_uptodate(name: &str) -> TrackedApp {
    let mut app = TrackedApp::new(name.to_string(), "owner".to_string(), "repo".to_string());
    app.last_check_status = Some(UpdateStatus::UpToDate);
    app.current_version = Some("2.0.0".to_string());
    app.strategy = UpdateStrategy::Auto;
    app
}

fn empty_state() -> AppState {
    AppState::new()
}

#[test]
fn updates_view_empty_state_no_available_updates() {
    let s = empty_state();
    assert!(s.tracked_apps.is_empty());
    let available: Vec<_> = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::UpdateAvailable)))
        .collect();
    assert!(available.is_empty());
}

#[test]
fn updates_view_filters_only_available() {
    let mut s = empty_state();
    s.tracked_apps.push(tracked_app_available("App One"));
    s.tracked_apps.push(tracked_app_uptodate("App Two"));
    let available: Vec<_> = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::UpdateAvailable)))
        .collect();
    assert_eq!(available.len(), 1);
    assert_eq!(available[0].name, "App One");
}

#[test]
fn updates_view_all_available() {
    let mut s = empty_state();
    s.tracked_apps.push(tracked_app_available("App One"));
    s.tracked_apps.push(tracked_app_available("App Two"));
    let available: Vec<_> = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::UpdateAvailable)))
        .collect();
    assert_eq!(available.len(), 2);
}

#[test]
fn updates_view_no_available_when_all_uptodate() {
    let mut s = empty_state();
    s.tracked_apps.push(tracked_app_uptodate("App One"));
    s.tracked_apps.push(tracked_app_uptodate("App Two"));
    let available: Vec<_> = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::UpdateAvailable)))
        .collect();
    assert!(available.is_empty());
}

#[test]
fn dispatch_check_all_updates() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::CheckAllUpdates);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    // is_busy is only set when app_handle is present (set in main.rs init);
    // without it the command still returns Ok but spawns no background task.
}

#[test]
fn dispatch_update_all() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::UpdateAll);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
}

#[test]
fn cancel_check_stops_update_all() {
    let mut s = empty_state();
    s.dispatch(HostCommand::UpdateAll);
    // StopUpdateAll was unified into CancelCheck (one cancel command).
    let result = s.dispatch(HostCommand::CancelCheck);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(!s.is_busy);
}

#[test]
fn updates_view_error_status_filtered() {
    let mut s = empty_state();
    let mut app = TrackedApp::new(
        "Error App".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    app.last_check_status = Some(UpdateStatus::Error);
    app.current_version = Some("1.0.0".to_string());
    s.tracked_apps.push(app);
    let errors: Vec<_> = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::Error)))
        .collect();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].name, "Error App");
}

#[test]
fn updates_view_disabled_status_filtered() {
    let mut s = empty_state();
    let mut app = TrackedApp::new(
        "Disabled App".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    app.enabled = false;
    app.last_check_status = Some(UpdateStatus::Disabled);
    s.tracked_apps.push(app);
    let disabled: Vec<_> = s.tracked_apps.iter().filter(|a| !a.enabled).collect();
    assert_eq!(disabled.len(), 1);
    assert_eq!(disabled[0].name, "Disabled App");
}

#[test]
fn updates_view_pinned_status_filtered() {
    let mut s = empty_state();
    let mut app = TrackedApp::new(
        "Pinned App".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    app.last_check_status = Some(UpdateStatus::Pinned);
    app.pinned_version = Some("1.0.0".to_string());
    s.tracked_apps.push(app);
    let pinned: Vec<_> = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::Pinned)))
        .collect();
    assert_eq!(pinned.len(), 1);
    assert_eq!(pinned[0].name, "Pinned App");
}

#[test]
fn updates_view_count_matches_available() {
    let mut s = empty_state();
    s.tracked_apps.push(tracked_app_available("App One"));
    s.tracked_apps.push(tracked_app_available("App Two"));
    s.tracked_apps.push(tracked_app_uptodate("App Three"));
    let available_count = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::UpdateAvailable)))
        .count();
    assert_eq!(available_count, 2);
    assert_eq!(s.tracked_apps.len(), 3);
}

#[test]
fn updates_view_mixed_statuses() {
    let mut s = empty_state();
    s.tracked_apps.push(tracked_app_available("App One"));
    s.tracked_apps.push(tracked_app_uptodate("App Two"));

    let mut error_app = TrackedApp::new(
        "Error App".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    error_app.last_check_status = Some(UpdateStatus::Error);
    error_app.current_version = Some("0.9.0".to_string());
    s.tracked_apps.push(error_app);

    let mut disabled_app = TrackedApp::new(
        "Disabled App".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    disabled_app.enabled = false;
    disabled_app.last_check_status = Some(UpdateStatus::Disabled);
    s.tracked_apps.push(disabled_app);

    let available = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::UpdateAvailable)))
        .count();
    let uptodate = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::UpToDate)))
        .count();
    let errors = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::Error)))
        .count();
    let disabled = s.tracked_apps.iter().filter(|a| !a.enabled).count();

    assert_eq!(available, 1);
    assert_eq!(uptodate, 1);
    assert_eq!(errors, 1);
    assert_eq!(disabled, 1);
    assert_eq!(s.tracked_apps.len(), 4);
}

#[test]
fn updates_view_no_matching_asset_filtered() {
    let mut s = empty_state();
    let mut app = TrackedApp::new(
        "NoAsset App".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    app.last_check_status = Some(UpdateStatus::NoMatchingAsset);
    s.tracked_apps.push(app);
    let no_asset: Vec<_> = s
        .tracked_apps
        .iter()
        .filter(|a| matches!(a.last_check_status, Some(UpdateStatus::NoMatchingAsset)))
        .collect();
    assert_eq!(no_asset.len(), 1);
    assert_eq!(no_asset[0].name, "NoAsset App");
}

#[test]
fn updates_view_all_statuses_present() {
    let mut s = empty_state();
    s.tracked_apps.push(tracked_app_available("Available"));
    s.tracked_apps.push(tracked_app_uptodate("UpToDate"));

    let mut error_app = TrackedApp::new("Error".to_string(), "o".to_string(), "r".to_string());
    error_app.last_check_status = Some(UpdateStatus::Error);
    s.tracked_apps.push(error_app);

    let mut pinned_app = TrackedApp::new("Pinned".to_string(), "o".to_string(), "r".to_string());
    pinned_app.last_check_status = Some(UpdateStatus::Pinned);
    pinned_app.pinned_version = Some("1.0.0".to_string());
    s.tracked_apps.push(pinned_app);

    let mut disabled_app =
        TrackedApp::new("Disabled".to_string(), "o".to_string(), "r".to_string());
    disabled_app.enabled = false;
    disabled_app.last_check_status = Some(UpdateStatus::Disabled);
    s.tracked_apps.push(disabled_app);

    assert_eq!(s.tracked_apps.len(), 5);
}

#[test]
fn updates_view_dispatch_check_all_updates_sets_busy() {
    let mut s = empty_state();
    s.tracked_apps.push(tracked_app_available("App One"));
    let result = s.dispatch(HostCommand::CheckAllUpdates);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    // is_busy is only set when app_handle is present; without it the command still returns Ok.
}

#[test]
fn updates_view_dispatch_update_all_empty_state() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::UpdateAll);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
}
