//! Asset selection — choose the best release asset for the host platform.
//! Ported from C# AppWatch.Core.Domain.AssetSelection:
//!   AssetSelector, AssetArchitectureMatcher, PlatformAssetFilter.
//!
//! Pure domain logic: given a list of candidate assets and the host
//! architecture, return the best matching asset (or None).

use crate::models::{ReleaseAsset, SystemArchitecture};

/// Match an asset name against the host architecture.
///
/// Returns a rank: 3 = exact arch match, 2 = universal, 1 = compatible
/// sub-arch, 0 = incompatible.
pub fn asset_arch_rank(asset_name: &str, arch: SystemArchitecture) -> u32 {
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

/// Check if an asset name is compatible with Windows.
pub fn is_windows_compatible(asset_name: &str) -> bool {
    let lower = asset_name.to_lowercase();
    !lower.contains("macos")
        && !lower.contains("darwin")
        && !lower.contains(".deb")
        && !lower.contains(".rpm")
        && !lower.contains("linux")
        && !lower.contains("android")
        && !lower.contains("ios")
}

/// Filter assets: keep only those compatible with the host arch and Windows.
pub struct PlatformAssetFilter;

impl PlatformAssetFilter {
    /// Filter candidates: keep only arch-compatible + Windows-compatible assets.
    pub fn filter(candidates: &[ReleaseAsset], arch: SystemArchitecture) -> Vec<&ReleaseAsset> {
        candidates
            .iter()
            .filter(|a| asset_arch_rank(&a.name, arch) > 0 && is_windows_compatible(&a.name))
            .collect()
    }
}

/// Score an asset for selection.
///
/// Score components: extension priority (higher = better), arch rank,
/// flavor rank (stable > beta > nightly > debug).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AssetScore {
    ext_priority: u32,
    arch_rank: u32,
    flavor_rank: u32,
}

/// Select the best asset from candidates.
pub struct AssetSelector;

impl AssetSelector {
    /// Choose the best asset from `candidates` using `priority` extensions
    /// and host `arch`.
    ///
    /// Returns `None` if no candidates are compatible.
    pub fn choose(
        candidates: &[ReleaseAsset],
        arch: SystemArchitecture,
        priority: &[&str],
    ) -> Option<ReleaseAsset> {
        let filtered: Vec<&ReleaseAsset> = PlatformAssetFilter::filter(candidates, arch);
        if filtered.is_empty() {
            return None;
        }

        let mut scored: Vec<(AssetScore, &ReleaseAsset)> = filtered
            .iter()
            .map(|a| {
                let ext_score = priority
                    .iter()
                    .position(|p| a.name.ends_with(*p))
                    .map(|p| (priority.len() - p) as u32)
                    .unwrap_or(0);
                let arch_rank = asset_arch_rank(&a.name, arch);
                let flavor_score = flavor_rank(&a.name);
                (
                    AssetScore {
                        ext_priority: ext_score,
                        arch_rank,
                        flavor_rank: flavor_score,
                    },
                    *a,
                )
            })
            .collect();

        scored.sort_by(|a, b| {
            b.0.ext_priority
                .cmp(&a.0.ext_priority) // ext priority desc
                .then_with(|| b.0.arch_rank.cmp(&a.0.arch_rank)) // arch rank desc
                .then_with(|| b.0.flavor_rank.cmp(&a.0.flavor_rank)) // flavor desc
        });

        scored.first().map(|(_, a)| (*a).clone())
    }

    /// Choose the best asset using the app's `asset_extension_priority`
    /// if set, otherwise a default for the given strategy.
    pub fn choose_for_strategy(
        candidates: &[ReleaseAsset],
        arch: SystemArchitecture,
        app_update_kind: crate::models::UpdateKind,
        strategy: crate::models::UpdateStrategy,
        app_priority: Option<&Vec<String>>,
    ) -> Option<ReleaseAsset> {
        let priority: Vec<&str> = match app_priority {
            Some(p) => p.iter().map(|s| s.as_str()).collect(),
            None => default_priority(app_update_kind, strategy),
        };
        Self::choose(candidates, arch, &priority)
    }
}

