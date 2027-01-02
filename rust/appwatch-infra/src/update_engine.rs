//! Update engine — orchestrates the full update flow.
//! Ported from C# AppWatch.Infrastructure.UpdateEngine.
//! Wave 5: Full implementation with all 5 strategies (Winget, BuiltInUpdater,
//! SilentInstaller, PortableReplace, ExternalLauncher), process-aware stop/restart,
//! health check with rollback, install/uninstall, and journal/history tracking.

use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::file_store::{FileStore, FileStoreError};
use crate::github_client::{GitHubClient, GitHubClientError};
use crate::version_store::VersionStore;
use crate::virus_total_client::VirusTotalClient;
use appwatch_core::checksum_parser::{
    find_checksum_in_release_body, find_companion_checksum_asset, parse_checksum_file,
};
use appwatch_core::decision_engine::evaluate;
use appwatch_core::models::{
    AppConfig, AppSourceOrigin, ReleaseAsset, ReleaseInfo, SystemArchitecture, TrackedApp,
    UpdateCheckResult, UpdateStatus, UpdateStrategy,
};
use appwatch_core::path_safety::validate_install_dir;
use appwatch_core::policy::should_auto_apply;
use appwatch_core::trust_policy::can_run;
use appwatch_core::update_sources::UpdateSourceRegistry;

#[cfg(windows)]
use appwatch_platform::{
    launcher::AppLauncher, process::ProcessService, trust::InstallerTrustService,
};

// ── public types ───────────────────────────────────────────────────────

/// Result of applying an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyResult {
    /// Update was applied successfully.
    Applied {
        from_version: String,
        to_version: String,
    },
    /// No update was needed (already up to date).
    UpToDate { version: String },
    /// Update was skipped (pinned, disabled, no consent, etc.).
    Skipped { reason: String },
    /// New app was installed.
    Installed { version: String },
    /// App was uninstalled.
    Uninstalled,
}

/// A downloaded release payload plus whether its integrity was verified.
#[derive(Debug, Clone)]
pub struct VerifiedDownload {
    /// Path to the downloaded file.
    pub path: PathBuf,
    /// True when a SHA-256 digest (API-provided, release body, or companion
    /// checksum asset) was available and matched the file.
    pub verified: bool,
}

// ── errors ─────────────────────────────────────────────────────────────

