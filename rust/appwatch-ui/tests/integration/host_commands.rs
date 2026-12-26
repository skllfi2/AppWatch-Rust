//! Integration tests for missing Host commands (Phase 3, P1).
//! Tests-first: written before implementation.
//! Verifies that each new HostCommand dispatches correctly and returns
//! expected CommandResult.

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
fn set_winget_package_binds_package_id() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app("TestApp"));

    let result = s.dispatch(HostCommand::SetWingetPackage {
        key: "TestApp".to_string(),
        package_id: "MyApp.TestApp".to_string(),
    });

    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    let app = s
        .tracked_apps
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("TestApp"))
        .unwrap();
    assert_eq!(app.winget_package_id.as_deref(), Some("MyApp.TestApp"));
}

#[test]
fn set_winget_package_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::SetWingetPackage {
        key: "UnknownApp".to_string(),
        package_id: "MyApp.TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn catalog_add_to_catalog_adds_entry() {
    let mut s = AppState::new();

    let result = s.dispatch(HostCommand::CatalogAddToCatalog {
        name: "Test Catalog App".to_string(),
        repo_owner: "owner".to_string(),
        repo_name: "repo".to_string(),
        description: Some("A test catalog app".to_string()),
        category: appwatch_core::models::AppCategory::SystemUtilities,
        source: "user".to_string(),
        update_kind: appwatch_core::models::UpdateKind::PortableZip,
        strategy: appwatch_core::models::UpdateStrategy::Auto,
        winget_package_id: None,
    });

    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
}

#[test]
fn catalog_remove_from_catalog_removes_entry() {
    let mut s = AppState::new();

    // First add an entry
    s.dispatch(HostCommand::CatalogAddToCatalog {
        name: "Test Catalog App".to_string(),
        repo_owner: "owner".to_string(),
        repo_name: "repo".to_string(),
        description: None,
        category: appwatch_core::models::AppCategory::SystemUtilities,
        source: "user".to_string(),
        update_kind: appwatch_core::models::UpdateKind::PortableZip,
        strategy: appwatch_core::models::UpdateStrategy::Auto,
        winget_package_id: None,
    });

    // Then remove it
    let result = s.dispatch(HostCommand::CatalogRemoveFromCatalog {
        entry_id: "Test Catalog App".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
}

#[test]
fn catalog_remove_from_catalog_unknown_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::CatalogRemoveFromCatalog {
        entry_id: "Nonexistent App".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn uninstall_external_sets_status() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::UninstallExternal {
        registry_key: "HKEY_LOCAL_MACHINE\\SOFTWARE\\TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

#[test]
fn refresh_icon_sets_status() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app("TestApp"));

    let result = s.dispatch(HostCommand::RefreshIcon {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

#[test]
fn refresh_icon_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::RefreshIcon {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}
