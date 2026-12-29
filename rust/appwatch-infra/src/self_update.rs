//! Self-update service — checks for and applies updates to AppWatch itself.
//!
//! The apply path follows Zapret GUI's `ProgramUpdater` pattern (same author,
//! same rune stack), chosen by how the running copy was installed:
//!
//! - **Owned install** (a `rune-update` `install.json` receipt beside the exe):
//!   download the `*setup*.exe` release asset, verify its SHA-256 (when GitHub
//!   provides the digest), and hand off to the installer's own
//!   `--install-windows --quiet` path — it closes this process, stages the
//!   swap into the install root, refreshes the receipt and relaunches.
//! - **Dev/build-tree copy**: download the bare executable asset, verify it,
//!   and rename-swap it in place. Windows allows renaming a running exe; the
//!   old image parks at `<exe>.old` and [`cleanup_old_binary`] removes it on
//!   the next start. Rollback restores the old exe if the swap fails.
//!
//! The earlier engine-based path (the tracked-app portable replacement applied
//! to the app's own install directory) was removed: it renamed the directory
//! containing the *running* exe, never verified digests (the GitHub client
//! hardcoded `digest_sha256: None`) and had no restart or receipt handling.

use std::path::Path;
use thiserror::Error;

use crate::github_client::GitHubClient;
use crate::update_engine::ApplyResult;
use appwatch_core::models::ReleaseAsset;

/// Errors from self-update operations.
#[derive(Debug, Error)]
pub enum SelfUpdateError {
    #[error("Self-update not implemented on this platform")]
    NotImplemented,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Update engine error: {0}")]
    UpdateEngine(#[from] crate::update_engine::UpdateEngineError),

    #[error("GitHub client error: {0}")]
    GitHub(#[from] crate::github_client::GitHubClientError),

    #[error("The latest release has no {kind} asset — cannot apply this update")]
    NoAsset { kind: &'static str },
}

pub type SelfUpdateResult<T> = Result<T, SelfUpdateError>;

/// The artifacts a program update needs, classified from one GitHub release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramUpdateInfo {
    /// Version this update installs (normalized tag, `v` prefix stripped).
    pub version: String,
    /// Bare executable asset — the dev/build-tree rename-swap path.
    pub exe_url: Option<String>,
    /// `*setup*.exe` installer asset — the owned-install handoff path.
    pub setup_url: Option<String>,
    /// SHA-256 digests (bare hex) when GitHub provides them for the assets.
    pub exe_checksum: Option<String>,
    pub setup_checksum: Option<String>,
}

/// Outcome of a self-update version check — honest states (pattern: Zapret
/// GUI's `classify_program_release`): "no releases published yet" is NOT
/// "up to date".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfUpdateCheck {
    /// The latest release equals the current version.
    UpToDate,
    /// The releases repository has no releases published yet.
    NoReleases,
    /// A newer version is available, with its applicable artifacts.
    Available(ProgramUpdateInfo),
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

/// The bare executable asset: ends in `.exe`, is not the `*setup*` installer
/// (e.g. `appwatch-ui.exe`).
fn is_bare_exe_asset(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".exe") && !n.contains("setup")
}

/// The `*setup*.exe` installer asset (rune-update win-setup bundle, e.g.
/// `appwatch-ui-windows-x86_64-setup.exe`).
fn is_setup_asset(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".exe") && n.contains("setup")
}

/// Pure classification of the newest release against the current version
/// (testable without network — pattern: Zapret GUI's `classify_program_release`).
pub fn classify_program_release(
    latest_tag: &str,
    assets: &[ReleaseAsset],
    current_version: &str,
) -> SelfUpdateCheck {
    if normalize_tag(latest_tag) == normalize_tag(current_version) {
        return SelfUpdateCheck::UpToDate;
    }
    let exe = assets.iter().find(|a| is_bare_exe_asset(&a.name));
    let setup = assets.iter().find(|a| is_setup_asset(&a.name));
    SelfUpdateCheck::Available(ProgramUpdateInfo {
        version: normalize_tag(latest_tag).to_string(),
        exe_url: exe.map(|a| a.download_url.clone()),
        setup_url: setup.map(|a| a.download_url.clone()),
        exe_checksum: exe.as_ref().and_then(|a| a.digest_sha256.clone()),
        setup_checksum: setup.as_ref().and_then(|a| a.digest_sha256.clone()),
    })
}