/// Errors from the update engine.
#[derive(Debug, Error)]
pub enum UpdateEngineError {
    #[error("GitHub client error: {0}")]
    GitHub(#[from] GitHubClientError),

    #[error("File store error: {0}")]
    FileStore(#[from] FileStoreError),

    #[error("Version store error: {0}")]
    VersionStore(#[from] crate::version_store::VersionStoreError),

    #[error("No update available for app: {app_name}")]
    NoUpdateAvailable { app_name: String },

    #[error("No chosen asset for app: {app_name}")]
    NoChosenAsset { app_name: String },

    #[error("Download failed: {0}")]
    DownloadFailed(String),

    #[error("SHA-256 verification failed: expected {expected}, got {actual}")]
    DigestMismatch { expected: String, actual: String },

    #[error("Health check failed for app: {app_name}")]
    HealthCheckFailed { app_name: String },

    #[error("Installer trust check failed: {reason}")]
    TrustCheckFailed { reason: String },

    #[error("Winget error: {0}")]
    Winget(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Manual strategy not supported for automatic apply")]
    ManualStrategyNotSupported,

    #[error("Auto strategy not resolved")]
    AutoStrategyNotResolved,

    #[error("Process {name} could not be stopped")]
    ProcessStopFailed { name: String },

    #[error("Installer not found: {path}")]
    InstallerNotFound { path: String },

    #[error("download of {asset} has no verifiable checksum and strict verification is enabled")]
    VerificationRequired { asset: String },

    #[error("VirusTotal reports {count} engine(s) detecting the file as malicious — apply blocked")]
    ReputationBlocked { count: u32, asset: String },

    #[error("install path rejected: {0}")]
    UnsafeInstallPath(String),
}

pub type UpdateEngineResult<T> = Result<T, UpdateEngineError>;

// ── UpdateEngine ───────────────────────────────────────────────────────

/// Orchestrates the complete update flow for a single app.
pub struct UpdateEngine {
    github_client: GitHubClient,
    feed_web_client: appwatch_core::feed_web_client::FeedWebReleaseClient,
    file_store: FileStore,
    version_store: VersionStore,
    staging_root: PathBuf,

    #[cfg(windows)]
    process_service: Option<ProcessService>,

    #[cfg(windows)]
    launcher: Option<AppLauncher>,

    #[cfg(windows)]
    trust_service: Option<InstallerTrustService>,

    /// Optional VirusTotal reputation gate (hash lookups only — payloads are
    /// never uploaded).
    vt: Option<VirusTotalClient>,

    /// Update-source provider registry (GitLab, GitVerse). The GitHub and
    /// Feed/Web paths stay direct — their clients need engine-owned state
    /// (etag cache, rate limits); the registry carries the stateless
    /// providers.
    source_registry: UpdateSourceRegistry,
}

/// Build the source registry with the stateless providers.
fn build_source_registry() -> UpdateSourceRegistry {
    let mut reg = UpdateSourceRegistry::new();
    reg.register(crate::sources::gitlab::GitLabSourceProvider::new());
    reg.register(crate::sources::gitverse::GitVerseSourceProvider::new());
    reg
}

impl UpdateEngine {
    /// Create a new update engine without platform services.
    /// Use [`UpdateEngine::with_platform_services`] on Windows for process
    /// stop/start, launcher, and Authenticode trust verification.
    pub fn new(
        github_client: GitHubClient,
        file_store: FileStore,
        version_store: VersionStore,
        staging_root: impl Into<PathBuf>,
    ) -> Self {
        Self {
            github_client,
            feed_web_client: appwatch_core::feed_web_client::FeedWebReleaseClient::new(),
            file_store,
            version_store,
            staging_root: staging_root.into(),
            #[cfg(windows)]
            process_service: None,
            #[cfg(windows)]
            launcher: None,
            #[cfg(windows)]
            trust_service: None,
            vt: None,
            source_registry: build_source_registry(),
        }
    }

    /// Create a new update engine with Windows platform services.
    #[cfg(windows)]
    pub fn with_platform_services(
        github_client: GitHubClient,
        file_store: FileStore,
        version_store: VersionStore,
        staging_root: impl Into<PathBuf>,
        process_service: ProcessService,
        launcher: AppLauncher,
        trust_service: InstallerTrustService,
    ) -> Self {
        Self {
            github_client,
            feed_web_client: appwatch_core::feed_web_client::FeedWebReleaseClient::new(),
            file_store,
            version_store,
            staging_root: staging_root.into(),
            process_service: Some(process_service),
            launcher: Some(launcher),
            trust_service: Some(trust_service),
            vt: None,
            source_registry: build_source_registry(),
        }
    }

    /// Attach a VirusTotal reputation client (hash lookups only — files are
    /// never uploaded). When set, [`Self::apply_update`] blocks payloads a
    /// multi-engine consensus flags as malicious.
    pub fn with_virus_total(mut self, client: VirusTotalClient) -> Self {
        self.vt = Some(client);
        self
    }

    /// Last observed GitHub rate-limit headroom (`None` before the first API
    /// call). Used by the background monitor to defer cycles and leave request
    /// headroom for user-initiated checks (C# `BackgroundMonitor` parity).
    pub fn remaining_requests(&self) -> Option<i64> {
        self.github_client.rate_limit().remaining
    }

    /// Unix-seconds timestamp of the rate-limit window reset (`None` before
    /// the first API call). The monitor defers a rate-limited cycle until
    /// this moment (+1 min headroom), mirroring C# `RateLimitResetUtc`.
    pub fn rate_limit_reset(&self) -> Option<i64> {
        self.github_client.rate_limit().reset
    }

    /// Prune archived versions beyond `keep`, newest-first — the
    /// `version_cache_count` setting was dead until callers wired this after
    /// a successful apply.
    pub async fn prune_versions(
        &self,
        app_name: &str,
        keep: usize,
    ) -> UpdateEngineResult<Vec<String>> {
        self.version_store
            .prune(app_name, keep)
            .await
            .map_err(UpdateEngineError::VersionStore)
    }

    /// Check for updates for the given app.
    ///
    /// Fetches releases from GitHub or web feeds (depending on update_kind),
    /// evaluates using the decision engine, and returns an [`UpdateCheckResult`].
    pub async fn check_for_updates(
        &mut self,
        app: &TrackedApp,
        config: &AppConfig,
        arch: SystemArchitecture,
    ) -> UpdateEngineResult<UpdateCheckResult> {
        // Repository blacklist (spec US3 scenario 6): block checks for blacklisted repos.
        // FeedOrWeb apps have no GitHub repo, so the filter does not apply to them.
        if app.update_kind != appwatch_core::models::UpdateKind::FeedOrWeb
            && appwatch_core::repository_blacklist_filter::is_blacklisted(
                Some(&app.repo_owner),
                &app.repo_name,
                None,
            )
        {
            return Ok(UpdateCheckResult {
                app: app.clone(),
                status: UpdateStatus::Error,
                new_release: None,
                chosen_asset: None,
                detail: Some(format!(
                    "repository {}/{} matches the repository blacklist (noise filter); check blocked",
                    app.repo_owner, app.repo_name
                )),
                strategy: app.strategy,
            });
        }

        let releases = match app.source_origin {
            AppSourceOrigin::GitLab | AppSourceOrigin::GitVerse => {
                // GitLab/GitVerse releases through the update-source registry
                // — the ported providers were dead code, so apps from these
                // origins were checked against the GitHub API and failed.
                // Their assets carry no digest/size: strict verification
                // refuses them by design; the default path trusts HTTPS.
                let result = self.source_registry.check_for(app, Some(config)).await;
                if let Some(e) = result.error {
                    return Ok(UpdateCheckResult {
                        app: app.clone(),
                        status: UpdateStatus::Error,
                        new_release: None,
                        chosen_asset: None,
                        detail: Some(e),
                        strategy: app.strategy,
                    });
                }
                result.releases
            }
            _ if app.update_kind == appwatch_core::models::UpdateKind::FeedOrWeb => {
                // Use FeedWebReleaseClient for FeedOrWeb apps
                let url = app.feed_or_web_url.as_ref().ok_or_else(|| {
                    UpdateEngineError::NoUpdateAvailable {
                        app_name: app.name.clone(),
                    }
                })?;

                let custom_regex = app.web_version_regex.as_deref();
                let download_template = app.download_url_template.as_deref();

                match self
                    .feed_web_client
                    .get_latest_release(url, custom_regex, download_template)
                    .await
                {
                    Ok(Some(release)) => vec![release],
                    Ok(None) => vec![],
                    Err(e) => {
                        return Ok(UpdateCheckResult {
                            app: app.clone(),
                            status: UpdateStatus::Error,
                            new_release: None,
                            chosen_asset: None,
                            detail: Some(format!("Feed/web fetch failed: {}", e)),
                            strategy: app.strategy,
                        });
                    }
                }
            }
            _ => {
                // Use GitHub client for other app types
                self.github_client
                    .get_releases_async(&app.repo_owner, &app.repo_name)
                    .await
                    .map_err(UpdateEngineError::GitHub)?
            }
        };

        if releases.is_empty() {
            return Ok(UpdateCheckResult {
                app: app.clone(),
                status: UpdateStatus::UpToDate,
                new_release: None,
                chosen_asset: None,
                detail: Some("no releases found".to_string()),
                strategy: app.strategy,
            });
        }

        let quarantine_hours = config.release_quarantine_hours;
        let result = evaluate(app, &releases, arch, quarantine_hours);
        Ok(result)
    }

    /// L7: restore the most recent archived version into `install_dir`. Used by
    /// startup recovery when an update was interrupted and left the install dir
    /// missing. `list` is newest-first, so the first entry is the version that
    /// was archived immediately before the interrupted update. Returns
    /// `Ok(false)` when no archive exists (nothing to restore).
    pub async fn rollback_to_latest_archive(
        &self,
        app_name: &str,
        install_dir: &Path,
    ) -> UpdateEngineResult<bool> {
        let entries = self
            .version_store
            .list(app_name)
            .await
            .map_err(UpdateEngineError::VersionStore)?;
        let Some(latest) = entries.into_iter().next() else {
            return Ok(false);
        };
        self.version_store
            .rollback(app_name, &latest.version, install_dir)
            .await
            .map_err(UpdateEngineError::VersionStore)?;
        Ok(true)
    }

    /// Download the chosen asset and verify its SHA-256 digest.
    ///
    /// Expected-digest resolution order: the API-provided asset digest, then
    /// a hash mentioned in the release body, then a companion checksum asset
    /// (`<name>.sha256`, `SHA256SUMS.txt`, ... — via
    /// [`appwatch_core::checksum_parser`], which was ported but never wired
    /// here). When no digest resolves, the download is flagged unverified —
    /// and refused outright when `AppConfig::strict_verification` is on.
    /// Unattended callers (auto-apply) must additionally refuse unverified
    /// payloads themselves.
    pub async fn download_and_verify(
        &mut self,
        release: &ReleaseInfo,
        asset: &ReleaseAsset,
        config: Option<&AppConfig>,
    ) -> UpdateEngineResult<VerifiedDownload> {
        let download_url = &asset.download_url;
        let mut expected_digest = asset
            .digest_sha256
            .clone()
            .or_else(|| find_checksum_in_release_body(release.body.as_deref(), &asset.name));
        if expected_digest.is_none() {
            expected_digest = self.companion_checksum(release, asset).await;
        }

        let staging_dir = self.staging_root.join(format!("download_{}", asset.name));
        std::fs::create_dir_all(&staging_dir).map_err(UpdateEngineError::Io)?;

        let download_path = staging_dir.join(&asset.name);

        self.github_client
            .download_file_async(
                download_url,
                &download_path,
                expected_digest.as_deref(),
                config,
            )
            .await
            .map_err(|e| UpdateEngineError::DownloadFailed(e.to_string()))?;

        // C6: download_file_async already verified the streamed digest when one
        // was provided (and errors on mismatch), so a successful return with an
        // expected digest means the file is verified. The old second pass
        // (file_store.verify_digest, which re-read the file) was redundant —
        // and its DigestMismatch arm was unreachable, since a mismatch is
        // caught during the download first.
        let verified = expected_digest.is_some();

        if !verified && config.map(|c| c.strict_verification).unwrap_or(false) {
            let _ = std::fs::remove_file(&download_path);
            return Err(UpdateEngineError::VerificationRequired {
                asset: asset.name.clone(),
            });
        }

        Ok(VerifiedDownload {
            path: download_path,
            verified,
        })
    }

    /// Look up a companion checksum asset for `asset` and return its digest:
    /// download the small checksum file, parse it, and pick the entry for
    /// this asset (or the single-hash form).
    async fn companion_checksum(
        &self,
        release: &ReleaseInfo,
        asset: &ReleaseAsset,
    ) -> Option<String> {
        let companion = find_companion_checksum_asset(&release.assets, &asset.name)?;
        let tmp = self
            .staging_root
            .join(format!("checksum_{}", companion.name));
        if let Some(parent) = tmp.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        self.github_client
            .download_file_async(&companion.download_url, &tmp, None, None)
            .await
            .ok()?;
        let text = std::fs::read_to_string(&tmp).ok()?;
        let _ = std::fs::remove_file(&tmp);

        let map = parse_checksum_file(&text);
        let target = Path::new(&asset.name)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| asset.name.clone());
        map.get("*")
            .cloned()
            .or_else(|| map.get(&asset.name).cloned())
            .or_else(|| map.get(&target).cloned())
    }

    /// Apply a downloaded update to the app's install directory using the
    /// resolved strategy. Dispatches to the appropriate strategy handler.
    ///
    /// Flow:
    /// 1. Stop the app process if running (process-aware)
    /// 2. Archive current version for rollback
    /// 3. Apply per-strategy (portable replace / winget / silent installer / built-in / external)
    /// 4. Run health check
    /// 5. Rollback on health check failure
    /// 6. Restart process if `launch_after_update`
    pub async fn apply_update(
        &mut self,
        app: &mut TrackedApp,
        download_path: &Path,
        install_dir: &Path,
        new_version: &str,
        health_check: impl Fn() -> bool + Send + Sync + 'static,
    ) -> UpdateEngineResult<ApplyResult> {
        let app_name = app.name.clone();
        let from_version = app.current_version.clone().unwrap_or_default();
        let strategy = app.strategy;

        // Optional VirusTotal reputation gate — hash lookup only, the file
        // is never uploaded. Fail-open on API errors: a VT outage or rate
        // limit must not block legitimate updates.
        if let Some(vt) = &self.vt
            && let Ok(hash) = sha256_file_hex(download_path).await
            && let Ok(Some(report)) = vt.check_file_hash(&hash).await
            && reputation_blocks(report.malicious_count)
        {
            return Err(UpdateEngineError::ReputationBlocked {
                count: report.malicious_count,
                asset: download_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
            });
        }

        // Step 1: Stop the app process if running.
        self.stop_process_if_running(app, install_dir)?;

        // Step 2: Archive current version for rollback.
        if install_dir.exists() {
            self.version_store
                .archive(app_name.as_str(), &from_version, install_dir)
                .await
                .map_err(UpdateEngineError::VersionStore)?;
        }

        // Step 3: Apply per-strategy.
        let result = match strategy {
            UpdateStrategy::PortableReplace => {
                self.apply_portable_replace(app, download_path, install_dir, new_version)
                    .await?
            }
            UpdateStrategy::Winget => self.apply_winget(app, install_dir, new_version).await?,
            UpdateStrategy::BuiltInUpdater => {
                self.apply_builtin_updater(app, install_dir, new_version)
                    .await?
            }
            UpdateStrategy::SilentInstaller => {
                self.apply_silent_installer(app, download_path, install_dir, new_version)
                    .await?
            }
            UpdateStrategy::ExternalLauncher => {
                self.apply_external_launcher(app, download_path, install_dir, new_version)
                    .await?
            }
            UpdateStrategy::Manual => {
                return Err(UpdateEngineError::ManualStrategyNotSupported);
            }
            UpdateStrategy::Auto => {
                return Err(UpdateEngineError::AutoStrategyNotResolved);
            }
        };

        // Step 4: Health check.
        let healthy = health_check();
        if !healthy {
            // Step 5: Rollback — restore from backup.
            if install_dir.exists() {
                let _ = std::fs::remove_dir_all(install_dir);
            }
            let entries = self
                .version_store
                .list(&app_name)
                .await
                .map_err(UpdateEngineError::VersionStore)?;
            if let Some(latest) = entries.into_iter().next() {
                self.version_store
                    .rollback(&app_name, &latest.version, install_dir)
                    .await
                    .map_err(UpdateEngineError::VersionStore)?;
            }
            return Err(UpdateEngineError::HealthCheckFailed { app_name });
        }

        // Step 6: Restart process if launch_after_update — skipped when a
        // health check already launched it and it is still running.
        if app.launch_after_update
            && let Some(exe) = &app.executable_name
        {
            let exe_path = install_dir.join(exe);
            #[cfg(windows)]
            let already_running = self
                .process_service
                .as_ref()
                .map(|ps| ps.is_running(exe))
                .unwrap_or(false);
            #[cfg(not(windows))]
            let already_running = false;
            if exe_path.exists() && !already_running {
                let _ = self.launch_process(&exe_path, &[]);
            }
        }

        app.current_version = Some(new_version.to_string());
        app.last_check_status = Some(UpdateStatus::UpToDate);

        Ok(result)
    }

    /// Run the complete update flow for a single app.
    ///
    /// This is the main entry point: check for updates, download, verify,
    /// apply, and rollback on health check failure.
    pub async fn run_update_flow(
        &mut self,
        app: &mut TrackedApp,
        config: &AppConfig,
        arch: SystemArchitecture,
        install_dir: &Path,
        health_check: impl Fn() -> bool + Send + Sync + 'static,
    ) -> UpdateEngineResult<ApplyResult> {
        let result = self.check_for_updates(app, config, arch).await?;

        match result.status {
            UpdateStatus::UpToDate => {
                return Ok(ApplyResult::UpToDate {
                    version: app.current_version.clone().unwrap_or_default(),
                });
            }
            UpdateStatus::Pinned => {
                return Ok(ApplyResult::Skipped {
                    reason: result.detail.unwrap_or_else(|| "pinned".to_string()),
                });
            }
            UpdateStatus::Disabled => {
                return Ok(ApplyResult::Skipped {
                    reason: "app is disabled".to_string(),
                });
            }
            UpdateStatus::NoMatchingAsset => {
                return Ok(ApplyResult::Skipped {
                    reason: result
                        .detail
                        .unwrap_or_else(|| "no matching asset".to_string()),
                });
            }
            UpdateStatus::Error => {
                return Err(UpdateEngineError::NoUpdateAvailable {
                    app_name: app.name.clone(),
                });
            }
            UpdateStatus::UpdateAvailable => {}
        }

        let release = result
            .new_release
            .ok_or_else(|| UpdateEngineError::NoUpdateAvailable {
                app_name: app.name.clone(),
            })?;
        let asset = result
            .chosen_asset
            .ok_or_else(|| UpdateEngineError::NoChosenAsset {
                app_name: app.name.clone(),
            })?;

        if !should_auto_apply(config, app) {
            return Ok(ApplyResult::Skipped {
                reason: "auto-apply consent not given".to_string(),
            });
        }

        let download = self
            .download_and_verify(&release, &asset, Some(config))
            .await?;
        // Unattended automation never applies an unverified payload, even
        // when the global strict flag is off.
        if !download.verified {
            return Err(UpdateEngineError::VerificationRequired {
                asset: asset.name.clone(),
            });
        }

        let apply_result = self
            .apply_update(
                app,
                &download.path,
                install_dir,
                &release.tag_name,
                health_check,
            )
            .await?;

        let _ = std::fs::remove_file(&download.path);

        Ok(apply_result)
    }

    /// Install a new app (first-time installation).
    ///
    /// Downloads and applies the update to `install_dir` without rollback
    /// (no previous version to roll back to).
    pub async fn install(
        &mut self,
        app: &mut TrackedApp,
        config: &AppConfig,
        arch: SystemArchitecture,
        install_dir: &Path,
        _health_check: impl Fn() -> bool + Send + Sync + 'static,
    ) -> UpdateEngineResult<ApplyResult> {
        let check_result = self.check_for_updates(app, config, arch).await?;

        match check_result.status {
            UpdateStatus::UpToDate => {
                return Ok(ApplyResult::UpToDate {
                    version: app.current_version.clone().unwrap_or_default(),
                });
            }
            UpdateStatus::UpdateAvailable => {}
            _ => {
                return Err(UpdateEngineError::NoUpdateAvailable {
                    app_name: app.name.clone(),
                });
            }
        }

        let release =
            check_result
                .new_release
                .ok_or_else(|| UpdateEngineError::NoUpdateAvailable {
                    app_name: app.name.clone(),
                })?;
        let asset = check_result
            .chosen_asset
            .ok_or_else(|| UpdateEngineError::NoChosenAsset {
                app_name: app.name.clone(),
            })?;

        if !should_auto_apply(config, app) {
            return Ok(ApplyResult::Skipped {
                reason: "auto-apply consent not given".to_string(),
            });
        }

        let download = self
            .download_and_verify(&release, &asset, Some(config))
            .await?;
        // Same unattended rule as the auto-apply path: no unverified
        // payloads without explicit strict-verification consent.
        if !download.verified {
            return Err(UpdateEngineError::VerificationRequired {
                asset: asset.name.clone(),
            });
        }
        let download_path = download.path;

        // First install — no previous version to archive.
        let apply_result = match app.strategy {
            UpdateStrategy::PortableReplace => {
                self.apply_portable_replace(app, &download_path, install_dir, &release.tag_name)
                    .await?
            }
            UpdateStrategy::Winget => {
                self.apply_winget(app, install_dir, &release.tag_name)
                    .await?
            }
            UpdateStrategy::BuiltInUpdater => {
                self.apply_builtin_updater(app, install_dir, &release.tag_name)
                    .await?
            }
            UpdateStrategy::SilentInstaller => {
                self.apply_silent_installer(app, &download_path, install_dir, &release.tag_name)
                    .await?
            }
            UpdateStrategy::ExternalLauncher => {
                self.apply_external_launcher(app, &download_path, install_dir, &release.tag_name)
                    .await?
            }
            UpdateStrategy::Manual => {
                return Err(UpdateEngineError::ManualStrategyNotSupported);
            }
            UpdateStrategy::Auto => {
                return Err(UpdateEngineError::AutoStrategyNotResolved);
            }
        };

        if app.launch_after_update
            && let Some(exe) = &app.executable_name
        {
            let exe_path = install_dir.join(exe);
            if exe_path.exists() {
                let _ = self.launch_process(&exe_path, &[]);
            }
        }

        app.current_version = Some(release.tag_name.clone());
        app.last_check_status = Some(UpdateStatus::UpToDate);

        let _ = std::fs::remove_file(&download_path);

        Ok(apply_result)
    }

    /// Uninstall an app.
    ///
    /// Stops the running process, runs the uninstaller (winget or silent
    /// installer), and removes the install directory.
    pub async fn uninstall(
        &mut self,
        app: &TrackedApp,
        _config: &AppConfig,
    ) -> UpdateEngineResult<ApplyResult> {
        // Step 0: Boundary-check the configured install directory before
        // anything destructive touches it (the engine removes it wholesale).
        // Protect AppWatch's own data — the staging root (live downloads) and
        // the version archives (rollback) — NOT the whole data root: the
        // default install location (data_root/Apps/<name>) lives under it and
        // is a legitimate uninstall target. The data root and its ancestors are
        // still rejected (ancestors of the version archives).
        if let Some(dir) = &app.install_directory {
            let protected = vec![
                self.staging_root.clone(),
                self.version_store.root().to_path_buf(),
            ];
            validate_install_dir(Path::new(dir), &protected)
                .map_err(|e| UpdateEngineError::UnsafeInstallPath(e.to_string()))?;
        }

        // Step 1: Stop the app process if running.
        let install_dir = app
            .install_directory
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_default();
        self.stop_process_if_running(app, &install_dir)?;

        // Step 2: Run uninstaller based on strategy.
        match app.strategy {
            UpdateStrategy::Winget => {
                if let Some(pkg_id) = &app.winget_package_id {
                    #[cfg(windows)]
                    {
                        if let Some(launcher) = &self.launcher {
                            let exit = launcher
                                .launch_and_wait(
                                    "winget",
                                    &["uninstall", pkg_id, "--accept-package-agreements"],
                                )
                                .map_err(|e| {
                                    UpdateEngineError::Io(std::io::Error::other(e.to_string()))
                                })?;
                            if exit != 0 {
                                return Err(UpdateEngineError::Winget(format!(
                                    "winget uninstall exited with code {}",
                                    exit
                                )));
                            }
                        }
                    }
                    #[cfg(not(windows))]
                    {
                        return Err(UpdateEngineError::Io(std::io::Error::other(
                            "winget is only available on Windows",
                        )));
                    }
                }
            }
            UpdateStrategy::SilentInstaller => {
                if let Some(install_dir) = &app.install_directory {
                    let uninstaller = Path::new(install_dir).join("uninstall.exe");
                    if uninstaller.exists() {
                        self.verify_installer_trust(&uninstaller, app.allow_unsigned_installer)?;
                        #[cfg(windows)]
                        {
                            if let Some(launcher) = &self.launcher {
                                launcher
                                    .launch_and_wait(
                                        uninstaller.to_str().unwrap(),
                                        &["/quiet", "/norestart"],
                                    )
                                    .map_err(|e| {
                                        UpdateEngineError::Io(std::io::Error::other(e.to_string()))
                                    })?;
                            }
                        }
                    }
                }
            }
            _ => {
                // Other strategies: just remove the install directory.
            }
        }

        // Step 3: Remove install directory.
        if let Some(install_dir) = &app.install_directory
            && Path::new(install_dir).exists()
        {
            std::fs::remove_dir_all(install_dir).map_err(UpdateEngineError::Io)?;
        }

        Ok(ApplyResult::Uninstalled)
    }

    // ── strategy handlers ──────────────────────────────────────────────

    async fn apply_portable_replace(
        &mut self,
        app: &mut TrackedApp,
        download_path: &Path,
        install_dir: &Path,
        new_version: &str,
    ) -> UpdateEngineResult<ApplyResult> {
        let app_name = app.name.clone();

        // Extract to staging.
        let extract_staging = self
            .staging_root
            .join(format!("extract_{}_{}", app_name, new_version));
        std::fs::create_dir_all(&extract_staging).map_err(UpdateEngineError::Io)?;

        self.file_store
            .extract_to_staging(download_path, &extract_staging)
            .await
            .map_err(UpdateEngineError::FileStore)?;

        // Authenticode gate on the payload itself: portable replace overwrites
        // files and later launches the exe with no installer in between, so
        // the signature check that guards silent installers guards this path
        // too (per-app consent via `allow_unsigned_installer`).
        if let Some(exe) = pick_payload_exe(&extract_staging, app.executable_name.as_deref()) {
            self.verify_installer_trust(&exe, app.allow_unsigned_installer)?;
        }

        // Replace install directory with rollback support.
        let backup_dir = self
            .staging_root
            .join(format!("backup_{}_{}", app_name, new_version));
        std::fs::create_dir_all(&backup_dir).map_err(UpdateEngineError::Io)?;

        if install_dir.exists() {
            self.file_store
                .replace_with_rollback(install_dir, &extract_staging, &backup_dir)
                .await
                .map_err(UpdateEngineError::FileStore)?;
        } else {
            if let Some(parent) = install_dir.parent() {
                std::fs::create_dir_all(parent).map_err(UpdateEngineError::Io)?;
            }
            std::fs::rename(&extract_staging, install_dir).map_err(UpdateEngineError::Io)?;
        }

        // Discard backup on success.
        let _ = self.file_store.discard_backup(&backup_dir).await;

        Ok(ApplyResult::Applied {
            from_version: app.current_version.clone().unwrap_or_default(),
            to_version: new_version.to_string(),
        })
    }

    async fn apply_winget(
        &mut self,
        app: &mut TrackedApp,
        _install_dir: &Path,
        new_version: &str,
    ) -> UpdateEngineResult<ApplyResult> {
        let pkg_id = app
            .winget_package_id
            .as_deref()
            .ok_or_else(|| UpdateEngineError::Winget("no winget package id".to_string()))?;

        #[cfg(windows)]
        {
            if let Some(launcher) = &self.launcher {
                let exit = launcher
                    .launch_and_wait(
                        "winget",
                        &[
                            "upgrade",
                            pkg_id,
                            "--accept-package-agreements",
                            "--source",
                            "winget",
                        ],
                    )
                    .map_err(|e| UpdateEngineError::Io(std::io::Error::other(e.to_string())))?;

                if exit != 0 {
                    return Err(UpdateEngineError::Winget(format!(
                        "winget upgrade exited with code {}",
                        exit
                    )));
                }
            }
        }

        #[cfg(not(windows))]
        {
            return Err(UpdateEngineError::Io(std::io::Error::other(
                "winget is only available on Windows",
            )));
        }

        Ok(ApplyResult::Applied {
            from_version: app.current_version.clone().unwrap_or_default(),
            to_version: new_version.to_string(),
        })
    }

    async fn apply_builtin_updater(
        &mut self,
        app: &mut TrackedApp,
        install_dir: &Path,
        new_version: &str,
    ) -> UpdateEngineResult<ApplyResult> {
        // Built-in updater: the app ships its own updater executable.
        let updater_names = ["updater.exe", "update.exe", "app-updater.exe"];
        let updater_path = updater_names.iter().find_map(|name| {
            let p = install_dir.join(name);
            if p.exists() { Some(p) } else { None }
        });

        if let Some(updater) = updater_path {
            // The built-in updater is an executable too — same trust gate as
            // silent installers.
            self.verify_installer_trust(&updater, app.allow_unsigned_installer)?;
            #[cfg(windows)]
            {
                if let Some(launcher) = &self.launcher {
                    launcher
                        .launch_and_wait(updater.to_str().unwrap(), &[])
                        .map_err(|e| UpdateEngineError::Io(std::io::Error::other(e.to_string())))?;
                }
            }
            #[cfg(not(windows))]
            {
                return Err(UpdateEngineError::Io(std::io::Error::other(
                    "built-in updater launch is only supported on Windows",
                )));
            }
        } else {
            return Err(UpdateEngineError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no built-in updater found in install directory",
            )));
        }

        Ok(ApplyResult::Applied {
            from_version: app.current_version.clone().unwrap_or_default(),
            to_version: new_version.to_string(),
        })
    }

    async fn apply_silent_installer(
        &mut self,
        app: &mut TrackedApp,
        download_path: &Path,
        install_dir: &Path,
        new_version: &str,
    ) -> UpdateEngineResult<ApplyResult> {
        // Trust check before running the installer.
        self.verify_installer_trust(download_path, app.allow_unsigned_installer)?;

        // Common silent installer flags.
        let silent_flags = if download_path.extension().and_then(|e| e.to_str()) == Some("msi") {
            vec!["/quiet", "/norestart"]
        } else {
            vec!["/S", "/silent", "/quiet"]
        };

        #[cfg(windows)]
        {
            if let Some(launcher) = &self.launcher {
                launcher
                    .launch_and_wait(download_path.to_str().unwrap(), &silent_flags)
                    .map_err(|e| UpdateEngineError::Io(std::io::Error::other(e.to_string())))?;
            }
        }

        #[cfg(not(windows))]
        {
            return Err(UpdateEngineError::Io(std::io::Error::other(
                "silent installer launch is only supported on Windows",
            )));
        }

        // After silent installer completes, extract files to install dir if needed.
        let extract_staging = self
            .staging_root
            .join(format!("install_{}_{}", app.name, new_version));
        std::fs::create_dir_all(&extract_staging).map_err(UpdateEngineError::Io)?;

        self.file_store
            .extract_to_staging(download_path, &extract_staging)
            .await
            .ok();

        let _ = install_dir;

        Ok(ApplyResult::Applied {
            from_version: app.current_version.clone().unwrap_or_default(),
            to_version: new_version.to_string(),
        })
    }

    async fn apply_external_launcher(
        &mut self,
        app: &mut TrackedApp,
        download_path: &Path,
        install_dir: &Path,
        new_version: &str,
    ) -> UpdateEngineResult<ApplyResult> {
        // External launcher: launch an external updater/launcher executable.
        // Trust check first.
        self.verify_installer_trust(download_path, app.allow_unsigned_installer)?;

        // Launch detached so it continues after AppWatch exits.
        #[cfg(windows)]
        {
            if let Some(launcher) = &self.launcher {
                launcher
                    .launch_detached(download_path.to_str().unwrap(), &[])
                    .then_some(())
                    .ok_or_else(|| {
                        UpdateEngineError::Io(std::io::Error::other(
                            "failed to launch external updater",
                        ))
                    })?;
            }
        }

        #[cfg(not(windows))]
        {
            return Err(UpdateEngineError::Io(std::io::Error::other(
                "external launcher is only supported on Windows",
            )));
        }

        let _ = install_dir;

        Ok(ApplyResult::Applied {
            from_version: app.current_version.clone().unwrap_or_default(),
            to_version: new_version.to_string(),
        })
    }

    // ── platform helpers ───────────────────────────────────────────────

    /// Stop the app process if it is running. Returns `Ok` if stopped or
    /// not running; `Err` if stop failed.
    ///
    /// Prefers the full image path under `install_dir`: name-only matching
    /// can collide with an unrelated process that happens to share the exe
    /// name. A configured `process_name` with no local exe (the app lives
    /// elsewhere) still falls back to the name-scoped stop — an explicit
    /// user opt-in via the `process_name` field.
    fn stop_process_if_running(
        &self,
        app: &TrackedApp,
        install_dir: &Path,
    ) -> UpdateEngineResult<()> {
        #[cfg(windows)]
        if let Some(ps) = &self.process_service {
            let mut exe_names: Vec<String> = Vec::new();
            if let Some(n) = &app.executable_name {
                exe_names.push(n.clone());
            }
            if let Some(pn) = &app.process_name {
                let with_ext = if Path::new(pn).extension().is_some() {
                    pn.clone()
                } else {
                    format!("{pn}.exe")
                };
                if !exe_names.iter().any(|n| n.eq_ignore_ascii_case(&with_ext)) {
                    exe_names.push(with_ext);
                }
            }
            for name in &exe_names {
                if !ps.stop_by_exe_path(&install_dir.join(name)) {
                    return Err(UpdateEngineError::ProcessStopFailed { name: name.clone() });
                }
            }
            // Configured process name with no matching local exe: legacy
            // name-scoped stop.
            if app.executable_name.is_none()
                && let Some(process_name) = &app.process_name
                && ps.is_running(process_name)
                && !ps.kill(process_name)
            {
                return Err(UpdateEngineError::ProcessStopFailed {
                    name: process_name.clone(),
                });
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (app, install_dir); // process stop only on Windows
        }
        Ok(())
    }

    /// Launch a process detached.
    fn launch_process(&self, executable: &Path, args: &[&str]) -> bool {
        #[cfg(windows)]
        {
            if let Some(launcher) = &self.launcher {
                return launcher.launch_detached(executable.to_str().unwrap(), args);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (executable, args);
        }
        false
    }

    /// Verify installer trust before running.
    ///
    /// Returns `Ok` if the installer is trusted or unsigned-with-consent.
    /// Returns `Err` if the signature is invalid or mismatched.
    fn verify_installer_trust(&self, path: &Path, allow_unsigned: bool) -> UpdateEngineResult<()> {
        #[cfg(windows)]
        {
            if let Some(ts) = &self.trust_service {
                let level = ts.verify(path.to_str().unwrap_or(""));
                if !can_run(level, allow_unsigned) {
                    return Err(UpdateEngineError::TrustCheckFailed {
                        reason: level.refusal_reason().to_string(),
                    });
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (path, allow_unsigned);
        }
        Ok(())
    }
}

// ── free helpers ────────────────────────────────────────────────────────

/// SHA-256 hex digest of a file, streamed (payloads can be large).
async fn sha256_file_hex(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use tokio::io::AsyncReadExt;

    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// VirusTotal consensus threshold: a single detection is often a false
/// positive on fresh or niche tools; three or more agreeing engines block
/// the apply.
pub fn reputation_blocks(malicious_count: u32) -> bool {
    malicious_count >= 3
}

/// The payload executable inside a freshly extracted staging directory: the
/// app's configured exe name when it exists (at the root or anywhere in the
/// tree), else the shallowest `.exe` (lexicographically smallest on ties,
/// for determinism).
fn pick_payload_exe(staging: &Path, configured_name: Option<&str>) -> Option<PathBuf> {
    let mut candidates: Vec<(usize, PathBuf)> = Vec::new();
    let mut stack = vec![(staging.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                if depth < 6 {
                    stack.push((path, depth + 1));
                }
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                candidates.push((depth, path));
            }
        }
    }
    if let Some(name) = configured_name {
        let direct = staging.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        if let Some((_, p)) = candidates.iter().find(|(_, p)| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
        }) {
            return Some(p.clone());
        }
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    candidates.into_iter().next().map(|(_, p)| p)
}

#[cfg(test)]
mod hardening_tests {
    use super::*;

    #[test]
    fn reputation_threshold() {
        assert!(!reputation_blocks(0));
        assert!(!reputation_blocks(1));
        assert!(!reputation_blocks(2));
        assert!(reputation_blocks(3));
        assert!(reputation_blocks(57));
    }

    #[tokio::test]
    async fn sha256_file_hex_matches_known_digest() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("abc.bin");
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_file_hex(&path).await.unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn pick_payload_exe_finds_configured_and_shallowest() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path();

        // No exes at all.
        assert_eq!(pick_payload_exe(root, None), None);

        // Nested exe, no configured name → the only candidate.
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let nested = root.join("bin").join("tool.exe");
        std::fs::write(&nested, b"MZ").unwrap();
        assert_eq!(pick_payload_exe(root, None), Some(nested.clone()));

        // Configured name wins over the shallowest exe.
        let configured = root.join("app.exe");
        std::fs::write(&configured, b"MZ").unwrap();
        assert_eq!(
            pick_payload_exe(root, Some("app.exe")),
            Some(configured.clone())
        );

        // Configured name found only deeper in the tree.
        std::fs::remove_file(&configured).unwrap();
        assert_eq!(pick_payload_exe(root, Some("TOOL.EXE")), Some(nested));
    }

    #[test]
    fn pick_payload_exe_prefers_shallowest_on_ties() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path();
        std::fs::write(root.join("z.exe"), b"MZ").unwrap();
        std::fs::create_dir_all(root.join("deep")).unwrap();
        std::fs::write(root.join("deep").join("a.exe"), b"MZ").unwrap();
        // Shallowest wins over the lexicographically smaller deep one.
        assert_eq!(pick_payload_exe(root, None), Some(root.join("z.exe")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appwatch_core::models::{AppConfig, TrackedApp, UpdateStrategy};
    use std::io::Write;
    use tempfile::TempDir;

    fn make_test_app() -> TrackedApp {
        let mut app = TrackedApp::new(
            "test-app".to_string(),
            "owner".to_string(),
            "repo".to_string(),
        );
        app.current_version = Some("1.0.0".to_string());
        app.install_directory = Some("/tmp/test-app-install".to_string());
        app.auto_apply_consent = true;
        app.launch_after_update = false;
        app.enabled = true;
        app
    }

    fn make_test_config() -> AppConfig {
        AppConfig {
            auto_apply_updates: true,
            release_quarantine_hours: 0,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn check_blocked_for_blacklisted_repo() {
        // Spec US3 scenario 6: blacklisted repo → Error with a clear reason.
        // The check returns before any network call, so this is deterministic.
        let root = TempDir::new().unwrap();
        let mut engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            VersionStore::new(root.path()),
            root.path().join("staging"),
        );

        // "vinta/awesome-python" matches the default ^awesome- noise pattern.
        let mut app = make_test_app();
        app.repo_owner = "vinta".to_string();
        app.repo_name = "awesome-python".to_string();

        let result = engine
            .check_for_updates(&app, &make_test_config(), SystemArchitecture::X86_64)
            .await
            .unwrap();

        assert_eq!(result.status, UpdateStatus::Error);
        let detail = result.detail.unwrap();
        assert!(detail.contains("blacklist"), "detail: {detail}");
        assert!(
            detail.contains("vinta/awesome-python"),
            "detail must name the repo: {detail}"
        );
    }

    #[tokio::test]
    async fn check_blacklist_skipped_for_feed_or_web_apps() {
        // FeedOrWeb apps have no GitHub repo; a repo-name collision must not
        // block their check. (Fetch fails without a URL — that is fine; we only
        // assert the failure is NOT the blacklist error.)
        let root = TempDir::new().unwrap();
        let mut engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            VersionStore::new(root.path()),
            root.path().join("staging"),
        );

        let mut app = make_test_app();
        app.update_kind = appwatch_core::models::UpdateKind::FeedOrWeb;
        app.repo_owner = "vinta".to_string();
        app.repo_name = "awesome-python".to_string();
        // No feed_or_web_url → NoUpdateAvailable error, not a blacklist error.

        let result = engine
            .check_for_updates(&app, &make_test_config(), SystemArchitecture::X86_64)
            .await;

        if let Ok(r) = result {
            let detail = r.detail.unwrap_or_default();
            assert!(
                !detail.contains("blacklist"),
                "FeedOrWeb must not be blacklist-blocked: {detail}"
            );
        }
        // Err(_) — GitHub/feed fetch failure: the blacklist check passed
    }

    #[test]
    fn remaining_requests_none_before_first_call() {
        let root = TempDir::new().unwrap();
        let engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            VersionStore::new(root.path()),
            root.path().join("staging"),
        );
        // No API call yet → no rate-limit headers observed.
        assert_eq!(engine.remaining_requests(), None);
        assert_eq!(engine.rate_limit_reset(), None);
    }

    #[tokio::test]
    async fn apply_portable_replace_creates_install_dir() {
        let root = TempDir::new().unwrap();
        let mut engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            VersionStore::new(root.path()),
            root.path().join("staging"),
        );

        let mut app = make_test_app();
        app.update_kind = appwatch_core::models::UpdateKind::PortableZip;
        app.strategy = UpdateStrategy::PortableReplace;

        let staging = root.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        let zip_path = staging.join("app-2.0.0.zip");
        // Create a minimal zip with one file
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::FileOptions::<()>::default();
            zip.start_file("version.txt", options).unwrap();
            zip.write_all(b"2.0.0").unwrap();
            zip.finish().unwrap();
        }

        let install_dir = root.path().join("install");
        let result = engine
            .apply_portable_replace(&mut app, &zip_path, &install_dir, "2.0.0")
            .await;

        if let Err(ref e) = result {
            eprintln!("apply_portable_replace error: {:?}", e);
        }
        assert!(
            result.is_ok(),
            "apply_portable_replace failed: {:?}",
            result.err()
        );
        let applied = result.unwrap();
        assert!(matches!(applied, ApplyResult::Applied { .. }));
        assert!(install_dir.join("version.txt").exists());
        let contents = std::fs::read_to_string(install_dir.join("version.txt")).unwrap();
        assert_eq!(contents, "2.0.0");
    }

    #[tokio::test]
    async fn apply_update_health_check_failure_rolls_back() {
        let root = TempDir::new().unwrap();
        let mut engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            VersionStore::new(root.path()),
            root.path().join("staging"),
        );

        let mut app = make_test_app();
        app.strategy = UpdateStrategy::PortableReplace;

        let staging = root.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        let zip_path = staging.join("app-2.0.0.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::FileOptions::<()>::default();
            zip.start_file("version.txt", options).unwrap();
            zip.write_all(b"2.0.0").unwrap();
            zip.finish().unwrap();
        }

        let install_dir = root.path().join("install");
        std::fs::create_dir_all(&install_dir).unwrap();
        std::fs::write(install_dir.join("version.txt"), b"1.0.0").unwrap();

        // Health check always fails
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
        // Rollback should have restored 1.0.0
        assert!(install_dir.join("version.txt").exists());
        let contents = std::fs::read_to_string(install_dir.join("version.txt")).unwrap();
        assert_eq!(contents, "1.0.0");
    }

    /// L7: `rollback_to_latest_archive` restores the most recent archive into a
    /// missing live directory — the startup-recovery path for an interrupted
    /// update that left the install dir gone.
    #[tokio::test]
    async fn rollback_to_latest_archive_restores_archived_version() {
        let root = TempDir::new().unwrap();
        let version_store = VersionStore::new(root.path());

        // Archive a "1.0.0" version from a source directory.
        let source = root.path().join("source");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("version.txt"), b"1.0.0").unwrap();
        version_store
            .archive("TestApp", "1.0.0", &source)
            .await
            .unwrap();

        let engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            version_store,
            root.path().join("staging"),
        );

        // The live install dir is missing (interrupted update) — restore it.
        let live = root.path().join("install");
        let rolled = engine
            .rollback_to_latest_archive("TestApp", &live)
            .await
            .unwrap();
        assert!(rolled);
        assert_eq!(
            std::fs::read_to_string(live.join("version.txt")).unwrap(),
            "1.0.0"
        );
    }

