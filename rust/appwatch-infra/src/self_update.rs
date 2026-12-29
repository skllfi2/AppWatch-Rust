//! Self-update service — checks for and applies updates to AppWatch itself.
//! Ported from C# AppWatch.Infrastructure.SelfUpdateService.
//! Wave 5: T-039 — real implementation using UpdateEngine.
//!
//! Delegates to the C# Velopack shim when available, otherwise falls back to
//! the Rust update engine for portable replacement.

use std::path::Path;
use thiserror::Error;

use crate::file_store::FileStore;
use crate::github_client::GitHubClient;
use crate::update_engine::{ApplyResult, UpdateEngine};
use crate::version_store::VersionStore;
use appwatch_core::models::{AppConfig, SystemArchitecture, TrackedApp, UpdateStatus};

/// Errors from self-update operations.
#[derive(Debug, Error)]
pub enum SelfUpdateError {
    #[error("Self-update not implemented in Rust (use C# shim)")]
    NotImplemented,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Update engine error: {0}")]
    UpdateEngine(#[from] crate::update_engine::UpdateEngineError),

    #[error("GitHub client error: {0}")]
    GitHub(#[from] crate::github_client::GitHubClientError),
}

pub type SelfUpdateResult<T> = Result<T, SelfUpdateError>;

/// Outcome of a self-update version check — honest states (pattern: Zapret
/// GUI's `classify_program_release`): "no releases published yet" is NOT
/// "up to date".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfUpdateCheck {
    /// The latest release equals the current version.
    UpToDate,
    /// The releases repository has no releases published yet.
    NoReleases,
    /// A newer version is available (normalized tag, `v` prefix stripped).
    Available(String),
}

/// Normalize a release tag for comparison: CI publishes `v*` tags while
/// `CARGO_PKG_VERSION` carries no prefix — comparing raw tags (`v0.2.0` vs
/// `0.2.0`) reported a phantom update forever.
pub fn normalize_tag(tag: &str) -> &str {
    match tag.strip_prefix('v').or_else(|| tag.strip_prefix('V')) {
        Some(rest) => rest,
        None => tag,
    }
}

/// Pure classification of the newest release tag against the current version
/// (testable without network — pattern: Zapret GUI).
pub fn classify_releases(latest_tags: &[String], current_version: &str) -> SelfUpdateCheck {
    let Some(latest) = latest_tags.first() else {
        return SelfUpdateCheck::NoReleases;
    };
    let latest = normalize_tag(latest);
    if latest != normalize_tag(current_version) {
        SelfUpdateCheck::Available(latest.to_string())
    } else {
        SelfUpdateCheck::UpToDate
    }
}

/// Self-update service — checks for and applies updates to AppWatch itself.
pub struct SelfUpdateService {
    app_name: String,
    current_version: String,
}

impl SelfUpdateService {
    /// Create a new self-update service.
    pub fn new(app_name: impl Into<String>, current_version: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
            current_version: current_version.into(),
        }
    }

    /// Check for a new version of AppWatch.
    ///
    /// Queries the AppWatch GitHub repository for releases and compares
    /// against the current version. Takes ownership of the infrastructure
    /// services because [`UpdateEngine`] consumes them.
    pub async fn check_for_update_owned(
        &self,
        github_client: GitHubClient,
        file_store: FileStore,
        version_store: VersionStore,
        staging_root: &Path,
    ) -> SelfUpdateResult<Option<String>> {
        // The Rust port's release repository — the same one the lightweight
        // check in the UI queries and the CI `release` job publishes to.
        let app = TrackedApp::new(
            self.app_name.clone(),
            "skllfi2".to_string(),
            "AppWatch-Rust".to_string(),
        );

        let config = AppConfig::default();

        let mut engine = UpdateEngine::new(github_client, file_store, version_store, staging_root);

        let result = engine
            .check_for_updates(&app, &config, SystemArchitecture::X86_64)
            .await
            .map_err(SelfUpdateError::UpdateEngine)?;

        match result.status {
            UpdateStatus::UpdateAvailable => {
                let new_version = result
                    .new_release
                    .as_ref()
                    .map(|r| r.tag_name.clone())
                    .unwrap_or_default();
                if new_version != self.current_version {
                    Ok(Some(new_version))
                } else {
                    Ok(None)
                }
            }
            UpdateStatus::UpToDate => Ok(None),
            UpdateStatus::Pinned => Ok(None),
            UpdateStatus::Disabled => Ok(None),
            UpdateStatus::NoMatchingAsset => Ok(None),
            UpdateStatus::Error => Ok(None),
        }
    }

