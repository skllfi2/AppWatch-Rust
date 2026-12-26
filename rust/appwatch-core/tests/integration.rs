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