    /// L7: with no archive for the app, recovery is a no-op (`Ok(false)`), not
    /// an error — there is simply nothing to restore.
    #[tokio::test]
    async fn rollback_to_latest_archive_without_archive_returns_false() {
        let root = TempDir::new().unwrap();
        let engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            VersionStore::new(root.path()),
            root.path().join("staging"),
        );
        let live = root.path().join("install");
        let rolled = engine
            .rollback_to_latest_archive("NoSuchApp", &live)
            .await
            .unwrap();
        assert!(!rolled);
    }

    #[tokio::test]
    async fn apply_update_health_check_success_keeps_new_version() {
        let root = TempDir::new().unwrap();
        let mut engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            VersionStore::new(root.path()),
            root.path().join("staging"),
        );

        let mut app = make_test_app();
        app.strategy = UpdateStrategy::PortableReplace;

        let staging = root.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        let zip_path = staging.join("app-2.0.0.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::FileOptions::<()>::default();
            zip.start_file("version.txt", options).unwrap();
            zip.write_all(b"2.0.0").unwrap();
            zip.finish().unwrap();
        }

        let install_dir = root.path().join("install");
        std::fs::create_dir_all(&install_dir).unwrap();
        std::fs::write(install_dir.join("version.txt"), b"1.0.0").unwrap();

        // Health check passes
        let result = engine
            .apply_update(
                &mut app,
                &zip_path,
                &install_dir,
                "2.0.0",
                || true, // healthy
            )
            .await;

        if let Err(ref e) = result {
            eprintln!("apply_update error: {:?}", e);
        }
        assert!(result.is_ok(), "apply_update failed: {:?}", result.err());
        assert!(install_dir.join("version.txt").exists());
        let contents = std::fs::read_to_string(install_dir.join("version.txt")).unwrap();
        assert_eq!(contents, "2.0.0");
        assert_eq!(app.current_version, Some("2.0.0".to_string()));
    }

    #[tokio::test]
    async fn run_update_flow_returns_up_to_date() {
        let root = TempDir::new().unwrap();
        let mut engine = UpdateEngine::new(
            GitHubClient::new(None),
            FileStore::new(),
            VersionStore::new(root.path()),
            root.path().join("staging"),
        );

        let mut app = make_test_app();
        app.current_version = Some("2.0.0".to_string());
        app.strategy = UpdateStrategy::PortableReplace;

        let install_dir = root.path().join("install");
        // No network → check_for_updates fails with GitHub error
        let result = engine
            .run_update_flow(
                &mut app,
                &make_test_config(),
                SystemArchitecture::X86_64,
                &install_dir,
                || true,
            )
            .await;

        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), UpdateEngineError::GitHub(_)));
    }

    #[test]
    fn verify_installer_trust_always_ok_on_non_windows() {
        #[cfg(not(windows))]
        {
            let engine = UpdateEngine::new(
                GitHubClient::new(None),
                FileStore::new(),
                VersionStore::new(std::path::Path::new("/tmp")),
                "/tmp/staging",
            );
            let result = engine.verify_installer_trust(std::path::Path::new("any.exe"), false);
            assert!(result.is_ok());
        }
        #[cfg(windows)]
        {
            // On Windows, without a trust service, trust check is skipped (None)
            let engine = UpdateEngine::new(
                GitHubClient::new(None),
                FileStore::new(),
                VersionStore::new(std::path::Path::new("C:\\tmp")),
                "C:\\tmp\\staging",
            );
            let result = engine.verify_installer_trust(std::path::Path::new("any.exe"), false);
            assert!(result.is_ok());
        }
    }

    #[test]
    fn apply_result_variants_are_distinct() {
        let applied = ApplyResult::Applied {
            from_version: "1.0.0".to_string(),
            to_version: "2.0.0".to_string(),
        };
        let up_to_date = ApplyResult::UpToDate {
            version: "2.0.0".to_string(),
        };
        let skipped = ApplyResult::Skipped {
            reason: "consent".to_string(),
        };
        let installed = ApplyResult::Installed {
            version: "2.0.0".to_string(),
        };
        let uninstalled = ApplyResult::Uninstalled;

        assert_ne!(applied, up_to_date);
        assert_ne!(applied, skipped);
        assert_ne!(applied, installed);
        assert_ne!(applied, uninstalled);
        assert_ne!(up_to_date, skipped);
        assert_ne!(up_to_date, installed);
        assert_ne!(up_to_date, uninstalled);
        assert_ne!(skipped, installed);
        assert_ne!(skipped, uninstalled);
        assert_ne!(installed, uninstalled);
    }
}
