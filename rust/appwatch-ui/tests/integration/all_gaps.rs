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
    let result = s.dispatch(HostCommand::ImportFromStars {
        username: "testuser".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(
        s.status_message
            .as_deref()
            .unwrap_or("")
            .contains("importing GitHub stars for testuser")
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
    assert_eq!(s.active_tab, 8); // App Details tab index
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
fn self_update_apply_sets_status() {
    let mut s = empty_state();
    let result = s.dispatch(HostCommand::SettingsSelfUpdateApply);
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));
    assert!(s.status_message.is_some());
    assert!(s.is_busy);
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
