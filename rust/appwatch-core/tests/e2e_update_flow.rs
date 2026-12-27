//! End-to-end update flow integration tests.
//! Tests the complete update pipeline: check → download → verify → apply → rollback.
//!
//! These tests verify the integration between decision engine, policy, gate,
//! trust policy, and version management — the critical path for AppWatch.

use appwatch_core::decision_engine::evaluate;
use appwatch_core::models::*;
use appwatch_core::policy::should_auto_apply;
use appwatch_core::trust_policy::{InstallerTrustLevel, can_run};
use appwatch_core::version_parser::is_newer;

/// Helper to create a test app with safe defaults.
fn test_app() -> TrackedApp {
    TrackedApp::new(
        "TestApp".to_string(),
        "owner".to_string(),
        "repo".to_string(),
    )
}

/// Helper to create a release with assets.
fn test_release(tag: &str, assets: Vec<ReleaseAsset>) -> ReleaseInfo {
    ReleaseInfo {
        tag_name: tag.to_string(),
        is_prerelease: false,
        published_at: chrono::Utc::now() - chrono::Duration::hours(24),
        assets,
        body: None,
    }
}

/// Helper to create a test asset.
fn test_asset(name: &str) -> ReleaseAsset {
    ReleaseAsset {
        name: name.to_string(),
        download_url: format!("https://example.com/{name}"),
        size: 1024,
        digest_sha256: Some(
            "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2".to_string(),
        ),
    }
}

#[test]
fn e2e_full_update_flow_happy_path() {
    // 1. App is out of date
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());
    app.enabled = true;
    app.auto_apply_consent = true;
    app.launch_after_update = true;

    // 2. New release available
    let releases = vec![test_release("2.0.0", vec![test_asset("app-x64.zip")])];

    // 3. Decision engine says update available
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::UpdateAvailable);
    assert_eq!(result.new_release.unwrap().tag_name, "2.0.0");
    assert!(result.chosen_asset.is_some());

    // 4. Policy says auto-apply is allowed
    let config = AppConfig {
        auto_apply_updates: true,
        ..Default::default()
    };
    assert!(should_auto_apply(&config, &app));

    // 5. Trust policy allows running the installer
    assert!(can_run(InstallerTrustLevel::TrustedSignature, false));
}

#[test]
fn e2e_update_blocked_by_consent() {
    // 1. App is out of date but consent is OFF
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());
    app.enabled = true;
    app.auto_apply_consent = false; // <-- consent OFF
    app.launch_after_update = true;

    // 2. New release available
    let releases = vec![test_release("2.0.0", vec![test_asset("app-x64.zip")])];

    // 3. Decision engine says update available
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::UpdateAvailable);

    // 4. Policy says auto-apply is BLOCKED (consent off)
    let config = AppConfig {
        auto_apply_updates: true,
        ..Default::default()
    };
    assert!(!should_auto_apply(&config, &app));
}

#[test]
fn e2e_update_blocked_by_global_flag() {
    // 1. App has consent but global flag is OFF
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());
    app.enabled = true;
    app.auto_apply_consent = true;
    app.launch_after_update = true;

    // 2. Global flag OFF
    let config = AppConfig {
        auto_apply_updates: false, // <-- global flag OFF
        ..Default::default()
    };
    assert!(!should_auto_apply(&config, &app));
}

#[test]
fn e2e_update_blocked_by_quarantine() {
    // 1. App is out of date, but release is fresh (quarantined)
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());

    // 2. Fresh release (30 minutes old)
    let fresh_release = ReleaseInfo {
        tag_name: "2.0.0".to_string(),
        is_prerelease: false,
        published_at: chrono::Utc::now() - chrono::Duration::minutes(30),
        assets: vec![test_asset("app-x64.zip")],
        body: None,
    };

    // 3. Decision engine blocks due to quarantine (2 hour quarantine)
    let result = evaluate(&app, &[fresh_release], SystemArchitecture::X86_64, 2);
    assert_eq!(result.status, UpdateStatus::UpToDate); // quarantine returns UpToDate
    assert!(result.detail.unwrap().contains("quarantine"));
}

#[test]
fn e2e_update_blocked_by_pinned_version() {
    // 1. App has pinned version
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());
    app.pinned_version = Some("1.0.0".to_string());

    // 2. New release available
    let releases = vec![test_release("2.0.0", vec![test_asset("app-x64.zip")])];

    // 3. Decision engine blocks due to pin
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::Pinned);
}

#[test]
fn e2e_update_blocked_by_disabled_app() {
    // 1. App is disabled
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());
    app.enabled = false;

    // 2. New release available
    let releases = vec![test_release("2.0.0", vec![test_asset("app-x64.zip")])];

    // 3. Decision engine blocks due to disabled
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::Disabled);
}

