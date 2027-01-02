//! Background update pipeline and free helpers — the async update/uninstall
//! workers spawned off the UI thread, the health-check builder, atomic config
//! write, toasts/clipboard, winget scan and remote-catalog fetch helpers.
//!
//! C1 decomposition: extracted from the lib.rs monolith (behaviour-identical,
//! re-exported at the crate root so every `crate::` path keeps working).

use appwatch_core::{
    app_paths::AppPaths,
    models::{
        AppConfig, SystemArchitecture, TrackedApp, UpdateCheckResult, UpdateHistoryEntry,
        UpdateStatus, UpdateStrategy,
    },
};
use appwatch_infra::{
    update_engine::ApplyResult, update_history_store::UpdateHistoryStore, winget::WingetService,
};
use rune::AppHandle;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::{AppServices, AppState, WingetUpgrade};

/// Result of a background apply operation:
/// `(updated app, apply result, new version, release notes)`.
pub(crate) type AppliedApp = (TrackedApp, ApplyResult, String, Option<String>);

/// Detect the host CPU architecture for release asset selection.
pub(crate) fn detect_arch() -> SystemArchitecture {
    if cfg!(target_arch = "x86_64") {
        SystemArchitecture::X86_64
    } else if cfg!(target_arch = "x86") {
        SystemArchitecture::X86
    } else if cfg!(target_arch = "aarch64") {
        SystemArchitecture::Aarch64
    } else if cfg!(target_arch = "arm") {
        SystemArchitecture::Arm
    } else {
        SystemArchitecture::Unknown
    }
}

/// Run a future on a fresh current-thread Tokio runtime inside a background
/// task (off the UI thread), then deliver the result to the UI thread via
/// `AppHandle::update`.
///
/// C3 (audited, deliberately kept): the per-op runtime is intentional. Ops are
/// user-initiated and long (network-bound), so the sub-ms runtime build is
/// noise next to the work, and the isolation means a hung op can neither
/// starve nor deadlock its siblings. A shared runtime would also panic if a
/// future ever nested a `block_on` (forbidden inside a runtime context), and
/// these paths have no headless test coverage (they need a real `AppHandle`),
/// so the behavioral change would not be caught by CI. The background monitor
/// keeps its own single long-lived runtime for the same isolation reasons.
pub(crate) fn spawn_async<T, F, Fut>(
    handle: AppHandle<AppState>,
    name: &'static str,
    make_future: F,
    done: impl FnOnce(&mut AppState, Result<T, String>) + Send + 'static,
) where
    T: Send + 'static,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let _ = rune::task::spawn(name, move || {
        let outcome = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt.block_on(make_future()),
            Err(e) => Err(format!("failed to start runtime: {e}")),
        };
        handle.update(move |s: &mut AppState, _tx| done(s, outcome));
    });
}

/// Write `json` to `path` atomically: temp file in the same directory, then
/// rename over the target — a crash mid-write can no longer truncate the
/// config (the old plain `fs::write` contradicted the "atomic" doc).
pub(crate) fn write_config_atomic(path: &std::path::Path, json: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "config path has no parent directory".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| format!("failed to create config dir: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("failed to write config: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("failed to replace config: {e}"))?;
    Ok(())
}

/// Post a Windows toast notification (rune-notify, under the process's
/// registered AppUserModelID). Returns `false` when toasts are unavailable —
/// e.g. in tests, where `main` never registered the notification identity.
///
/// Toasts are SILENT by design: sound is played explicitly where it carries
/// meaning (the background-cycle summary, the test-sound button). With
/// `.sound(true)` here, every notify() beeped — and events that also played
/// `SystemNotification` (monitor summary, test sound) sounded twice at once.
pub(crate) fn post_toast(title: &str, body: &str) -> bool {
    rune_notify::available()
        && rune_notify::post(&rune_notify::Notification::new("appwatch", title).body(body))
}

/// Copy text to the OS clipboard through Rune's shared clipboard worker.
/// Returns `false` when the clipboard is unavailable (e.g. headless tests).
pub(crate) fn copy_to_clipboard(text: &str) -> bool {
    rune::clipboard::clipboard_write_formats(rune::clipboard::ClipboardOffer::new().text(text))
        .is_ok()
}

/// What [`AppState::start_apply`] is doing — selects the localized status
/// messages for the in-progress and completion lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ApplyVerb {
    Update,
    Install,
    AutoApply,
}

