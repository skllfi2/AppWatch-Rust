use appwatch_core::decision_engine::evaluate;
use appwatch_core::models::*;
use appwatch_core::policy::should_auto_apply;
use appwatch_core::trust_policy::{InstallerTrustLevel, can_run};

#[test]
fn e2e_update_available_flow() {
    let mut app = TrackedApp::new(
        "ripgrep".to_string(),
        "BurntSushi".to_string(),
        "ripgrep".to_string(),
    );
    app.current_version = Some("13.0.0".to_string());
    app.install_directory = Some(r"C:\Apps\ripgrep".to_string());
    app.executable_name = Some("rg.exe".to_string());

    let releases = vec![ReleaseInfo {
        tag_name: "14.0.0".to_string(),
        is_prerelease: false,
        published_at: chrono::Utc::now() - chrono::Duration::hours(24),
        assets: vec![ReleaseAsset {
            name: "ripgrep-14.0.0-x86_64-pc-windows-msvc.zip".to_string(),
            download_url: "https://github.com/BurntSushi/ripgrep/releases/download/14.0.0/ripgrep-14.0.0-x86_64-pc-windows-msvc.zip".to_string(),
            size: 5_000_000,
            digest_sha256: Some("a1b2c3d4e5f6".repeat(11).to_string()),
        }],
        body: None,
    }];

    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::UpdateAvailable);
    assert_eq!(
        result.chosen_asset.unwrap().name,
        "ripgrep-14.0.0-x86_64-pc-windows-msvc.zip"
    );
}

#[test]
fn e2e_auto_apply_consent_required() {
    let config = AppConfig::default();
    assert!(!config.auto_apply_updates);

    let mut app = TrackedApp::new("test".to_string(), "o".to_string(), "r".to_string());
    app.auto_apply_consent = true;
    app.launch_after_update = true;
    app.enabled = true;

    assert!(!should_auto_apply(&config, &app)); // global flag is false
}

#[test]
fn e2e_trust_policy_blocks_broken_signature() {
    assert!(!can_run(InstallerTrustLevel::InvalidSignature, true));
    assert!(!can_run(InstallerTrustLevel::CertificateMismatch, true));
    assert!(can_run(InstallerTrustLevel::TrustedSignature, false));
    assert!(!can_run(InstallerTrustLevel::Unsigned, false));
    assert!(can_run(InstallerTrustLevel::Unsigned, true));
}

#[test]
fn e2e_quarantine_blocks_fresh_release() {
    let mut app = TrackedApp::new("test".to_string(), "o".to_string(), "r".to_string());
    app.current_version = Some("1.0.0".to_string());

    let releases = vec![ReleaseInfo {
        tag_name: "1.0.1".to_string(),
        is_prerelease: false,
        published_at: chrono::Utc::now() - chrono::Duration::minutes(30),
        assets: vec![ReleaseAsset {
            name: "test-1.0.1.zip".to_string(),
            download_url: "https://github.com/o/r/releases/download/1.0.1/test-1.0.1.zip"
                .to_string(),
            size: 1000,
            digest_sha256: None,
        }],
        body: None,
    }];

    // 2 hour quarantine — 30 min old release is quarantined (returns UpToDate with quarantine detail)
    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 2);
    assert_eq!(result.status, UpdateStatus::UpToDate);
    assert!(result.detail.unwrap().contains("quarantine"));
    assert!(result.chosen_asset.is_none());
}

#[test]
fn e2e_pinned_version_blocks_update() {
    let mut app = TrackedApp::new("test".to_string(), "o".to_string(), "r".to_string());
    app.current_version = Some("1.0.0".to_string());
    app.pinned_version = Some("1.0.0".to_string());

    let releases = vec![ReleaseInfo {
        tag_name: "2.0.0".to_string(),
        is_prerelease: false,
        published_at: chrono::Utc::now() - chrono::Duration::hours(24),
        assets: vec![ReleaseAsset {
            name: "test-2.0.0.zip".to_string(),
            download_url: "https://github.com/o/r/releases/download/2.0.0/test-2.0.0.zip"
                .to_string(),
            size: 1000,
            digest_sha256: None,
        }],
        body: None,
    }];

    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::Pinned);
}

#[test]
fn e2e_disabled_app_no_update() {
    let mut app = TrackedApp::new("test".to_string(), "o".to_string(), "r".to_string());
    app.current_version = Some("1.0.0".to_string());
    app.enabled = false;

    let releases = vec![ReleaseInfo {
        tag_name: "2.0.0".to_string(),
        is_prerelease: false,
        published_at: chrono::Utc::now() - chrono::Duration::hours(24),
        assets: vec![ReleaseAsset {
            name: "test-2.0.0.zip".to_string(),
            download_url: "https://github.com/o/r/releases/download/2.0.0/test-2.0.0.zip"
                .to_string(),
            size: 1000,
            digest_sha256: None,
        }],
        body: None,
    }];

    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::Disabled);
}

#[test]
fn e2e_no_matching_asset() {
    let mut app = TrackedApp::new("test".to_string(), "o".to_string(), "r".to_string());
    app.current_version = Some("1.0.0".to_string());

    let releases = vec![ReleaseInfo {
        tag_name: "2.0.0".to_string(),
        is_prerelease: false,
        published_at: chrono::Utc::now() - chrono::Duration::hours(24),
        assets: vec![ReleaseAsset {
            name: "test-2.0.0-macos.dmg".to_string(),
            download_url: "https://github.com/o/r/releases/download/2.0.0/test-2.0.0-macos.dmg"
                .to_string(),
            size: 1000,
            digest_sha256: None,
        }],
        body: None,
    }];

    let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
    assert_eq!(result.status, UpdateStatus::NoMatchingAsset);
}

#[test]
fn e2e_auto_apply_requires_global_flag() {
    let config = AppConfig::default();
    assert!(!config.auto_apply_updates);

    let mut app = TrackedApp::new("test".to_string(), "o".to_string(), "r".to_string());
    app.auto_apply_consent = true;
    app.launch_after_update = true;
    app.enabled = true;

    assert!(!should_auto_apply(&config, &app));

    // With global flag on, consent on, app enabled -> should auto apply
    let config2 = AppConfig {
        auto_apply_updates: true,
        ..Default::default()
    };
    assert!(should_auto_apply(&config2, &app));
}
