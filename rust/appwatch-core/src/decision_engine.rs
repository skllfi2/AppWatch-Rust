//! UpdateDecisionEngine — pure function for update evaluation.
//! Ported from C# AppWatch.Core.Domain.UpdateDecisionEngine.
//!
//! No I/O, no dependencies outside this crate. Fully unit-testable.

use crate::models::{
    ReleaseAsset, ReleaseInfo, SystemArchitecture, TrackedApp, UpdateCheckResult, UpdateStatus,
    UpdateStrategy,
};
use crate::version_parser::{ParsedVersion, try_parse};
use std::cmp::Ordering;

/// Evaluate whether an update is available for the given app.
///
/// # Parameters
/// - `app` — the tracked application
/// - `releases` — sorted list of releases from the source (newest first preferred, but we sort internally)
/// - `arch` — detected system architecture
/// - `quarantine_hours` — hours to quarantine fresh releases (0 = disabled)
///
/// # Returns
/// `UpdateCheckResult` with status and optional chosen asset.
pub fn evaluate(
    app: &TrackedApp,
    releases: &[ReleaseInfo],
    arch: SystemArchitecture,
    quarantine_hours: i32,
) -> UpdateCheckResult {
    if !app.enabled {
        return UpdateCheckResult {
            app: app.clone(),
            status: UpdateStatus::Disabled,
            new_release: None,
            chosen_asset: None,
            detail: None,
            strategy: app.strategy,
        };
    }

    // Filter out prereleases if app ignores them
    let filtered: Vec<&ReleaseInfo> = releases
        .iter()
        .filter(|r| !app.ignore_prereleases || !r.is_prerelease)
        .collect();

    // Sort by parsed version desc, then published_at desc
    let mut ordered: Vec<(&ReleaseInfo, Option<ParsedVersion>)> = filtered
        .iter()
        .map(|r| (*r, try_parse(&r.tag_name)))
        .collect();
    ordered.sort_by(|a, b| {
        match (a.1.clone(), b.1.clone()) {
            (Some(va), Some(vb)) => vb.cmp_precedence(&va), // newest first
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
        .then_with(|| b.0.published_at.cmp(&a.0.published_at))
    });

    // Pinned version
    if let Some(pinned) = &app.pinned_version {
        let latest_name = ordered
            .first()
            .map(|(r, _)| r.tag_name.as_str())
            .unwrap_or("none");
        return UpdateCheckResult {
            app: app.clone(),
            status: UpdateStatus::Pinned,
            new_release: ordered.first().map(|(r, _)| (*r).clone()),
            chosen_asset: None,
            detail: Some(format!(
                "pinned to {pinned} (latest available: {latest_name})"
            )),
            strategy: app.strategy,
        };
    }

    if ordered.is_empty() {
        return UpdateCheckResult {
            app: app.clone(),
            status: UpdateStatus::UpToDate,
            new_release: None,
            chosen_asset: None,
            detail: Some("no matching releases".to_string()),
            strategy: app.strategy,
        };
    }

    let newest = ordered.first().unwrap().0.clone();

    // A1: skipped version — treat as UpToDate until newer appears
    if let Some(skipped) = &app.skipped_version
        && skipped.eq_ignore_ascii_case(&newest.tag_name)
    {
        return UpdateCheckResult {
            app: app.clone(),
            status: UpdateStatus::UpToDate,
            new_release: Some(newest.clone()),
            chosen_asset: None,
            detail: Some(format!("version {skipped} skipped by user")),
            strategy: app.strategy,
        };
    }

    // Compare current version to newest
    let current_parsed = app.current_version.as_deref().and_then(try_parse);
    let newest_parsed = try_parse(&newest.tag_name);
    let is_newer = match (current_parsed, newest_parsed) {
        (Some(cv), Some(nv)) => nv.cmp_precedence(&cv) == std::cmp::Ordering::Greater,
        (None, Some(_)) => true, // no current version → anything is newer
        (_, None) => false,      // can't parse newest → not newer
    };

    if !is_newer {
        return UpdateCheckResult {
            app: app.clone(),
            status: UpdateStatus::UpToDate,
            new_release: Some(newest.clone()),
            chosen_asset: None,
            detail: None,
            strategy: app.strategy,
        };
    }

    // Supply Chain Protection: Quarantine fresh releases
    if quarantine_hours > 0 && newest.published_at != chrono::DateTime::<chrono::Utc>::default() {
        let age = chrono::Utc::now() - newest.published_at;
        if age.num_hours() < quarantine_hours as i64 {
            let remaining = chrono::Duration::hours(quarantine_hours as i64) - age;
            return UpdateCheckResult {
                app: app.clone(),
                status: UpdateStatus::UpToDate,
                new_release: Some(newest.clone()),
                chosen_asset: None,
                detail: Some(format!(
                    "release {} is in quarantine ({}m remaining before auto-apply)",
                    newest.tag_name,
                    remaining.num_minutes()
                )),
                strategy: app.strategy,
            };
        }
    }

    let strategy = determine_strategy(app, &newest);
    let priority = get_asset_priority(app, strategy);

    let candidates: Vec<&ReleaseAsset> = newest
        .assets
        .iter()
        .filter(|a| arch_rank(&a.name, arch) > 0 && is_windows_compatible(&a.name))
        .collect();

    let chosen = asset_selector_choose(&candidates, arch, &priority);
    let chosen_asset = chosen.map(|c| {
        newest
            .assets
            .iter()
            .find(|a| a.name == c.name)
            .cloned()
            .unwrap()
    });

    match chosen_asset {
        Some(asset) => UpdateCheckResult {
            app: app.clone(),
            status: UpdateStatus::UpdateAvailable,
            new_release: Some(newest.clone()),
            chosen_asset: Some(asset),
            detail: None,
            strategy,
        },
        None => UpdateCheckResult {
            app: app.clone(),
            status: UpdateStatus::NoMatchingAsset,
            new_release: Some(newest.clone()),
            chosen_asset: None,
            detail: Some(newest.tag_name.clone()),
            strategy,
        },
    }
}

/// Determine the update strategy for an app and release.
pub fn determine_strategy(app: &TrackedApp, release: &ReleaseInfo) -> UpdateStrategy {
    // If user specified a strategy, use it
    if app.strategy != UpdateStrategy::Auto {
        return app.strategy;
    }

    let assets = &release.assets;
    let has_msi = assets.iter().any(|a| a.name.ends_with(".msi"));
    let has_exe = assets
        .iter()
        .any(|a| a.name.ends_with(".exe") && !a.name.to_lowercase().contains("portable"));
    let has_zip = assets
        .iter()
        .any(|a| a.name.ends_with(".zip") || a.name.ends_with(".7z"));

    // Winget package ID takes priority
    if !app.winget_package_id.as_deref().unwrap_or("").is_empty() {
        return UpdateStrategy::Winget;
    }

    // Single-file portable releases replace the install directory
    if app.update_kind == crate::models::UpdateKind::PortableExe {
        return UpdateStrategy::PortableReplace;
    }

    // Portable zip with zip asset
    if app.update_kind == crate::models::UpdateKind::PortableZip && has_zip {
        return UpdateStrategy::PortableReplace;
    }

    // Non-portable app → built-in updater
    if app.update_kind != crate::models::UpdateKind::PortableZip
        && app.update_kind != crate::models::UpdateKind::PortableExe
    {
        return UpdateStrategy::BuiltInUpdater;
    }

    // MSI available
    if has_msi {
        return UpdateStrategy::SilentInstaller;
    }

    // EXE installer available
    if has_exe {
        return UpdateStrategy::SilentInstaller;
    }

    // ZIP available
    if has_zip {
        return UpdateStrategy::PortableReplace;
    }

    UpdateStrategy::Manual
}

/// Get asset extension priority for a strategy.
pub fn get_asset_priority(app: &TrackedApp, strategy: UpdateStrategy) -> Vec<&str> {
    match strategy {
        UpdateStrategy::Winget => Vec::new(),
        UpdateStrategy::BuiltInUpdater => match app.asset_extension_priority.as_deref() {
            Some(p) => p.iter().map(|s| s.as_str()).collect(),
            None => vec![".exe", ".msi"],
        },
        UpdateStrategy::SilentInstaller => vec![".msi", ".exe"],
        UpdateStrategy::PortableReplace => {
            if app.update_kind == crate::models::UpdateKind::PortableExe {
                vec![".exe", ".zip"]
            } else {
                vec![".zip", ".7z", ".tar.gz"]
            }
        }
        UpdateStrategy::ExternalLauncher => vec![".exe", ".msi"],
        _ => match app.asset_extension_priority.as_deref() {
            Some(p) => p.iter().map(|s| s.as_str()).collect(),
            None => vec![".msi", ".exe"],
        },
    }
}

/// Architecture rank for an asset name (0 = incompatible, 3 = exact match).
fn arch_rank(asset_name: &str, arch: SystemArchitecture) -> u32 {
    let lower = asset_name.to_lowercase();
    match arch {
        SystemArchitecture::X86_64 => {
            if lower.contains("x64") || lower.contains("amd64") || lower.contains("x86_64") {
                3
            } else if lower.contains("universal") {
                2
            } else if lower.contains("x86") && !lower.contains("x64") {
                1
            } else {
                0
            }
        }
        SystemArchitecture::Aarch64 => {
            if lower.contains("arm64") || lower.contains("aarch64") {
                3
            } else if lower.contains("universal") {
                2
            } else if lower.contains("arm") && !lower.contains("arm64") {
                1
            } else {
                0
            }
        }
        SystemArchitecture::X86 => {
            if lower.contains("x86") && !lower.contains("x64") && !lower.contains("amd64") {
                3
            } else if lower.contains("universal") {
                2
            } else {
                0
            }
        }
        SystemArchitecture::Arm => {
            if lower.contains("arm") && !lower.contains("arm64") {
                3
            } else if lower.contains("universal") {
                2
            } else {
                0
            }
        }
        SystemArchitecture::Unknown => 2, // universal compatible
    }
}

/// Check if asset name is Windows-compatible.
fn is_windows_compatible(asset_name: &str) -> bool {
    let lower = asset_name.to_lowercase();
    !lower.contains("macos")
        && !lower.contains("darwin")
        && !lower.contains(".deb")
        && !lower.contains(".rpm")
        && !lower.contains("linux")
        && !lower.contains("android")
        && !lower.contains("ios")
}

/// Choose the best asset from candidates.
fn asset_selector_choose<'a>(
    candidates: &'a [&'a ReleaseAsset],
    arch: SystemArchitecture,
    priority: &[&str],
) -> Option<&'a ReleaseAsset> {
    if candidates.is_empty() {
        return None;
    }

    // Score each candidate: (ext_priority, arch_rank, flavor_rank)
    let mut scored: Vec<(u32, u32, u32, &'a ReleaseAsset)> = candidates
        .iter()
        .map(|a| {
            let ext_score = priority
                .iter()
                .position(|p| a.name.ends_with(*p))
                .map(|p| (priority.len() - p) as u32)
                .unwrap_or(0);
            let arch_score = arch_rank(&a.name, arch);
            let flavor_score = flavor_rank(&a.name);
            (ext_score, arch_score, flavor_score, *a)
        })
        .collect();

    scored.sort_by(|a, b| {
        b.0.cmp(&a.0) // ext priority desc
            .then_with(|| b.1.cmp(&a.1)) // arch rank desc
            .then_with(|| b.2.cmp(&a.2)) // flavor rank desc
    });

    scored.first().map(|(_, _, _, a)| *a)
}