/// WinUI3-style UI sound kinds — mapped to the platform's `.raw` assets
/// (`%SystemRoot%\Media`, the exact sounds XAML's `ElementSoundPlayer`
/// plays). Platform-neutral so call sites need no `cfg` noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiSound {
    /// Control activation: button click, toggle, menu/shortcut invoke.
    Invoke,
    /// Flyout/dialog opening.
    Show,
    /// Flyout/dialog closing.
    Hide,
    /// Navigation to the next view.
    MoveNext,
    /// Navigation to the previous view.
    MovePrevious,
    /// Back navigation.
    GoBack,
}

impl ApplyVerb {
    pub fn in_progress_key(self) -> &'static str {
        match self {
            ApplyVerb::Update => "status.updating",
            ApplyVerb::Install => "status.installing",
            ApplyVerb::AutoApply => "status.auto_applying",
        }
    }

    pub fn done_key(self) -> &'static str {
        match self {
            ApplyVerb::Update | ApplyVerb::AutoApply => "status.updated_to",
            ApplyVerb::Install => "status.installed_ver",
        }
    }
}

/// Human-readable one-liner for a finished apply operation — the history
/// journal `detail` field and the history table's notes column must never
/// show a raw `Debug` dump.
pub(crate) fn apply_result_detail(result: &ApplyResult) -> String {
    match result {
        ApplyResult::Applied {
            from_version,
            to_version,
        } => format!("updated {from_version} → {to_version}"),
        ApplyResult::UpToDate { version } => format!("up to date ({version})"),
        ApplyResult::Skipped { reason } => format!("skipped: {reason}"),
        ApplyResult::Installed { version } => format!("installed {version}"),
        ApplyResult::Uninstalled => "uninstalled".to_string(),
    }
}

/// Intake validation for a tracked app's filesystem-bearing fields.
///
/// App names reach `apps_root.join(name)` and the version-store layout, and
/// `install_directory` steers the engine's destructive operations — both are
/// checked here at every intake point (add/edit, import, restore), so a
/// malformed or imported-malicious app never enters `tracked_apps`. The
/// consumption side stays gated by `validate_install_dir` regardless
/// (defence in depth); `..`/symlink resolution happens there.
pub(crate) fn validate_tracked_app_intake(
    app: &TrackedApp,
    paths: &AppPaths,
) -> Result<(), String> {
    if !appwatch_core::path_safety::is_safe_app_name(&app.name) {
        return Err(format!(
            "invalid app name {:?}: names must be a single path component",
            app.name
        ));
    }
    if let Some(dir) = app.install_directory.as_deref().map(str::trim) {
        if dir.is_empty() {
            return Ok(());
        }
        let apps_root = paths.apps_root.to_string_lossy().to_string();
        let expanded = appwatch_core::path_macro_resolver::PathMacroResolver::expand(
            Some(dir),
            Some(apps_root.as_str()),
        )
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(dir));
        let protected = appwatch_protected_paths(paths);
        appwatch_core::path_safety::validate_install_dir(&expanded, &protected)
            .map_err(|e| format!("install directory {dir:?}: {e}"))?;
        // The apps root itself is the container holding EVERY installed app —
        // an install/uninstall against it would take all of them down. The
        // default location (apps_root/<name>) is a child and stays fine; only
        // the container (and anything above it, caught by the ancestor checks)
        // is rejected.
        if expanded == paths.apps_root {
            return Err(format!(
                "install directory {dir:?}: cannot point at the apps root itself"
            ));
        }
    }
    Ok(())
}

/// The paths a destructive engine operation (remove/replace) must stay clear
/// of: AppWatch's OWN data — the config directory (settings, DPAPI PAT), the
/// version archives (rollback depends on them) and the staging root (live
/// downloads).
///
/// Deliberately NOT the whole `data_root`: the default install location is
/// `data_root/Apps/<name>`, and protecting the parent would reject every
/// default-installed app's own update/uninstall/rollback. The data root itself
/// (and any ancestor) is still rejected — it is an ancestor of the version
/// archives, so the ancestor check below catches it.
pub(crate) fn appwatch_protected_paths(paths: &AppPaths) -> Vec<PathBuf> {
    vec![
        paths.config_directory.clone(),
        paths.versions_root.clone(),
        paths.data_root.join("staging"),
    ]
}