/// Default extension priority by update kind and strategy.
fn default_priority(
    _update_kind: crate::models::UpdateKind,
    strategy: crate::models::UpdateStrategy,
) -> Vec<&'static str> {
    match strategy {
        crate::models::UpdateStrategy::PortableReplace => vec![".zip", ".7z", ".tar.gz"],
        crate::models::UpdateStrategy::SilentInstaller => vec![".msi", ".exe"],
        crate::models::UpdateStrategy::Winget => vec![],
        crate::models::UpdateStrategy::BuiltInUpdater => vec![".exe", ".msi"],
        crate::models::UpdateStrategy::ExternalLauncher => vec![".exe", ".msi"],
        _ => vec![".msi", ".exe"],
    }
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

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset {
            name: name.to_string(),
            download_url: format!("https://example.com/{name}"),
            size: 100,
            digest_sha256: None,
        }
    }

    #[test]
    fn arch_rank_exact_match_x64() {
        assert_eq!(
            asset_arch_rank("app-x64.zip", SystemArchitecture::X86_64),
            3
        );
        assert_eq!(
            asset_arch_rank("app-arm64.zip", SystemArchitecture::Aarch64),
            3
        );
        assert_eq!(
            asset_arch_rank("app-arm64.zip", SystemArchitecture::X86_64),
            0
        );
    }

    #[test]
    fn windows_compatible_filters_non_windows() {
        assert!(is_windows_compatible("app-x64.zip"));
        assert!(!is_windows_compatible("app-macos.dmg"));
        assert!(!is_windows_compatible("app-linux.deb"));
        assert!(!is_windows_compatible("app-linux.rpm"));
    }

    #[test]
    fn platform_asset_filter_keeps_compatible() {
        let candidates = vec![
            asset("app-x64.zip"),
            asset("app-arm64.zip"),
            asset("app-macos.dmg"),
        ];
        let filtered = PlatformAssetFilter::filter(&candidates, SystemArchitecture::X86_64);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "app-x64.zip");
    }

    #[test]
    fn asset_selector_chooses_best_extension() {
        let candidates = vec![
            asset("app-x64.msi"),
            asset("app-x64.zip"),
            asset("app-x64.exe"),
        ];
        let chosen = AssetSelector::choose(
            &candidates,
            SystemArchitecture::X86_64,
            &[".zip", ".exe", ".msi"],
        );
        assert!(chosen.is_some());
        assert_eq!(chosen.unwrap().name, "app-x64.zip");
    }

    #[test]
    fn asset_selector_none_when_incompatible() {
        let candidates = vec![asset("app-arm64.zip")];
        let chosen = AssetSelector::choose(&candidates, SystemArchitecture::X86_64, &[".zip"]);
        assert!(chosen.is_none());
    }

    #[test]
    fn asset_selector_prefers_stable() {
        let candidates = vec![
            asset("app-nightly-x64.zip"),
            asset("app-stable-x64.zip"),
            asset("app-beta-x64.zip"),
        ];
        let chosen = AssetSelector::choose(&candidates, SystemArchitecture::X86_64, &[".zip"]);
        assert_eq!(chosen.unwrap().name, "app-stable-x64.zip");
    }

    #[test]
    fn default_priority_portable_replace() {
        let p = default_priority(UpdateKind::PortableZip, UpdateStrategy::PortableReplace);
        assert_eq!(p, vec![".zip", ".7z", ".tar.gz"]);
    }

    #[test]
    fn default_priority_silent_installer() {
        let p = default_priority(UpdateKind::Installer, UpdateStrategy::SilentInstaller);
        assert_eq!(p, vec![".msi", ".exe"]);
    }

    #[test]
    fn flavor_rank_stable_highest() {
        assert_eq!(flavor_rank("app-stable.zip"), 3);
        assert_eq!(flavor_rank("app-beta.zip"), 2);
        assert_eq!(flavor_rank("app-nightly.zip"), 1);
        assert_eq!(flavor_rank("app-debug.zip"), 0);
    }

    #[test]
    fn asset_arch_rank_universal() {
        assert_eq!(
            asset_arch_rank("app-universal.zip", SystemArchitecture::X86_64),
            2
        );
        assert_eq!(
            asset_arch_rank("app-universal.zip", SystemArchitecture::Aarch64),
            2
        );
    }

    #[test]
    fn asset_arch_rank_compatible_subarch() {
        // x86 is compatible sub-arch for x86_64
        assert_eq!(
            asset_arch_rank("app-x86.zip", SystemArchitecture::X86_64),
            1
        );
    }

    #[test]
    fn is_windows_compatible_windows_files() {
        assert!(is_windows_compatible("app.exe"));
        assert!(is_windows_compatible("app.msi"));
        assert!(is_windows_compatible("app.zip"));
        assert!(is_windows_compatible("app-7z.7z"));
    }

    #[test]
    fn choose_for_strategy_uses_app_priority() {
        let candidates = vec![asset("app-x64.zip"), asset("app-x64.exe")];
        let priority = vec![".exe".to_string(), ".zip".to_string()];
        let chosen = AssetSelector::choose_for_strategy(
            &candidates,
            SystemArchitecture::X86_64,
            UpdateKind::Installer,
            UpdateStrategy::Auto,
            Some(&priority),
        );
        assert!(chosen.is_some());
        assert_eq!(chosen.unwrap().name, "app-x64.exe");
    }
}