/// rune-update's install receipt filename — written beside the exe in an
/// owned (setup.exe-installed) copy.
const INSTALL_RECEIPT: &str = "install.json";

/// Whether a directory holds a rune-update install receipt — i.e. the copy
/// is an owned (setup.exe) install rather than a bare build-tree exe.
pub fn has_install_receipt(dir: &Path) -> bool {
    dir.join(INSTALL_RECEIPT).is_file()
}

/// Whether the running exe is an owned (setup.exe) install: a receipt sits
/// beside it. Owned installs update through the installer; build-tree copies
/// rename-swap.
pub fn is_owned_install() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .map(|dir| has_install_receipt(&dir))
        .unwrap_or(false)
}

/// Remove the replaced binary of a previous dev-copy self-update (`<exe>.old`),
/// if any. Called once at startup.
pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(name) = exe.file_name() {
            let old = exe.with_file_name(format!("{}.old", name.to_string_lossy()));
            let _ = std::fs::remove_file(old);
        }
    }
}

/// Self-update service — checks for and applies updates to AppWatch itself.
pub struct SelfUpdateService {
    current_version: String,
}

impl SelfUpdateService {
    /// Create a new self-update service for the running version.
    pub fn new(current_version: impl Into<String>) -> Self {
        Self {
            current_version: current_version.into(),
        }
    }

    /// Check for updates using only the GitHub client (lightweight).
    ///
    /// Queries the releases repository (the one the CI `release` job publishes
    /// to — callers pass owner/repo explicitly) and classifies the newest
    /// release into [`SelfUpdateCheck`].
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

        let Some(latest) = releases.first() else {
            return Ok(SelfUpdateCheck::NoReleases);
        };
        Ok(classify_program_release(
            &latest.tag_name,
            &latest.assets,
            &self.current_version,
        ))
    }

    /// Apply a checked update — the path is chosen by how the running copy
    /// was installed (see module docs). The owned-install path exits the
    /// process on success (the installer's swap needs it gone); the dev path
    /// returns `Applied` and the caller relaunches.
    pub async fn apply_update(&self, info: &ProgramUpdateInfo) -> SelfUpdateResult<ApplyResult> {
        let client = GitHubClient::new(None);
        if is_owned_install() {
            Self::apply_owned(info, &client).await
        } else {
            Self::apply_dev(info, &client, &self.current_version).await
        }
    }

    /// Owned install: hand the update to the installer (`--install-windows`).
    /// Does not return on success — the process exits so the installer can
    /// swap the install root.
    async fn apply_owned(
        info: &ProgramUpdateInfo,
        client: &GitHubClient,
    ) -> SelfUpdateResult<ApplyResult> {
        let url = info
            .setup_url
            .as_deref()
            .ok_or(SelfUpdateError::NoAsset { kind: "setup.exe" })?;
        let temp = std::env::temp_dir().join(format!("appwatch_setup_{}.exe", std::process::id()));
        client
            .download_file_async(url, &temp, info.setup_checksum.as_deref(), None)
            .await?;
        spawn_installer(&temp)?;
        // The installer close-runs this process and swaps the install root;
        // exit so the swap can proceed.
        std::process::exit(0)
    }

    /// Dev/build-tree copy: rename-swap the bare exe in place; the caller
    /// relaunches.
    async fn apply_dev(
        info: &ProgramUpdateInfo,
        client: &GitHubClient,
        current_version: &str,
    ) -> SelfUpdateResult<ApplyResult> {
        let url = info
            .exe_url
            .as_deref()
            .ok_or(SelfUpdateError::NoAsset {
                kind: "bare executable",
            })?;
        let exe = std::env::current_exe()?;

        let temp =
            std::env::temp_dir().join(format!("appwatch_update_{}.exe", std::process::id()));
        client
            .download_file_async(url, &temp, info.exe_checksum.as_deref(), None)
            .await?;

        // Windows allows renaming a running exe; the old image parks as
        // <exe>.old and cleanup_old_binary() removes it on the next start.
        let old = exe.with_file_name(format!(
            "{}.old",
            exe.file_name().unwrap_or_default().to_string_lossy()
        ));
        let _ = std::fs::remove_file(&old);
        if let Err(e) = std::fs::rename(&exe, &old) {
            let _ = std::fs::remove_file(&temp);
            return Err(SelfUpdateError::Io(e));
        }
        if let Err(e) = std::fs::rename(&temp, &exe) {
            let _ = std::fs::rename(&old, &exe); // rollback
            return Err(SelfUpdateError::Io(e));
        }
        Ok(ApplyResult::Applied {
            from_version: current_version.to_string(),
            to_version: info.version.clone(),
        })
    }
}