/// Check one tracked app for updates against GitHub.
pub(crate) async fn check_one(
    services: Arc<AppServices>,
    app: TrackedApp,
    config: AppConfig,
) -> Result<UpdateCheckResult, String> {
    let mut engine = services.update_engine.lock().await;
    engine
        .check_for_updates(&app, &config, detect_arch())
        .await
        .map_err(|e| e.to_string())
}

/// Check, download, verify, apply and record a single app's update/install.
pub(crate) async fn update_one(
    services: Arc<AppServices>,
    mut app: TrackedApp,
    config: AppConfig,
    paths: AppPaths,
) -> Result<AppliedApp, String> {
    let mut engine = services.update_engine.lock().await;
    let check = engine
        .check_for_updates(&app, &config, detect_arch())
        .await
        .map_err(|e| e.to_string())?;

    match check.status {
        UpdateStatus::UpdateAvailable => {}
        UpdateStatus::UpToDate => return Err("already up to date".to_string()),
        other => return Err(format!("cannot update: {other:?}")),
    }

    let release = check
        .new_release
        .ok_or_else(|| "no release information".to_string())?;
    let asset = check
        .chosen_asset
        .ok_or_else(|| "no matching release asset".to_string())?;

    // Use the strategy resolved by the decision engine (Auto -> concrete).
    app.strategy = check.strategy;

    let from_version = app.current_version.clone().unwrap_or_default();

    // Resolve the install directory (path macros expanded — %LOCALAPPDATA%
    // & co. were stored verbatim until this was wired) and boundary-check
    // it BEFORE anything network-bound or destructive touches it: the
    // engine rewrites it on apply and removes it on rollback/uninstall.
    let apps_root_str = paths.apps_root.to_string_lossy().to_string();
    let install_dir = appwatch_core::path_macro_resolver::PathMacroResolver::expand(
        app.install_directory.as_deref(),
        Some(apps_root_str.as_str()),
    )
    .map(PathBuf::from)
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| paths.apps_root.join(&app.name));
    // Boundary-check before anything network-bound or destructive touches it.
    // The default install location (data_root/Apps/<name>) is legitimate —
    // only AppWatch's own data (config, version archives, staging) is off
    // limits; see `appwatch_protected_paths`.
    appwatch_core::path_safety::validate_install_dir(
        &install_dir,
        &appwatch_protected_paths(&paths),
    )
    .map_err(|e| e.to_string())?;
    if let Some(parent) = install_dir.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    // Preflight: fail fast when the target volume can't hold the payload
    // (downloaded copy + extracted copy). Assets without a size (GitLab /
    // GitVerse sources) skip the check — nothing reliable to compare.
    if asset.size > 0
        && let Some(free) = appwatch_platform::disk::free_disk_space_bytes(
            install_dir.parent().unwrap_or(install_dir.as_path()),
        )
    {
        let required = asset.size.saturating_mul(2);
        let (ok, _) = appwatch_core::preflight::check_disk_space_values(free, required);
        if !ok {
            return Err(appwatch_core::update_error_hints::disk_space_hint(
                free, required,
            ));
        }
    }

    let download = engine
        .download_and_verify(&release, &asset, Some(&config))
        .await
        .map_err(|e| match &e {
            appwatch_infra::update_engine::UpdateEngineError::DigestMismatch {
                expected,
                actual,
            } => appwatch_core::update_error_hints::digest_mismatch_hint(expected, actual),
            other => appwatch_core::update_error_hints::download_error_hint(&other.to_string()),
        })?;

    // Journal: verifying stage.
    {
        let journal = services.journal_store.lock().await;
        let _ = journal
            .upsert_pending(appwatch_infra::update_journal_store::PendingUpdate {
                app_key: app.name.clone(),
                stage: appwatch_infra::update_journal_store::UpdateStage::Verifying,
                from_version: Some(from_version.clone()),
                to_version: Some(release.tag_name.clone()),
                started_utc: appwatch_core::models::now_utc(),
                backup_path: None,
            })
            .await;
    }

    // Journal: applying stage.
    {
        let journal = services.journal_store.lock().await;
        let _ = journal
            .upsert_pending(appwatch_infra::update_journal_store::PendingUpdate {
                app_key: app.name.clone(),
                stage: appwatch_infra::update_journal_store::UpdateStage::Applying,
                from_version: Some(from_version.clone()),
                to_version: Some(release.tag_name.clone()),
                started_utc: appwatch_core::models::now_utc(),
                backup_path: None,
            })
            .await;
    }

    // Real health check for the strategies with a known exe location
    // (portable replace): launch the updated executable and observe it
    // stays alive for the configured window — failure triggers the
    // engine's rollback. Installer-driven strategies choose their own
    // location; nothing reliable to probe there.
    let health_exe = if matches!(app.strategy, UpdateStrategy::PortableReplace) {
        app.executable_name.as_ref().map(|n| install_dir.join(n))
    } else {
        None
    };
    let health_proc = app
        .process_name
        .clone()
        .or_else(|| app.executable_name.clone());
    let health = build_health_check(
        &services,
        health_exe,
        health_proc,
        config.health_check_seconds.max(1) as u32,
        Arc::clone(&services.cancel_requested),
    );
    let result = engine
        .apply_update(
            &mut app,
            &download.path,
            &install_dir,
            &release.tag_name,
            health,
        )
        .await
        .map_err(|e| match &e {
            appwatch_infra::update_engine::UpdateEngineError::TrustCheckFailed { reason } => {
                appwatch_core::update_error_hints::installer_trust_hint(
                    reason,
                    app.allow_unsigned_installer,
                )
            }
            appwatch_infra::update_engine::UpdateEngineError::ProcessStopFailed { name } => {
                appwatch_core::update_error_hints::process_stop_hint(name)
            }
            other => other.to_string(),
        })?;

    // Journal: done — remove pending entry.
    {
        let journal = services.journal_store.lock().await;
        let _ = journal.remove_pending(&app.name).await;
    }

    // Keep the version archive within the configured cache count — the
    // version_cache_count setting was dead until prune was wired here
    // (archives grew without bound otherwise). keep=0 would delete every
    // rollback point, so clamp to 1.
    let _ = engine
        .prune_versions(&app.name, config.version_cache_count.max(1) as usize)
        .await;

    let notes = release.body.clone();
    let entry = UpdateHistoryEntry {
        app_name: app.name.clone(),
        from_version,
        to_version: release.tag_name.clone(),
        timestamp: appwatch_core::models::now_utc(),
        success: true,
        detail: Some(apply_result_detail(&result)),
        release_notes: notes.clone(),
    };
    let store = UpdateHistoryStore::new(paths.history_file.clone());
    let _ = store.append(&entry).await;

    Ok((app, result, release.tag_name, notes))
}