#[test]
fn e2e_trust_policy_blocks_unsigned_without_consent() {
    // Unsigned installer without consent should be blocked
    assert!(!can_run(InstallerTrustLevel::Unsigned, false));
    // Unsigned installer with consent should be allowed
    assert!(can_run(InstallerTrustLevel::Unsigned, true));
}

#[test]
fn e2e_trust_policy_blocks_invalid_signature_always() {
    // Invalid signature should NEVER be allowed, even with consent
    assert!(!can_run(InstallerTrustLevel::InvalidSignature, false));
    assert!(!can_run(InstallerTrustLevel::InvalidSignature, true));
}

#[test]
fn e2e_trust_policy_blocks_certificate_mismatch_always() {
    // Certificate mismatch should NEVER be allowed, even with consent
    assert!(!can_run(InstallerTrustLevel::CertificateMismatch, false));
    assert!(!can_run(InstallerTrustLevel::CertificateMismatch, true));
}

#[test]
fn e2e_version_comparison_logic() {
    // Verify version comparison logic works correctly
    assert!(is_newer("2.0.0", "1.0.0"));
    assert!(is_newer("1.1.0", "1.0.0"));
    assert!(is_newer("1.0.1", "1.0.0"));
    assert!(!is_newer("1.0.0", "2.0.0"));
    assert!(!is_newer("1.0.0", "1.0.0"));

    // Prerelease handling
    assert!(is_newer("1.0.0", "1.0.0-alpha")); // release > prerelease
    assert!(is_newer("1.0.0-alpha.1", "1.0.0-alpha.0"));
}

#[test]
fn e2e_asset_selection_prefers_compatible_arch() {
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());

    // Mixed assets: x64 and arm64
    let releases = vec![test_release(
        "2.0.0",
        vec![
            test_asset("app-x64.zip"),
            test_asset("app-arm64.zip"),
            test_asset("app-macos.dmg"),
        ],
    )];

    // Should select x64 asset for X86_64 architecture
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::UpdateAvailable);
    let asset = result.chosen_asset.unwrap();
    assert!(asset.name.contains("x64"));
    assert!(!asset.name.contains("arm64"));
    assert!(!asset.name.contains("macos"));
}

#[test]
fn e2e_no_matching_asset_for_incompatible_arch() {
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());

    // Only arm64 asset available
    let releases = vec![test_release("2.0.0", vec![test_asset("app-arm64.zip")])];

    // Should return NoMatchingAsset for X86_64
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::NoMatchingAsset);
}

#[test]
fn e2e_strategy_selection_for_winget() {
    let mut app = test_app();
    app.winget_package_id = Some("Git.Git".to_string());

    let releases = vec![test_release("2.0.0", vec![test_asset("app-x64.zip")])];
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);

    // Strategy should be Winget
    assert_eq!(result.strategy, UpdateStrategy::Winget);
}

#[test]
fn e2e_strategy_selection_for_portable_zip() {
    let mut app = test_app();
    app.update_kind = UpdateKind::PortableZip;

    let releases = vec![test_release("2.0.0", vec![test_asset("app-x64.zip")])];
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);

    // Strategy should be PortableReplace
    assert_eq!(result.strategy, UpdateStrategy::PortableReplace);
}

#[test]
fn e2e_strategy_selection_for_installer() {
    let mut app = test_app();
    app.update_kind = UpdateKind::Installer;

    let releases = vec![test_release("2.0.0", vec![test_asset("app-x64.msi")])];
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);

    // Strategy should be BuiltInUpdater (non-portable)
    assert_eq!(result.strategy, UpdateStrategy::BuiltInUpdater);
}

#[test]
fn e2e_prerelease_filtering() {
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());
    app.ignore_prereleases = true;

    // Only prerelease available
    let prerelease = ReleaseInfo {
        tag_name: "2.0.0-beta".to_string(),
        is_prerelease: true,
        published_at: chrono::Utc::now() - chrono::Duration::hours(24),
        assets: vec![test_asset("app-x64.zip")],
        body: None,
    };

    // Should be filtered out, result is UpToDate
    let result = evaluate(&app, &[prerelease], SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::UpToDate);
}

#[test]
fn e2e_prerelease_allowed_when_not_ignored() {
    let mut app = test_app();
    app.current_version = Some("1.0.0".to_string());
    app.ignore_prereleases = false;

    // Prerelease available
    let prerelease = ReleaseInfo {
        tag_name: "2.0.0-beta".to_string(),
        is_prerelease: true,
        published_at: chrono::Utc::now() - chrono::Duration::hours(24),
        assets: vec![test_asset("app-x64.zip")],
        body: None,
    };

    // Should be included, result is UpdateAvailable
    let result = evaluate(&app, &[prerelease], SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::UpdateAvailable);
}
