//! Integration tests for remaining gaps (Phase 4 completion).
//! Tests-first: RollbackVersion, ImportFromStars, SystemScanner,
//! AppDetails dialog, SelfUpdate UI.
//! Compilation checked via `cargo check` (no execution due to Smart App Control).

use appwatch_core::models::{TrackedApp, UpdateStrategy};
use appwatch_infra::version_store::{VersionEntry, VersionStore};
use appwatch_ui::{AppState, HostCommand};
use tempfile::TempDir;

fn tracked_app(name: &str) -> TrackedApp {
    let mut app = TrackedApp::new(name.to_string(), "owner".to_string(), "repo".to_string());
    app.current_version = Some("1.0.0".to_string());
    app.enabled = true;
    app.strategy = UpdateStrategy::Auto;
    app
}

fn empty_state() -> AppState {
    AppState::new()
}

// ── RollbackVersion tests ──────────────────────────────────────────

#[test]
fn rollback_version_sets_status_and_version() {
    let mut s = empty_state();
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
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::RollbackApp {
        key: "UnknownApp".to_string(),
        version: "1.0.0".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

// ── ImportFromStars tests ──────────────────────────────────────────

#[test]
fn import_from_stars_sets_status() {
    let mut s = empty_state();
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

// ── SystemScanner tests ────────────────────────────────────────────

#[test]
fn system_scanner_dispatches_scan_system() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::ScanSystem);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.is_busy);
    assert!(s.status_message.is_some());
}

// ── AppDetails dialog tests ────────────────────────────────────────

#[test]
fn app_details_sets_selected_app_and_tab() {
    let mut s = empty_state();
    s.tracked_apps.push(tracked_app("TestApp"));

    let result = s.dispatch(HostCommand::AppDetails {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert_eq!(s.selected_app.as_deref(), Some("TestApp"));
    assert_eq!(s.active_tab, appwatch_ui::Tab::AppDetails);
}

// ── VersionStore tests (used by RollbackVersion dialog) ────────────

#[tokio::test]
async fn version_store_list_returns_versions_for_app() {
    let root = TempDir::new().unwrap();
    let store = VersionStore::new(root.path());

    let app_name = "TestApp";
    // Archive a couple of versions.
    let src_v1 = root.path().join("src_v1");
    std::fs::create_dir_all(&src_v1).unwrap();
    std::fs::write(src_v1.join("version.txt"), "1.0.0").unwrap();
    store.archive(app_name, "1.0.0", &src_v1).await.unwrap();

    let src_v2 = root.path().join("src_v2");
    std::fs::create_dir_all(&src_v2).unwrap();
    std::fs::write(src_v2.join("version.txt"), "2.0.0").unwrap();
    // Stagger so ordering is deterministic.
    std::thread::sleep(std::time::Duration::from_millis(10));
    store.archive(app_name, "2.0.0", &src_v2).await.unwrap();

    let versions = store.list(app_name).await.unwrap();
    assert_eq!(versions.len(), 2);
    // Newest first.
    assert_eq!(versions[0].version, "2.0.0");
    assert_eq!(versions[1].version, "1.0.0");
}

#[tokio::test]
async fn version_store_list_empty_for_unknown_app() {
    let root = TempDir::new().unwrap();
    let store = VersionStore::new(root.path());
    let versions = store.list("UnknownApp").await.unwrap();
    assert!(versions.is_empty());
}

// ── SelfUpdate UI tests ────────────────────────────────────────────

#[test]
fn self_update_apply_requires_a_completed_check() {
    let mut s = empty_state();
    // No check has run — apply refuses honestly instead of pretending.
    let result = s.dispatch(HostCommand::SettingsSelfUpdateApply);
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
    assert!(s.status_message.is_some());
}

#[test]
fn self_update_apply_sets_status() {
    let mut s = empty_state();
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
    // Headless (no UI handle): busy is cleared instead of sticking forever.
    assert!(!s.is_busy);
}

// ── VersionEntry struct test ───────────────────────────────────────

#[test]
fn version_entry_has_required_fields() {
    let entry = VersionEntry {
        version: "1.0.0".to_string(),
        path: std::path::PathBuf::from("/tmp/versions/TestApp/1.0.0"),
        created_at: std::time::SystemTime::now(),
    };
    assert_eq!(entry.version, "1.0.0");
    assert!(!entry.path.as_os_str().is_empty());
}

// ── Additional UI command tests ──────────────────────────────────────

#[test]
fn tray_show_sets_status() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::TrayShow);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

#[test]
fn tray_hide_sets_status() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::TrayHide);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

#[test]
fn notification_show_command() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::NotificationShow {
        title: "Test".to_string(),
        body: "Body".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
}

#[test]
fn set_view_mode_cards_and_compact() {
    let mut s = empty_state();
    assert!(s.view_mode_cards);

    let result = s.dispatch(HostCommand::SetViewModeCompact);
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert!(!s.view_mode_cards);

    let result = s.dispatch(HostCommand::SetViewModeCards);
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
    assert!(s.view_mode_cards);
}

#[test]
fn check_app_updates_unknown_app_returns_error() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::CheckAppUpdates {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn update_app_unknown_app_returns_error() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::UpdateApp {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn install_app_unknown_app_returns_error() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::InstallApp {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn uninstall_app_unknown_app_returns_error() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::UninstallApp {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn launch_app_unknown_app_returns_error() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::LaunchApp {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn cancel_check_stops_busy() {
    let mut s = empty_state();
    s.is_busy = true;
    let result = s.dispatch(HostCommand::CancelCheck);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(!s.is_busy);
    // Cancel now reports a localized "Cancelled" status instead of clearing it.
    assert!(s.status_message.is_some());
}

#[test]
fn catalog_add_to_catalog_with_empty_name_succeeds() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::CatalogAddToCatalog {
        name: "".to_string(),
        repo_owner: "".to_string(),
        repo_name: "".to_string(),
        description: None,
        category: appwatch_core::models::AppCategory::SystemUtilities,
        source: "user".to_string(),
        update_kind: appwatch_core::models::UpdateKind::PortableZip,
        strategy: appwatch_core::models::UpdateStrategy::Auto,
        winget_package_id: None,
    });
    // CatalogAddToCatalog doesn't validate empty name — it just adds the entry.
    assert!(matches!(result, appwatch_ui::CommandResult::Updated));
}

#[test]
fn catalog_remove_from_catalog_unknown_returns_error() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::CatalogRemoveFromCatalog {
        entry_id: "Nonexistent".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}
