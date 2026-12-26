//! ProfileManager — export/import of application profiles with secret redaction.
//! Ported from C# AppWatch.Core.Domain.ProfileManager.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::models::{AppConfig, AppTheme, TrackedApp, UpdateKind, UpdateStrategy};

/// Data Transfer Object representing a portable tracked application in an exported manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackedAppDto {
    pub name: String,
    pub repo_owner: String,
    pub repo_name: String,
    pub description: Option<String>,
    pub install_directory: Option<String>,
    pub executable_name: Option<String>,
    #[serde(default)]
    pub update_kind: UpdateKind,
    pub winget_package_id: Option<String>,
    pub process_name: Option<String>,
    #[serde(default)]
    pub launch_after_update: bool,
    #[serde(default)]
    pub auto_apply_consent: bool,
    #[serde(default)]
    pub allow_unsigned_installer: bool,
    #[serde(default = "default_true")]
    pub ignore_prereleases: bool,
    pub pinned_version: Option<String>,
    pub skipped_version: Option<String>,
    pub current_version: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub auto_detect_version: bool,
    pub registry_key_name: Option<String>,
    pub version_exe_name: Option<String>,
    pub version_file_path: Option<String>,
    pub version_file_regex: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub strategy: UpdateStrategy,
    pub category: crate::models::AppCategory,
    pub source_origin: crate::models::AppSourceOrigin,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub is_in_place_install: bool,
}

/// Portable manifest structure for migration across machines or dotfiles backup.
/// Tokens and system secrets are omitted by default for safety.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileManifest {
    pub manifest_version: i32,
    pub exported_at_utc: chrono::DateTime<chrono::Utc>,
    /// GitHub token — omitted by default unless include_secrets=true
    pub github_token: Option<String>,
    pub language: String,
    pub theme: AppTheme,
    pub auto_check_enabled: bool,
    pub auto_apply_updates: bool,
    pub check_interval_hours: i32,
    pub download_mirrors: Vec<String>,
    pub tracked_apps: Vec<TrackedAppDto>,
}

/// Result of applying a manifest to a config.
#[derive(Debug, Clone)]
pub struct ManifestImportReport {
    pub added_count: i32,
    pub skipped_duplicates_count: i32,
}

impl ProfileManifest {
    pub fn new() -> Self {
        Self {
            manifest_version: 1,
            exported_at_utc: chrono::Utc::now(),
            github_token: None,
            language: "ru".to_string(),
            theme: AppTheme::System,
            auto_check_enabled: true,
            auto_apply_updates: false,
            check_interval_hours: 6,
            download_mirrors: vec![
                "https://ghfast.top/".to_string(),
                "https://ghproxy.net/".to_string(),
            ],
            tracked_apps: Vec::new(),
        }
    }
}

impl Default for ProfileManifest {
    fn default() -> Self {
        Self::new()
    }
}

/// Export configuration as a portable, sanitized manifest JSON.
/// Excludes API tokens unless explicitly requested.
pub fn export_manifest_json(config: &AppConfig, include_secrets: bool) -> String {
    let manifest = ProfileManifest {
        manifest_version: 1,
        exported_at_utc: chrono::Utc::now(),
        github_token: if include_secrets {
            config.github_token.clone()
        } else {
            None
        },
        language: config.language.clone(),
        theme: config.theme,
        auto_check_enabled: config.auto_check_enabled,
        auto_apply_updates: config.auto_apply_updates,
        check_interval_hours: config.check_interval_hours,
        download_mirrors: config.download_mirrors.clone(),
        tracked_apps: config
            .tracked_apps
            .iter()
            .map(|app| TrackedAppDto {
                name: app.name.clone(),
                repo_owner: app.repo_owner.clone(),
                repo_name: app.repo_name.clone(),
                description: app.description.clone(),
                install_directory: app.install_directory.clone(),
                executable_name: app.executable_name.clone(),
                update_kind: app.update_kind,
                winget_package_id: app.winget_package_id.clone(),
                process_name: app.process_name.clone(),
                launch_after_update: app.launch_after_update,
                auto_apply_consent: app.auto_apply_consent,
                allow_unsigned_installer: app.allow_unsigned_installer,
                ignore_prereleases: app.ignore_prereleases,
                pinned_version: app.pinned_version.clone(),
                skipped_version: app.skipped_version.clone(),
                current_version: app.current_version.clone(),
                enabled: app.enabled,
                auto_detect_version: app.auto_detect_version,
                registry_key_name: app.registry_key_name.clone(),
                version_exe_name: app.version_exe_name.clone(),
                version_file_path: app.version_file_path.clone(),
                version_file_regex: app.version_file_regex.clone(),
                avatar_url: app.avatar_url.clone(),
                strategy: app.strategy,
                category: app.category,
                source_origin: app.source_origin,
                tags: app.tags.clone(),
                is_in_place_install: app.is_in_place_install,
            })
            .collect(),
    };

    serde_json::to_string_pretty(&manifest).unwrap_or_default()
}