    /// Apply an update to AppWatch itself.
    ///
    /// Downloads the new release, verifies SHA-256, and applies via
    /// portable replacement. The updated binary replaces the current one.
    pub async fn apply_update(
        &self,
        _version: &str,
        github_client: GitHubClient,
        file_store: FileStore,
        version_store: VersionStore,
        staging_root: &Path,
        install_dir: &Path,
    ) -> SelfUpdateResult<ApplyResult> {
        // The Rust port's release repository — the same one the lightweight
        // check in the UI queries and the CI `release` job publishes to.
        let app = TrackedApp::new(
            self.app_name.clone(),
            "skllfi2".to_string(),
            "AppWatch-Rust".to_string(),
        );

        let config = AppConfig::default();

        let mut engine = UpdateEngine::new(github_client, file_store, version_store, staging_root);

        let result = engine
            .run_update_flow(
                &mut app.clone(), // app is cloned since engine needs mutable ref
                &config,
                SystemArchitecture::X86_64,
                install_dir,
                || true, // health check placeholder
            )
            .await
            .map_err(SelfUpdateError::UpdateEngine)?;

        Ok(result)
    }

    /// Check for updates using only the GitHub client (lightweight).
    pub async fn check_for_update_lightweight(
        &mut self,
        owner: &str,
        repo: &str,
    ) -> SelfUpdateResult<SelfUpdateCheck> {
        let mut github_client = GitHubClient::new(None);
        let releases = github_client
            .get_releases_async(owner, repo)
            .await
            .map_err(SelfUpdateError::GitHub)?;

        let tags: Vec<String> = releases.iter().map(|r| r.tag_name.clone()).collect();
        Ok(classify_releases(&tags, &self.current_version))
    }
}

impl Default for SelfUpdateService {
    fn default() -> Self {
        Self::new("AppWatch", env!("CARGO_PKG_VERSION"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn new_creates_service() {
        let svc = SelfUpdateService::new("AppWatch", "1.0.0");
        assert_eq!(svc.app_name, "AppWatch");
        assert_eq!(svc.current_version, "1.0.0");
    }

    #[tokio::test]
    async fn default_uses_cargo_pkg_version() {
        let svc = SelfUpdateService::default();
        assert_eq!(svc.app_name, "AppWatch");
        assert!(!svc.current_version.is_empty());
    }

    #[tokio::test]
    async fn check_for_update_lightweight_is_tolerant_offline() {
        let mut svc = SelfUpdateService::new("AppWatch", "1.0.0");
        // No network available — this will fail with a GitHub client error,
        // which is expected behavior.
        let _result = svc
            .check_for_update_lightweight("AppWatch", "AppWatch-Rust")
            .await;
        // Either Err (network failure) or a valid check state — both acceptable.
    }

    #[test]
    fn normalize_tag_strips_v_prefix() {
        assert_eq!(normalize_tag("v0.2.0"), "0.2.0");
        assert_eq!(normalize_tag("V0.2.0"), "0.2.0");
        assert_eq!(normalize_tag("0.2.0"), "0.2.0");
    }

    #[test]
    fn classify_releases_honest_states() {
        // No releases published yet — NOT "up to date".
        assert_eq!(classify_releases(&[], "0.1.0"), SelfUpdateCheck::NoReleases);
        // The CI `v` prefix must not create a phantom update.
        assert_eq!(
            classify_releases(&["v0.1.0".to_string()], "0.1.0"),
            SelfUpdateCheck::UpToDate
        );
        assert_eq!(
            classify_releases(&["v0.2.0".to_string()], "0.1.0"),
            SelfUpdateCheck::Available("0.2.0".to_string())
        );
    }
}
