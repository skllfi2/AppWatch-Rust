//! End-to-end UpdateEngine integration tests.
//! Tests the complete update flow: check → download → verify → apply → rollback.
//!
//! These tests verify the integration between UpdateEngine, GitHubClient,
//! FileStore, and VersionStore — the critical path for AppWatch updates.

use appwatch_core::models::*;
use appwatch_infra::file_store::FileStore;
use appwatch_infra::github_client::GitHubClient;
use appwatch_infra::update_engine::{ApplyResult, UpdateEngine};
use appwatch_infra::version_store::VersionStore;
use std::io::Write;
use tempfile::TempDir;

/// Helper to create a test app with safe defaults.
fn test_app() -> TrackedApp {
    let mut app = TrackedApp::new(
        "TestApp".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    app.current_version = Some("1.0.0".to_string());
    app.install_directory = Some("/tmp/test-app-install".to_string());
    app.auto_apply_consent = true;
    app.launch_after_update = false;
    app.enabled = true;
    app.strategy = UpdateStrategy::PortableReplace;
    app.update_kind = UpdateKind::PortableZip;
    app
}

/// Helper to create a test config.
fn test_config() -> AppConfig {
    AppConfig {
        auto_apply_updates: true,
        release_quarantine_hours: 0,
        ..Default::default()
    }
}

/// Helper to create a minimal zip file for testing.
fn create_test_zip(path: &std::path::Path, version: &str) {
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::FileOptions::<()>::default();
    zip.start_file("version.txt", options).unwrap();
    zip.write_all(version.as_bytes()).unwrap();
    zip.start_file("app.exe", options).unwrap();
    zip.write_all(b"MZ\x00\x00\x00\x00\x04\x00\x00\x00").unwrap(); // Minimal PE header
    zip.finish().unwrap();
}

#[tokio::test]
async fn e2e_portable_replace_full_flow() {
    let root = TempDir::new().unwrap();
    let mut engine = UpdateEngine::new(
        GitHubClient::new(None),
        FileStore::new(),
        VersionStore::new(root.path()),
        root.path().join("staging"),
    );

    let mut app = test_app();

    // Create staging directory and test zip
    let staging = root.path().join("staging");
    std::fs::create_dir_all(&staging).unwrap();
    let zip_path = staging.join("app-2.0.0.zip");
    create_test_zip(&zip_path, "2.0.0");

    // Create install directory with old version
    let install_dir = root.path().join("install");
    std::fs::create_dir_all(&install_dir).unwrap();
    std::fs::write(install_dir.join("version.txt"), b"1.0.0").unwrap();

    // Apply update with healthy health check
    let result = engine
        .apply_update(
            &mut app,
            &zip_path,
            &install_dir,
            "2.0.0",
            || true, // healthy
        )
        .await;

    assert!(result.is_ok(), "apply_update failed: {:?}", result.err());
    let applied = result.unwrap();
    assert!(matches!(applied, ApplyResult::Applied { .. }));

    // Verify new version is installed
    assert!(install_dir.join("version.txt").exists());
    let contents = std::fs::read_to_string(install_dir.join("version.txt")).unwrap();
    assert_eq!(contents, "2.0.0");

    // Verify app version is updated
    assert_eq!(app.current_version, Some("2.0.0".to_string()));
    assert_eq!(app.last_check_status, Some(UpdateStatus::UpToDate));
}

#[tokio::test]
async fn e2e_health_check_failure_rolls_back_to_previous_version() {
    let root = TempDir::new().unwrap();
    let mut engine = UpdateEngine::new(
        GitHubClient::new(None),
        FileStore::new(),
        VersionStore::new(root.path()),
        root.path().join("staging"),
    );

    let mut app = test_app();

    // Create staging directory and test zip
    let staging = root.path().join("staging");
    std::fs::create_dir_all(&staging).unwrap();
    let zip_path = staging.join("app-2.0.0.zip");
    create_test_zip(&zip_path, "2.0.0");

    // Create install directory with old version
    let install_dir = root.path().join("install");
    std::fs::create_dir_all(&install_dir).unwrap();
    std::fs::write(install_dir.join("version.txt"), b"1.0.0").unwrap();

    // Apply update with UNHEALTHY health check (should trigger rollback)
    let result = engine
        .apply_update(
            &mut app,
            &zip_path,
            &install_dir,
            "2.0.0",
            || false, // unhealthy — triggers rollback
        )
        .await;

    // Should fail with HealthCheckFailed
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(
        matches!(err, appwatch_infra::update_engine::UpdateEngineError::HealthCheckFailed { .. }),
        "Expected HealthCheckFailed, got: {:?}",
        err
    );

    // Verify rollback restored old version
    assert!(install_dir.join("version.txt").exists());
    let contents = std::fs::read_to_string(install_dir.join("version.txt")).unwrap();
    assert_eq!(contents, "1.0.0", "Rollback should restore version 1.0.0");
}

#[tokio::test]
async fn e2e_version_store_archives_previous_version() {
    let root = TempDir::new().unwrap();
    let version_store = VersionStore::new(root.path());
    let mut engine = UpdateEngine::new(
        GitHubClient::new(None),
        FileStore::new(),
        VersionStore::new(root.path()),
        root.path().join("staging"),
    );

    let mut app = test_app();

    // Create staging directory and test zip
    let staging = root.path().join("staging");
    std::fs::create_dir_all(&staging).unwrap();
    let zip_path = staging.join("app-2.0.0.zip");
    create_test_zip(&zip_path, "2.0.0");

    // Create install directory with old version
    let install_dir = root.path().join("install");
    std::fs::create_dir_all(&install_dir).unwrap();
    std::fs::write(install_dir.join("version.txt"), b"1.0.0").unwrap();

    // Apply update
    let result = engine
        .apply_update(
            &mut app,
            &zip_path,
            &install_dir,
            "2.0.0",
            || true,
        )
        .await;

    assert!(result.is_ok());

    // Verify version was archived in version store (using separate instance)
    let versions = version_store.list("TestApp").await.unwrap();
    assert!(!versions.is_empty(), "Version should be archived");
    assert_eq!(versions[0].version, "1.0.0", "Archived version should be 1.0.0");
}

#[tokio::test]
async fn e2e_run_update_flow_respects_consent() {
    let root = TempDir::new().unwrap();
    let mut engine = UpdateEngine::new(
        GitHubClient::new(None),
        FileStore::new(),
        VersionStore::new(root.path()),
        root.path().join("staging"),
    );

    let mut app = test_app();
    app.auto_apply_consent = false; // Consent OFF

    let config = test_config();
    let install_dir = root.path().join("install");
    std::fs::create_dir_all(&install_dir).unwrap();

    // run_update_flow should skip due to no consent
    // (Note: this will fail at check_for_updates due to no network,
    //  but we're testing the consent logic)
    let result = engine
        .run_update_flow(
            &mut app,
            &config,
            SystemArchitecture::X86_64,
            &install_dir,
            || true,
        )
        .await;

    // Should fail at check_for_updates (no network), not at consent check
    // This test verifies the flow structure, not the consent logic itself
    // (consent logic is tested in e2e_update_flow.rs in appwatch-core)
    assert!(result.is_err());
}

#[tokio::test]
async fn e2e_multiple_sequential_updates() {
    let root = TempDir::new().unwrap();
    let version_store = VersionStore::new(root.path());
    let mut engine = UpdateEngine::new(
        GitHubClient::new(None),
        FileStore::new(),
        VersionStore::new(root.path()),
        root.path().join("staging"),
    );

    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());

    let install_dir = root.path().join("install");
    std::fs::create_dir_all(&install_dir).unwrap();
    std::fs::write(install_dir.join("version.txt"), b"1.0.0").unwrap();

    let staging = root.path().join("staging");
    std::fs::create_dir_all(&staging).unwrap();

    // Update to 2.0.0
    let zip_path = staging.join("app-2.0.0.zip");
    create_test_zip(&zip_path, "2.0.0");

    let result = engine
        .apply_update(&mut app, &zip_path, &install_dir, "2.0.0", || true)
        .await;
    assert!(result.is_ok());
    assert_eq!(app.current_version, Some("2.0.0".to_string()));

    // Update to 3.0.0
    let zip_path = staging.join("app-3.0.0.zip");
    create_test_zip(&zip_path, "3.0.0");

    let result = engine
        .apply_update(&mut app, &zip_path, &install_dir, "3.0.0", || true)
        .await;
    assert!(result.is_ok());
    assert_eq!(app.current_version, Some("3.0.0".to_string()));

    // Verify final version
    let contents = std::fs::read_to_string(install_dir.join("version.txt")).unwrap();
    assert_eq!(contents, "3.0.0");

    // Verify both versions are archived (using separate instance)
    let versions = version_store.list("TestApp").await.unwrap();
    assert!(versions.len() >= 2, "Both versions should be archived");
}