/// Flavor rank: stable (3) > prerelease (2) > unstable (1) > debug (0).
fn flavor_rank(asset_name: &str) -> u32 {
    let lower = asset_name.to_lowercase();
    if lower.contains("stable") {
        3
    } else if lower.contains("beta") || lower.contains("rc") || lower.contains("preview") {
        2
    } else if lower.contains("nightly") || lower.contains("canary") || lower.contains("snapshot") {
        1
    } else if lower.contains("debug") {
        0
    } else {
        2 // default: treat as prerelease-level
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::*;

    fn make_app() -> TrackedApp {
        TrackedApp::new(
            "Test App".to_string(),
            "owner".to_string(),
            "repo".to_string(),
        )
    }

    fn make_release(tag: &str, assets: Vec<ReleaseAsset>) -> ReleaseInfo {
        ReleaseInfo {
            tag_name: tag.to_string(),
            is_prerelease: false,
            published_at: chrono::Utc::now(),
            assets,
            body: None,
        }
    }

    #[test]
    fn evaluate_up_to_date_when_current_equals_newest() {
        let mut app = make_app();
        app.current_version = Some("1.2.0".to_string());
        let releases = vec![make_release(
            "1.2.0",
            vec![ReleaseAsset {
                name: "app-x64.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        )];
        let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
        assert_eq!(result.status, UpdateStatus::UpToDate);
    }

    #[test]
    fn evaluate_update_available_when_newer() {
        let mut app = make_app();
        app.current_version = Some("1.0.0".to_string());
        let releases = vec![make_release(
            "1.2.0",
            vec![ReleaseAsset {
                name: "app-x64.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        )];
        let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
        assert_eq!(result.status, UpdateStatus::UpdateAvailable);
        assert_eq!(result.new_release.unwrap().tag_name, "1.2.0");
        assert_eq!(result.chosen_asset.unwrap().name, "app-x64.zip");
    }

    #[test]
    fn evaluate_pinned_never_updates() {
        let mut app = make_app();
        app.current_version = Some("1.0.0".to_string());
        app.pinned_version = Some("1.0.0".to_string());
        let releases = vec![make_release(
            "2.0.0",
            vec![ReleaseAsset {
                name: "app-x64.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        )];
        let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
        assert_eq!(result.status, UpdateStatus::Pinned);
    }

    #[test]
    fn evaluate_disabled_when_disabled() {
        let mut app = make_app();
        app.enabled = false;
        let releases = vec![make_release(
            "2.0.0",
            vec![ReleaseAsset {
                name: "app-x64.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        )];
        let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
        assert_eq!(result.status, UpdateStatus::Disabled);
    }

    #[test]
    fn evaluate_no_matching_asset_when_only_incompatible() {
        let mut app = make_app();
        app.current_version = Some("1.0.0".to_string());
        let releases = vec![make_release(
            "2.0.0",
            vec![ReleaseAsset {
                name: "app-arm64.zip".to_string(),
                download_url: "https://example.com/a.zip".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        )];
        let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 0);
        assert_eq!(result.status, UpdateStatus::NoMatchingAsset);
    }

    #[test]
    fn determine_strategy_winget_when_package_id_set() {
        let mut app = make_app();
        app.winget_package_id = Some("Git.Git".to_string());
        let release = make_release(
            "2.0.0",
            vec![ReleaseAsset {
                name: "app-x64.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        );
        assert_eq!(determine_strategy(&app, &release), UpdateStrategy::Winget);
    }

    #[test]
    fn determine_strategy_portable_replace_for_zip() {
        let mut app = make_app();
        app.update_kind = crate::models::UpdateKind::PortableZip;
        let release = make_release(
            "2.0.0",
            vec![ReleaseAsset {
                name: "app-x64.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        );
        assert_eq!(
            determine_strategy(&app, &release),
            UpdateStrategy::PortableReplace
        );
    }

    #[test]
    fn arch_rank_exact_match() {
        assert_eq!(arch_rank("app-x64.zip", SystemArchitecture::X86_64), 3);
        assert_eq!(arch_rank("app-arm64.zip", SystemArchitecture::Aarch64), 3);
        assert_eq!(arch_rank("app-arm64.zip", SystemArchitecture::X86_64), 0);
    }

    #[test]
    fn flavor_rank_stable_highest() {
        assert_eq!(flavor_rank("app-stable-x64.zip"), 3);
        assert_eq!(flavor_rank("app-beta-x64.zip"), 2);
        assert_eq!(flavor_rank("app-nightly-x64.zip"), 1);
        assert_eq!(flavor_rank("app-debug-x64.zip"), 0);
    }

    #[test]
    fn quarantine_blocks_fresh_release() {
        let mut app = make_app();
        app.current_version = Some("1.0.0".to_string());
        let fresh = chrono::Utc::now() - chrono::Duration::minutes(30);
        let releases = vec![ReleaseInfo {
            tag_name: "2.0.0".to_string(),
            is_prerelease: false,
            published_at: fresh,
            assets: vec![ReleaseAsset {
                name: "app-x64.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            }],
            body: None,
        }];
        let result = evaluate(&app, &releases, SystemArchitecture::X86_64, 2); // 2 hours quarantine
        assert_eq!(result.status, UpdateStatus::UpToDate);
        assert!(result.detail.unwrap().contains("quarantine"));
    }

    #[test]
    fn determine_strategy_built_in_updater_for_installer_kind() {
        let mut app = make_app();
        app.update_kind = crate::models::UpdateKind::Installer;
        let release = make_release(
            "2.0.0",
            vec![ReleaseAsset {
                name: "app-x64.msi".to_string(),
                download_url: "https://example.com/app.msi".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        );
        // Installer kind → BuiltInUpdater (non-portable)
        assert_eq!(
            determine_strategy(&app, &release),
            UpdateStrategy::BuiltInUpdater
        );
    }

    #[test]
    fn determine_strategy_built_in_updater_for_external_kind() {
        let mut app = make_app();
        app.update_kind = crate::models::UpdateKind::External;
        let release = make_release(
            "2.0.0",
            vec![ReleaseAsset {
                name: "app-x64.exe".to_string(),
                download_url: "https://example.com/app.exe".to_string(),
                size: 100,
                digest_sha256: None,
            }],
        );
        assert_eq!(
            determine_strategy(&app, &release),
            UpdateStrategy::BuiltInUpdater
        );
    }

    #[test]
    fn get_asset_priority_for_winget() {
        let app = make_app();
        let priority = get_asset_priority(&app, UpdateStrategy::Winget);
        assert!(priority.is_empty());
    }

    #[test]
    fn get_asset_priority_for_silent_installer() {
        let app = make_app();
        let priority = get_asset_priority(&app, UpdateStrategy::SilentInstaller);
        assert_eq!(priority, vec![".msi", ".exe"]);
    }

    #[test]
    fn get_asset_priority_for_portable_replace() {
        let mut app = make_app();
        app.update_kind = crate::models::UpdateKind::PortableZip;
        let priority = get_asset_priority(&app, UpdateStrategy::PortableReplace);
        assert_eq!(priority, vec![".zip", ".7z", ".tar.gz"]);
    }

    #[test]
    fn is_windows_compatible_filters_non_windows() {
        assert!(is_windows_compatible("app-x64.zip"));
        assert!(!is_windows_compatible("app-macos.dmg"));
        assert!(!is_windows_compatible("app-linux.deb"));
        assert!(!is_windows_compatible("app-linux.rpm"));
    }

    #[test]
    fn asset_selector_choose_prefers_higher_priority() {
        let candidates = [
            ReleaseAsset {
                name: "app-x64.exe".to_string(),
                download_url: "https://example.com/app.exe".to_string(),
                size: 100,
                digest_sha256: None,
            },
            ReleaseAsset {
                name: "app-x64.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            },
        ];
        let refs: Vec<&ReleaseAsset> = candidates.iter().collect();
        let chosen = asset_selector_choose(&refs, SystemArchitecture::X86_64, &[".zip", ".exe"]);
        assert!(chosen.is_some());
        assert_eq!(chosen.unwrap().name, "app-x64.zip");
    }
}