/// Parse a manifest JSON string into a ProfileManifest.
pub fn parse_manifest_json(json: &str) -> Option<ProfileManifest> {
    if json.trim().is_empty() {
        return None;
    }
    serde_json::from_str(json).ok()
}

/// Apply a manifest into the target AppConfig, expanding path macros and deduplicating apps.
pub fn apply_manifest(
    manifest: &ProfileManifest,
    target_config: &mut AppConfig,
) -> ManifestImportReport {
    let mut added = 0;
    let mut skipped = 0;

    let existing_keys: HashSet<String> = target_config
        .tracked_apps
        .iter()
        .map(|a| {
            format!(
                "{}/{}",
                a.repo_owner.to_lowercase(),
                a.repo_name.to_lowercase()
            )
        })
        .collect();

    for dto in &manifest.tracked_apps {
        if dto.repo_name.trim().is_empty() || dto.repo_owner.trim().is_empty() {
            skipped += 1;
            continue;
        }

        let key = format!(
            "{}/{}",
            dto.repo_owner.to_lowercase(),
            dto.repo_name.to_lowercase()
        );
        if existing_keys.contains(&key) {
            skipped += 1;
            continue;
        }

        let app = TrackedApp {
            name: dto.name.clone(),
            repo_owner: dto.repo_owner.clone(),
            repo_name: dto.repo_name.clone(),
            description: dto.description.clone(),
            install_directory: dto.install_directory.clone(),
            executable_name: dto.executable_name.clone(),
            update_kind: dto.update_kind,
            winget_package_id: dto.winget_package_id.clone(),
            process_name: dto.process_name.clone(),
            launch_after_update: dto.launch_after_update,
            auto_apply_consent: dto.auto_apply_consent,
            allow_unsigned_installer: dto.allow_unsigned_installer,
            last_check_status: None,
            last_check_utc: None,
            consecutive_error_count: 0,
            asset_extension_priority: None,
            ignore_prereleases: dto.ignore_prereleases,
            pinned_version: dto.pinned_version.clone(),
            skipped_version: dto.skipped_version.clone(),
            current_version: dto.current_version.clone(),
            enabled: dto.enabled,
            auto_detect_version: dto.auto_detect_version,
            registry_key_name: dto.registry_key_name.clone(),
            version_exe_name: dto.version_exe_name.clone(),
            version_file_path: dto.version_file_path.clone(),
            version_file_regex: dto.version_file_regex.clone(),
            avatar_url: dto.avatar_url.clone(),
            strategy: dto.strategy,
            category: dto.category,
            source_origin: dto.source_origin,
            tags: dto.tags.clone(),
            is_in_place_install: dto.is_in_place_install,
            package_tool_manager: None,
            feed_or_web_url: None,
            web_version_regex: None,
            download_url_template: None,
            pinned_certificate_thumbprint: None,
            pinned_certificate_subject: None,
        };

        target_config.tracked_apps.push(app);
        added += 1;
    }

    ManifestImportReport {
        added_count: added,
        skipped_duplicates_count: skipped,
    }
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AppConfig;

    #[test]
    fn export_excludes_github_token_by_default() {
        let config = AppConfig {
            github_token: Some("ghp_secret".to_string()),
            ..AppConfig::default()
        };
        let json = export_manifest_json(&config, false);
        let manifest: ProfileManifest = serde_json::from_str(&json).unwrap();
        assert!(manifest.github_token.is_none());
    }

    #[test]
    fn export_includes_github_token_when_requested() {
        let config = AppConfig {
            github_token: Some("ghp_secret".to_string()),
            ..AppConfig::default()
        };
        let json = export_manifest_json(&config, true);
        let manifest: ProfileManifest = serde_json::from_str(&json).unwrap();
        assert_eq!(manifest.github_token, Some("ghp_secret".to_string()));
    }

    #[test]
    fn apply_manifest_deduplicates() {
        let mut manifest = ProfileManifest::new();
        manifest.tracked_apps.push(TrackedAppDto {
            name: "App1".to_string(),
            repo_owner: "owner".to_string(),
            repo_name: "repo".to_string(),
            description: None,
            install_directory: None,
            executable_name: None,
            update_kind: UpdateKind::PortableZip,
            winget_package_id: None,
            process_name: None,
            launch_after_update: false,
            auto_apply_consent: false,
            allow_unsigned_installer: false,
            ignore_prereleases: true,
            pinned_version: None,
            skipped_version: None,
            current_version: None,
            enabled: true,
            auto_detect_version: true,
            registry_key_name: None,
            version_exe_name: None,
            version_file_path: None,
            version_file_regex: None,
            avatar_url: None,
            strategy: UpdateStrategy::Auto,
            category: crate::models::AppCategory::Uncategorized,
            source_origin: crate::models::AppSourceOrigin::GitHubRelease,
            tags: Vec::new(),
            is_in_place_install: false,
        });

        let mut config = AppConfig::default();
        config.tracked_apps.push(TrackedApp {
            name: "App1".to_string(),
            repo_owner: "owner".to_string(),
            repo_name: "repo".to_string(),
            description: None,
            install_directory: None,
            executable_name: None,
            update_kind: UpdateKind::PortableZip,
            winget_package_id: None,
            process_name: None,
            launch_after_update: false,
            auto_apply_consent: false,
            allow_unsigned_installer: false,
            last_check_status: None,
            last_check_utc: None,
            consecutive_error_count: 0,
            asset_extension_priority: None,
            ignore_prereleases: true,
            pinned_version: None,
            skipped_version: None,
            current_version: None,
            enabled: true,
            auto_detect_version: true,
            registry_key_name: None,
            version_exe_name: None,
            version_file_path: None,
            version_file_regex: None,
            avatar_url: None,
            strategy: UpdateStrategy::Auto,
            category: crate::models::AppCategory::Uncategorized,
            source_origin: crate::models::AppSourceOrigin::GitHubRelease,
            tags: Vec::new(),
            is_in_place_install: false,
            package_tool_manager: None,
            feed_or_web_url: None,
            web_version_regex: None,
            download_url_template: None,
            pinned_certificate_thumbprint: None,
            pinned_certificate_subject: None,
        });

        let report = apply_manifest(&manifest, &mut config);
        assert_eq!(report.added_count, 0);
        assert_eq!(report.skipped_duplicates_count, 1);
        assert_eq!(config.tracked_apps.len(), 1);
    }

    #[test]
    fn apply_manifest_adds_new_apps() {
        let mut manifest = ProfileManifest::new();
        manifest.tracked_apps.push(TrackedAppDto {
            name: "NewApp".to_string(),
            repo_owner: "newowner".to_string(),
            repo_name: "newrepo".to_string(),
            description: None,
            install_directory: None,
            executable_name: None,
            update_kind: UpdateKind::PortableZip,
            winget_package_id: None,
            process_name: None,
            launch_after_update: false,
            auto_apply_consent: false,
            allow_unsigned_installer: false,
            ignore_prereleases: true,
            pinned_version: None,
            skipped_version: None,
            current_version: None,
            enabled: true,
            auto_detect_version: true,
            registry_key_name: None,
            version_exe_name: None,
            version_file_path: None,
            version_file_regex: None,
            avatar_url: None,
            strategy: UpdateStrategy::Auto,
            category: crate::models::AppCategory::Uncategorized,
            source_origin: crate::models::AppSourceOrigin::GitHubRelease,
            tags: Vec::new(),
            is_in_place_install: false,
        });

        let mut config = AppConfig::default();
        let report = apply_manifest(&manifest, &mut config);
        assert_eq!(report.added_count, 1);
        assert_eq!(report.skipped_duplicates_count, 0);
        assert_eq!(config.tracked_apps.len(), 1);
    }

    #[test]
    fn profile_manifest_new_is_empty() {
        let manifest = ProfileManifest::new();
        assert!(manifest.tracked_apps.is_empty());
        assert!(manifest.github_token.is_none());
    }

    #[test]
    fn export_manifest_json_empty_config() {
        let config = AppConfig::default();
        let json = export_manifest_json(&config, false);
        let manifest: ProfileManifest = serde_json::from_str(&json).unwrap();
        assert!(manifest.tracked_apps.is_empty());
        assert!(manifest.github_token.is_none());
    }

    #[test]
    fn export_manifest_json_includes_tracked_apps() {
        let mut config = AppConfig::default();
        config.tracked_apps.push(TrackedApp {
            name: "TestApp".to_string(),
            repo_owner: "owner".to_string(),
            repo_name: "repo".to_string(),
            description: None,
            install_directory: None,
            executable_name: None,
            update_kind: UpdateKind::PortableZip,
            winget_package_id: None,
            process_name: None,
            launch_after_update: false,
            auto_apply_consent: false,
            allow_unsigned_installer: false,
            last_check_status: None,
            last_check_utc: None,
            consecutive_error_count: 0,
            asset_extension_priority: None,
            ignore_prereleases: true,
            pinned_version: None,
            skipped_version: None,
            current_version: None,
            enabled: true,
            auto_detect_version: true,
            registry_key_name: None,
            version_exe_name: None,
            version_file_path: None,
            version_file_regex: None,
            avatar_url: None,
            strategy: UpdateStrategy::Auto,
            category: crate::models::AppCategory::Uncategorized,
            source_origin: crate::models::AppSourceOrigin::GitHubRelease,
            tags: Vec::new(),
            is_in_place_install: false,
            package_tool_manager: None,
            feed_or_web_url: None,
            web_version_regex: None,
            download_url_template: None,
            pinned_certificate_thumbprint: None,
            pinned_certificate_subject: None,
        });
        let json = export_manifest_json(&config, false);
        let manifest: ProfileManifest = serde_json::from_str(&json).unwrap();
        assert_eq!(manifest.tracked_apps.len(), 1);
        assert_eq!(manifest.tracked_apps[0].name, "TestApp");
    }
}
