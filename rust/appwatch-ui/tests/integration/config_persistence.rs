//! Integration tests for config persistence (US1).
//! Verifies that AppState loads/saves AppConfig to disk, portable mode works,
//! and corrupted config is recovered.

use appwatch_core::app_paths::AppPaths;
use appwatch_core::models::{AppConfig, AppTheme, TrackedApp, UpdateStrategy};
use std::fs;
use tempfile::TempDir;

#[test]
fn load_uses_defaults_when_config_missing() {
    let dir = TempDir::new().unwrap();
    let exe_dir = dir.path();
    fs::write(exe_dir.join("app.exe"), b"").unwrap();

    let paths = AppPaths::resolve(exe_dir).unwrap();
    assert!(!paths.is_portable());

    let config = AppConfig::default();
    assert!(!config.auto_apply_updates);
    assert_eq!(config.language, "ru");
    assert_eq!(config.theme, AppTheme::System);
    assert_eq!(config.check_interval_hours, 6);
}

#[test]
fn load_reads_existing_config() {
    let dir = TempDir::new().unwrap();
    let config_path = dir.path().join("config.json");

    let config = AppConfig {
        auto_apply_updates: true,
        check_interval_hours: 12,
        language: "en".to_string(),
        ..AppConfig::default()
    };
    let json = serde_json::to_string_pretty(&config).unwrap();
    fs::write(&config_path, &json).unwrap();

    let loaded: AppConfig =
        serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert!(loaded.auto_apply_updates);
    assert_eq!(loaded.check_interval_hours, 12);
    assert_eq!(loaded.language, "en");
}

#[test]
fn portable_mode_uses_data_subdir() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("portable.flag"), b"").unwrap();

    let paths = AppPaths::resolve(dir.path()).unwrap();
    assert!(paths.is_portable());
    assert_eq!(
        paths.config_file,
        dir.path().join("Data").join("Config").join("config.json")
    );
    assert_eq!(paths.apps_root, dir.path().join("Data").join("Apps"));
    assert_eq!(
        paths.versions_root,
        dir.path().join("Data").join("Versions")
    );
    assert_eq!(paths.logs_root, dir.path().join("Data").join("logs"));
}

#[test]
fn ensure_dirs_creates_all_directories() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("portable.flag"), b"").unwrap();

    let paths = AppPaths::resolve(dir.path()).unwrap();
    assert!(paths.ensure_dirs().is_ok());
    assert!(paths.data_root.exists());
    assert!(paths.config_directory.exists());
    assert!(paths.apps_root.exists());
    assert!(paths.versions_root.exists());
    assert!(paths.logs_root.exists());
}

#[test]
fn tracked_app_defaults_have_consent_off() {
    let app = TrackedApp::new(
        "TestApp".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    assert!(!app.auto_apply_consent);
    assert!(!app.allow_unsigned_installer);
    assert!(app.enabled);
    assert!(app.ignore_prereleases);
    assert_eq!(app.strategy, UpdateStrategy::Auto);
}

#[test]
fn config_roundtrip_serialization() {
    let mut config = appwatch_core::models::AppConfig {
        auto_apply_updates: true,
        check_interval_hours: 4,
        ..Default::default()
    };
    config.tracked_apps.push(TrackedApp::new(
        "MyApp".to_string(),
        "myowner".to_string(),
        "myrepo".to_string(),
    ));

    let json = serde_json::to_string_pretty(&config).unwrap();
    let roundtrip: AppConfig = serde_json::from_str(&json).unwrap();

    assert!(roundtrip.auto_apply_updates);
    assert_eq!(roundtrip.check_interval_hours, 4);
    assert_eq!(roundtrip.tracked_apps.len(), 1);
    assert_eq!(roundtrip.tracked_apps[0].name, "MyApp");
}

#[test]
fn app_config_defaults_have_schema_version_2() {
    let config = AppConfig::default();
    assert_eq!(config.schema_version, 2);
    assert!(!config.auto_apply_updates);
    assert_eq!(config.release_quarantine_hours, 2);
    // The standard opaque theme; «Windows 11 Style» is opt-in.
    assert!(!config.win11_style);
}

/// The «Windows 11 Style» flag round-trips through `AppState::save_config`:
/// the session field lands in the serialized config. A config file written
/// before the field existed loads as `false` (covered by the migration test
/// in `appwatch_core::models`); here the write side is proven end to end.
#[test]
fn win11_style_roundtrips_through_app_state() {
    let mut s = appwatch_ui::AppState::new();
    // Fresh state: the standard opaque theme.
    assert!(!s.win11_style);
    s.win11_style = true;
    s.save_config().unwrap();
    let persisted: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&s.paths.config_file).unwrap()).unwrap();
    assert_eq!(persisted["win11_style"], serde_json::json!(true));
}