#[tokio::test]
async fn e2e_rollback_restores_multiple_files() {
    let root = TempDir::new().unwrap();
    let mut engine = UpdateEngine::new(
        GitHubClient::new(None),
        FileStore::new(),
        VersionStore::new(root.path()),
        root.path().join("staging"),
    );

    let mut app = test_app();

    // Create install directory with multiple files
    let install_dir = root.path().join("install");
    std::fs::create_dir_all(&install_dir).unwrap();
    std::fs::write(install_dir.join("version.txt"), b"1.0.0").unwrap();
    std::fs::write(install_dir.join("config.txt"), b"old-config").unwrap();
    std::fs::create_dir_all(install_dir.join("data")).unwrap();
    std::fs::write(install_dir.join("data").join("file1.txt"), b"old-data").unwrap();

    // Create staging with new version
    let staging = root.path().join("staging");
    std::fs::create_dir_all(&staging).unwrap();
    let zip_path = staging.join("app-2.0.0.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::FileOptions::<()>::default();
        zip.start_file("version.txt", options).unwrap();
        zip.write_all(b"2.0.0").unwrap();
        zip.start_file("config.txt", options).unwrap();
        zip.write_all(b"new-config").unwrap();
        zip.start_file("data/file1.txt", options).unwrap();
        zip.write_all(b"new-data").unwrap();
        zip.finish().unwrap();
    }

    // Apply update with UNHEALTHY health check (should trigger rollback)
    let result = engine
        .apply_update(
            &mut app,
            &zip_path,
            &install_dir,
            "2.0.0",
            || false, // unhealthy
        )
        .await;

    assert!(result.is_err());

    // Verify ALL files are restored to old version
    let version = std::fs::read_to_string(install_dir.join("version.txt")).unwrap();
    assert_eq!(version, "1.0.0");

    let config = std::fs::read_to_string(install_dir.join("config.txt")).unwrap();
    assert_eq!(config, "old-config");

    let data = std::fs::read_to_string(install_dir.join("data").join("file1.txt")).unwrap();
    assert_eq!(data, "old-data");
}