/// Spawn the downloaded installer detached (it survives this process exiting)
/// with `--install-windows --quiet`: rune-update's owned-install update path —
/// it close-runs the current process, does the staged swap into the install
/// root, refreshes the receipt, and relaunches the new build.
#[cfg(windows)]
fn spawn_installer(setup_exe: &Path) -> SelfUpdateResult<()> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new(setup_exe)
        .args(["--install-windows", "--quiet"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
        .spawn()
        .map_err(SelfUpdateError::Io)?;
    Ok(())
}

/// Non-Windows placeholder: owned installs are a Windows concept.
#[cfg(not(windows))]
fn spawn_installer(_setup_exe: &Path) -> SelfUpdateResult<()> {
    Err(SelfUpdateError::NotImplemented)
}

impl Default for SelfUpdateService {
    fn default() -> Self {
        Self::new(env!("CARGO_PKG_VERSION"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, digest: Option<&str>) -> ReleaseAsset {
        ReleaseAsset {
            name: name.to_string(),
            download_url: format!("https://example.invalid/{name}"),
            size: 1,
            digest_sha256: digest.map(|d| d.to_string()),
        }
    }

    #[tokio::test]
    async fn new_creates_service() {
        let svc = SelfUpdateService::new("1.0.0");
        assert_eq!(svc.current_version, "1.0.0");
    }

    #[tokio::test]
    async fn default_uses_cargo_pkg_version() {
        let svc = SelfUpdateService::default();
        assert!(!svc.current_version.is_empty());
    }

    #[tokio::test]
    async fn check_for_update_lightweight_is_tolerant_offline() {
        let mut svc = SelfUpdateService::new("1.0.0");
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
    fn asset_patterns_are_disjoint() {
        assert!(is_bare_exe_asset("appwatch-ui.exe"));
        assert!(!is_bare_exe_asset("appwatch-ui-windows-x86_64-setup.exe"));
        assert!(!is_bare_exe_asset("appwatch-ui-windows-x86_64.zip"));
        assert!(is_setup_asset("appwatch-ui-windows-x86_64-setup.exe"));
        assert!(!is_setup_asset("appwatch-ui.exe"));
        assert!(!is_setup_asset("appwatch.msix"));
    }

    #[test]
    fn classify_program_release_honest_states() {
        // Up to date despite the CI `v` prefix.
        assert_eq!(
            classify_program_release("v0.1.0", &[], "0.1.0"),
            SelfUpdateCheck::UpToDate
        );

        // Newer tag → Available with both artifacts classified and digests kept.
        let assets = vec![
            asset("appwatch-ui-windows-x86_64.zip", None),
            asset("appwatch-ui.exe", Some("aaa")),
            asset("appwatch-ui-windows-x86_64-setup.exe", Some("bbb")),
        ];
        match classify_program_release("v0.2.0", &assets, "0.1.0") {
            SelfUpdateCheck::Available(info) => {
                assert_eq!(info.version, "0.2.0");
                assert!(info.exe_url.as_deref().unwrap().ends_with("appwatch-ui.exe"));
                assert!(info
                    .setup_url
                    .as_deref()
                    .unwrap()
                    .ends_with("-setup.exe"));
                assert_eq!(info.exe_checksum.as_deref(), Some("aaa"));
                assert_eq!(info.setup_checksum.as_deref(), Some("bbb"));
            }
            other => panic!("expected Available, got {other:?}"),
        }
    }

    #[test]
    fn classify_program_release_missing_assets_still_available() {
        // A newer release without a usable artifact is still "available" —
        // apply reports the missing asset honestly (NoAsset) instead of
        // pretending the release is unusable at check time.
        match classify_program_release("v0.2.0", &[], "0.1.0") {
            SelfUpdateCheck::Available(info) => {
                assert!(info.exe_url.is_none() && info.setup_url.is_none());
            }
            other => panic!("expected Available, got {other:?}"),
        }
    }
}