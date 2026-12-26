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

#[test]
fn set_language_changes_language() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::SetLanguage {
        lang: appwatch_ui::Language::Russian,
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert_eq!(s.language, appwatch_ui::Language::Russian);
}

#[test]
fn set_theme_changes_theme() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::SetTheme {
        theme: appwatch_core::models::AppTheme::Dark,
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert_eq!(s.theme, appwatch_core::models::AppTheme::Dark);
}

#[test]
fn toggle_pin_version_sets_and_clears() {
    let mut s = AppState::new();
    let mut app = tracked_app("TestApp");
    app.current_version = Some("1.0.0".to_string());
    s.tracked_apps.push(app);

    // Pin current version.
    let result = s.dispatch(HostCommand::PinCurrent {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    let app = s.tracked_apps.iter().find(|a| a.name == "TestApp").unwrap();
    assert_eq!(app.pinned_version, Some("1.0.0".to_string()));

    // Toggle pin again — should clear.
    let result = s.dispatch(HostCommand::TogglePinVersion {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    let app = s.tracked_apps.iter().find(|a| a.name == "TestApp").unwrap();
    assert_eq!(app.pinned_version, None);
}

#[test]
fn skip_version_sets_and_clears() {
    let mut s = AppState::new();
    let mut app = tracked_app("TestApp");
    app.current_version = Some("1.0.0".to_string());
    s.tracked_apps.push(app);

    // Skip current version.
    let result = s.dispatch(HostCommand::SkipVersion {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    let app = s.tracked_apps.iter().find(|a| a.name == "TestApp").unwrap();
    assert_eq!(app.skipped_version, Some("1.0.0".to_string()));

    // Toggle skip again — should clear.
    let result = s.dispatch(HostCommand::ToggleSkipVersion {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    let app = s.tracked_apps.iter().find(|a| a.name == "TestApp").unwrap();
    assert_eq!(app.skipped_version, None);
}

#[test]
fn reset_rules_clears_pin_and_skip() {
    let mut s = AppState::new();
    let mut app = tracked_app("TestApp");
    app.current_version = Some("1.0.0".to_string());
    app.pinned_version = Some("1.0.0".to_string());
    app.skipped_version = Some("1.0.0".to_string());
    s.tracked_apps.push(app);

    let result = s.dispatch(HostCommand::ResetRules {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    let app = s.tracked_apps.iter().find(|a| a.name == "TestApp").unwrap();
    assert_eq!(app.pinned_version, None);
    assert_eq!(app.skipped_version, None);
}

#[test]
fn add_and_remove_tracked_app() {
    let mut s = AppState::new();

    let app = tracked_app("NewApp");
    let result = s.dispatch(HostCommand::AddTrackedApp { app: app.clone() });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert_eq!(s.tracked_apps.len(), 1);

    let result = s.dispatch(HostCommand::RemoveTrackedApp {
        key: "NewApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert_eq!(s.tracked_apps.len(), 0);
}

#[test]
fn remove_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::RemoveTrackedApp {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn add_duplicate_app_tracks_once() {
    let mut s = AppState::new();
    let app = tracked_app("DupApp");
    s.dispatch(HostCommand::AddTrackedApp { app: app.clone() });
    s.dispatch(HostCommand::AddTrackedApp { app });
    assert_eq!(s.tracked_apps.len(), 1);
}

#[test]
fn edit_tracked_app_changes_fields() {
    let mut s = AppState::new();
    let app = tracked_app("EditApp");
    s.dispatch(HostCommand::AddTrackedApp { app });

    let mut updated = tracked_app("EditApp");
    updated.description = Some("New description".to_string());
    s.dispatch(HostCommand::EditTrackedApp {
        key: "EditApp".to_string(),
        app: updated.clone(),
    });

    let stored = s.tracked_apps.iter().find(|a| a.name == "EditApp").unwrap();
    assert_eq!(stored.description, Some("New description".to_string()));
}

#[test]
fn check_app_updates_sets_busy_and_status() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app("TestApp"));

    let result = s.dispatch(HostCommand::CheckAppUpdates {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.is_busy);
    assert!(s.status_message.is_some());
}

#[test]
fn update_app_sets_busy() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app("TestApp"));

    let result = s.dispatch(HostCommand::UpdateApp {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.is_busy);
}

#[test]
fn install_app_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::InstallApp {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn uninstall_app_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::UninstallApp {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn launch_app_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::LaunchApp {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn cancel_check_stops_busy() {
    let mut s = AppState::new();
    s.is_busy = true;
    let result = s.dispatch(HostCommand::CancelCheck);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(!s.is_busy);
    assert!(s.status_message.is_none());
}

#[test]
fn set_winget_package_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::SetWingetPackage {
        key: "UnknownApp".to_string(),
        package_id: "Test.Test".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn refresh_icon_unknown_app_returns_error() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::RefreshIcon {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}