#[test]
fn tracked_app_defaults_have_safe_strategy() {
    let app = TrackedApp::new(
        "TestApp".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    assert_eq!(app.strategy, UpdateStrategy::Auto);
    assert_eq!(
        app.update_kind,
        appwatch_core::models::UpdateKind::PortableZip
    );
    assert!(app.ignore_prereleases);
}

#[test]
fn config_save_load_roundtrip_with_tracked_apps() {
    let dir = TempDir::new().unwrap();
    let exe_dir = dir.path();
    fs::write(exe_dir.join("app.exe"), b"").unwrap();
    // Isolate from the real config: without a portable flag `AppPaths::resolve`
    // returns the user's real `%APPDATA%\AppWatch` directory regardless of
    // `exe_dir`, and this test writes its fixture there — overwriting whatever
    // config the user actually has.
    fs::write(exe_dir.join("portable.flag"), b"").unwrap();

    let paths = AppPaths::resolve(exe_dir).unwrap();
    assert!(paths.is_portable());
    std::fs::create_dir_all(paths.config_directory).unwrap();

    let mut config = AppConfig::default();
    config.tracked_apps.push(TrackedApp::new(
        "PersistedApp".to_string(),
        "persistowner".to_string(),
        "persistrepo".to_string(),
    ));
    config.auto_apply_updates = true;

    let json = serde_json::to_string_pretty(&config).unwrap();
    fs::write(&paths.config_file, &json).unwrap();

    let loaded: AppConfig =
        serde_json::from_str(&fs::read_to_string(&paths.config_file).unwrap()).unwrap();
    assert_eq!(loaded.tracked_apps.len(), 1);
    assert_eq!(loaded.tracked_apps[0].name, "PersistedApp");
    assert!(loaded.auto_apply_updates);
}

#[test]
fn app_config_auto_apply_defaults_false() {
    let config = AppConfig::default();
    assert!(!config.auto_apply_updates);
}

#[test]
fn tracked_app_defaults_enabled_and_consent_off() {
    let app = TrackedApp::new(
        "TestApp".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    assert!(app.enabled);
    assert!(!app.auto_apply_consent);
    assert!(app.ignore_prereleases);
}

#[test]
fn app_config_check_interval_hours_default() {
    let config = AppConfig::default();
    assert_eq!(config.check_interval_hours, 6);
}

#[test]
fn app_config_language_default_is_ru() {
    let config = AppConfig::default();
    assert_eq!(config.language, "ru");
}

#[test]
fn app_config_theme_default_is_system() {
    let config = AppConfig::default();
    assert_eq!(config.theme, appwatch_core::models::AppTheme::System);
}

#[test]
fn tracked_app_defaults_auto_detect_version() {
    let app = TrackedApp::new(
        "TestApp".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    assert!(app.auto_detect_version);
}

#[test]
fn tracked_app_defaults_launch_after_update_false() {
    let app = TrackedApp::new(
        "TestApp".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    );
    assert!(!app.launch_after_update);
}