/// Build the health-check callback for [`update_one`].
///
/// Portable-replace updates know the exe location: launch the updated
/// executable and observe it stays alive for the configured window (the
/// `update_health_check` domain logic, finally wired — the call site used
/// to pass `|| true`, so the engine's rollback could never fire). A false
/// outcome triggers rollback. Installer-driven strategies choose their own
/// location — nothing reliable to probe, trivially healthy.
#[cfg(windows)]
pub(crate) fn build_health_check(
    services: &AppServices,
    health_exe: Option<PathBuf>,
    health_proc: Option<String>,
    window: u32,
    cancel: Arc<AtomicBool>,
) -> impl Fn() -> bool + Send + Sync + 'static {
    let ps = services.process_service.clone();
    let launcher = services.launcher.clone();
    move || {
        let (Some(exe), Some(ps)) = (health_exe.as_ref(), ps.as_ref()) else {
            return true;
        };
        let exe_str = exe.to_string_lossy().to_string();
        let outcome = appwatch_core::update_health_check::verify_startup(
            Some(&exe_str),
            health_proc.as_deref(),
            {
                let ps = Arc::clone(ps);
                move |name: &str| ps.lock().map(|s| s.is_running(name)).unwrap_or(true)
            },
            {
                // Clone per call: the inner closure owns its capture, and
                // the outer closure stays `Fn`.
                let launcher = launcher.clone();
                move |exe: &str| {
                    if let Some(l) = &launcher
                        && let Ok(g) = l.lock()
                    {
                        let _ = g.launch_detached(exe, &[]);
                    }
                }
            },
            |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
            Some(window),
            &cancel,
        );
        outcome.healthy
    }
}

/// Non-Windows: no process service to probe with — trivially healthy.
#[cfg(not(windows))]
pub(crate) fn build_health_check(
    _services: &AppServices,
    _health_exe: Option<PathBuf>,
    _health_proc: Option<String>,
    _window: u32,
    _cancel: Arc<AtomicBool>,
) -> impl Fn() -> bool + Send + Sync + 'static {
    || true
}

/// Uninstall one app via the update engine.
pub(crate) async fn uninstall_one(
    services: Arc<AppServices>,
    mut app: TrackedApp,
    config: AppConfig,
    paths: AppPaths,
) -> Result<ApplyResult, String> {
    // Expand path macros in the configured install directory before the
    // engine sees it — the engine's boundary check and recursive remove
    // work on the raw string otherwise ("%LOCALAPPDATA%\x" is not absolute).
    if let Some(dir) = app.install_directory.as_deref() {
        let apps_root = paths.apps_root.to_string_lossy().to_string();
        if let Some(expanded) = appwatch_core::path_macro_resolver::PathMacroResolver::expand(
            Some(dir),
            Some(&apps_root),
        ) {
            app.install_directory = Some(expanded);
        }
    }
    // Boundary-check the (now expanded) install directory with the FULL
    // internal-data list — the engine's own check does not know the config
    // directory, and uninstall removes the target wholesale.
    if let Some(dir) = app.install_directory.as_deref() {
        let dir = std::path::Path::new(dir);
        if !dir.as_os_str().is_empty() {
            appwatch_core::path_safety::validate_install_dir(
                dir,
                &appwatch_protected_paths(&paths),
            )
            .map_err(|e| format!("install directory {dir:?}: {e}"))?;
        }
    }
    let mut engine = services.update_engine.lock().await;
    engine
        .uninstall(&app, &config)
        .await
        .map_err(|e| e.to_string())
}

/// Remove all entries inside `dir` (best-effort), returning how many were removed.
pub(crate) fn remove_dir_contents(dir: &std::path::Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let ok = if path.is_dir() {
            std::fs::remove_dir_all(&path).is_ok()
        } else {
            std::fs::remove_file(&path).is_ok()
        };
        if ok {
            removed += 1;
        }
    }
    removed
}

/// L7: resolve a tracked app's install directory (path macros expanded; default
/// to `<install_root>/<name>` or `<apps_root>/<name>`). Mirrors the resolution
/// in [`AppState::tracked_app_exe`], but as a free function so the background
/// recovery task — which holds no `&self` — can use it.
pub(crate) fn app_install_dir(
    app: &TrackedApp,
    apps_root: &str,
    install_root: Option<&str>,
) -> PathBuf {
    appwatch_core::path_macro_resolver::PathMacroResolver::expand(
        app.install_directory.as_deref(),
        Some(apps_root),
    )
    .map(PathBuf::from)
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| match install_root {
        Some(root) => PathBuf::from(root).join(&app.name),
        None => PathBuf::from(apps_root).join(&app.name),
    })
}

/// Download a remote catalog JSON document (blocking, used from a worker thread).
pub(crate) fn fetch_remote_catalog(url: &str) -> Result<String, String> {
    // Scheme gate: catalog documents arrive over https only (loopback http
    // allowed for local testing) — a cleartext source can be MITM'd into
    // injecting fake app entries.
    if !appwatch_infra::github_client::is_safe_url(url) {
        return Err("Catalog source URL must be https (plain http only on loopback)".to_string());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        // C5: real package version in the UA.
        .user_agent(format!("AppWatch/{}", env!("CARGO_PKG_VERSION")))
        // S6: re-check every redirect hop — a catalog source cannot bounce
        // the fetch to cleartext http or an internal address mid-redirect.
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 10 {
                attempt.error("too many redirects")
            } else if appwatch_infra::github_client::is_safe_url(attempt.url().as_str()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(url).send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.text().map_err(|e| e.to_string())
}

/// Sentinel error for a missing winget CLI — handlers map it to the
/// localized `status.winget_unavailable` message.
pub(crate) const WINGET_UNAVAILABLE: &str = "__winget_unavailable__";

/// Scan WinGet for available upgrades (blocking CLI call).
pub(crate) fn winget_scan_sync(
    widget: &Mutex<WingetService>,
) -> Result<Vec<WingetUpgrade>, String> {
    let svc = widget.lock().unwrap();
    // Friendly gate: without it a missing winget surfaced as the raw
    // "The system cannot find the file specified." from the process spawn.
    if !svc.is_available() {
        return Err(WINGET_UNAVAILABLE.to_string());
    }
    let packages = svc.get_upgrades_async().map_err(|e| e.to_string())?;
    Ok(packages
        .into_iter()
        .map(|p| WingetUpgrade {
            name: p.name,
            package_id: p.package_id,
            current_version: p.current_version.unwrap_or_default(),
            available_version: p.available_version.unwrap_or_default(),
            selected: false,
        })
        .collect())
}
