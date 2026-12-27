//! Background monitor — scheduled update checks with rate-limit awareness.
//! Ported from C# AppWatch.Infrastructure.BackgroundMonitor.
//! Wave 5: T-037.
//!
//! Runs periodic update checks and emits events when updates are found.
//! Depends on UpdateEngine, GitHubClient and ConfigStore.

use std::sync::Arc;
use tokio::sync::{RwLock, broadcast};
use tokio::time::{Duration, Instant, interval};

use crate::update_engine::{ApplyResult, UpdateEngine};
use crate::winget::WingetService;
use appwatch_core::models::{AppConfig, SystemArchitecture, TrackedApp, UpdateStatus};

/// Errors from background monitor operations.
#[derive(Debug, thiserror::Error)]
pub enum BackgroundMonitorError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Monitor not started")]
    NotStarted,
}

pub type BackgroundMonitorResult<T> = Result<T, BackgroundMonitorError>;

/// Event emitted by the background monitor.
#[derive(Debug, Clone)]
pub enum MonitorEvent {
    /// An update check cycle completed for an app.
    CheckCompleted {
        app_name: String,
        result: ApplyResult,
    },
    /// A check cycle finished; `updates_found` counts apps with available
    /// updates. The UI batches this into a single summary toast per cycle
    /// (C# `IToastService.ShowSummary` parity — no per-app toasts).
    CycleCompleted { updates_found: usize },
    /// An error occurred during a check cycle.
    ErrorOccurred { app_name: String, error: String },
}

/// Background monitor — scheduled update check loop.
pub struct BackgroundMonitor {
    config: Arc<RwLock<AppConfig>>,
    check_interval_seconds: u64,
    running: Arc<RwLock<bool>>,
    event_tx: broadcast::Sender<MonitorEvent>,
    last_check: Arc<RwLock<Option<Instant>>>,
}

impl BackgroundMonitor {
    /// Create a new background monitor.
    pub fn new(config: &AppConfig, check_interval_hours: u64) -> Self {
        let (event_tx, _rx) = broadcast::channel(100);
        let check_interval_seconds = check_interval_hours * 3600;

        Self {
            config: Arc::new(RwLock::new(config.clone())),
            check_interval_seconds,
            running: Arc::new(RwLock::new(false)),
            event_tx,
            last_check: Arc::new(RwLock::new(None)),
        }
    }

    /// Return the configured check interval in seconds.
    pub fn interval_seconds(&self) -> u64 {
        self.check_interval_seconds
    }

    /// Whether background checking is enabled.
    pub fn is_enabled(&self) -> bool {
        self.config.blocking_read().auto_check_enabled
    }

    /// Subscribe to monitor events.
    pub fn subscribe(&self) -> broadcast::Receiver<MonitorEvent> {
        self.event_tx.subscribe()
    }

    /// Start the background check loop.
    ///
    /// Runs until `stop()` is called. Each cycle checks all tracked apps
    /// and emits events for any updates found.
    pub async fn start(
        &self,
        engine: Arc<tokio::sync::Mutex<UpdateEngine>>,
        apps: Arc<tokio::sync::Mutex<Vec<TrackedApp>>>,
        config: Arc<RwLock<AppConfig>>,
        arch: SystemArchitecture,
        winget: Option<WingetService>,
    ) -> BackgroundMonitorResult<()> {
        let mut running = self.running.write().await;
        if *running {
            return Err(BackgroundMonitorError::NotStarted);
        }
        *running = true;
        drop(running);

        let mut interval = interval(Duration::from_secs(self.check_interval_seconds));
        let event_tx = self.event_tx.clone();
        let last_check = self.last_check.clone();
        let config = config.clone();
        let running = self.running.clone();

        tokio::spawn(async move {
            // Run an initial check immediately.
            let _ = Self::run_check_cycle(
                &engine,
                &apps,
                &config,
                arch,
                &event_tx,
                &last_check,
                &winget,
            )
            .await;

            loop {
                interval.tick().await;

                // Check if we should stop.
                let should_stop = {
                    let r = running.read().await;
                    !*r
                };
                if should_stop {
                    break;
                }

                // Skip if auto-check is disabled.
                if !config.read().await.auto_check_enabled {
                    continue;
                }

                let _ = Self::run_check_cycle(
                    &engine,
                    &apps,
                    &config,
                    arch,
                    &event_tx,
                    &last_check,
                    &winget,
                )
                .await;
            }
        });

        Ok(())
    }

    /// Stop the background monitor.
    pub async fn stop(&self) {
        let mut running = self.running.write().await;
        *running = false;
    }

    /// Return the timestamp of the last check cycle.
    pub async fn last_check(&self) -> Option<Instant> {
        *self.last_check.read().await
    }

    /// Run a single check cycle across all tracked apps.
    ///
    /// C# `BackgroundMonitor` parity details:
    /// - defer the whole cycle when the GitHub rate limit is exhausted
    /// - abort the loop when only [`RATE_LIMIT_HEADROOM`] requests remain in
    ///   the window, keeping headroom for user-initiated checks
    /// - record each verdict via `BackgroundCheckOrder::record_outcome` so the
    ///   next cycle's priority and error backoff evolve
    /// - emit `CycleCompleted` with the found count for the summary toast
    async fn run_check_cycle(
        engine: &Arc<tokio::sync::Mutex<UpdateEngine>>,
        apps: &Arc<tokio::sync::Mutex<Vec<TrackedApp>>>,
        config: &RwLock<AppConfig>,
        arch: SystemArchitecture,
        event_tx: &broadcast::Sender<MonitorEvent>,
        last_check: &Arc<RwLock<Option<Instant>>>,
        winget: &Option<WingetService>,
    ) {
        let start = Instant::now();
        {
            let mut last_check_guard = last_check.write().await;
            *last_check_guard = Some(start);
        }

        let config_guard = config.read().await;

        // C# parity: defer the cycle when the rate limit is exhausted (the
        // client reports the last observed headers; None before the first call).
        if engine.lock().await.remaining_requests() == Some(0) {
            return;
        }

        // Use BackgroundCheckOrder to prioritize apps for rate-limit awareness.
        // The read lock is dropped right after: verdicts are recorded with
        // separate mutable locks inside the loop.
        let prioritized_apps = {
            let apps_guard = apps.lock().await;
            appwatch_core::background_check_order::BackgroundCheckOrder::prioritize(&apps_guard)
        };

        let mut updates_found = 0usize;

        for app in prioritized_apps.iter() {
            if !app.enabled {
                continue;
            }

            let mut engine_guard = engine.lock().await;

            // C# parity: stop when burning the last requests; leave headroom
            // for user-initiated checks.
            if let Some(remaining) = engine_guard.remaining_requests() {
                if remaining <= RATE_LIMIT_HEADROOM {
                    break;
                }
            }

            let result = engine_guard
                .check_for_updates(app, &config_guard, arch)
                .await;
            drop(engine_guard);

            // C# parity (B9+P6): persist the verdict — drives the next cycle's
            // priority and error backoff.
            if let Ok(check_result) = &result {
                let mut apps_mut = apps.lock().await;
                if let Some(tracked) = apps_mut
                    .iter_mut()
                    .find(|a| a.name.eq_ignore_ascii_case(&app.name))
                {
                    appwatch_core::background_check_order::BackgroundCheckOrder::record_outcome(
                        tracked,
                        check_result.status,
                    );
                }
            }

            match result {
                Ok(check_result) => match check_result.status {
                    UpdateStatus::UpdateAvailable => {
                        updates_found += 1;
                        let new_version = check_result
                            .new_release
                            .as_ref()
                            .map(|r| r.tag_name.clone())
                            .unwrap_or_default();
                        let _ = event_tx.send(MonitorEvent::CheckCompleted {
                            app_name: app.name.clone(),
                            result: ApplyResult::Skipped {
                                reason: format!("update available: {new_version}"),
                            },
                        });
                    }
                    UpdateStatus::UpToDate => {}
                    UpdateStatus::Pinned => {}
                    UpdateStatus::Disabled => {}
                    UpdateStatus::NoMatchingAsset => {}
                    UpdateStatus::Error => {
                        let _ = event_tx.send(MonitorEvent::ErrorOccurred {
                            app_name: app.name.clone(),
                            error: check_result
                                .detail
                                .unwrap_or_else(|| "unknown error".to_string()),
                        });
                    }
                },
                Err(e) => {
                    let _ = event_tx.send(MonitorEvent::ErrorOccurred {
                        app_name: app.name.clone(),
                        error: e.to_string(),
                    });
                }
            }
        }

        // C# parity: winget upgrades count toward the cycle summary.
        // Best-effort — a winget failure never fails the cycle (C# logs at
        // debug level and continues). winget.exe runs synchronously on the
        // monitor thread, which is dedicated to this loop.
        if let Some(winget) = winget {
            if let Ok(pkgs) = winget.get_upgrades_async() {
                updates_found += pkgs.len();
            }
        }

        let _ = event_tx.send(MonitorEvent::CycleCompleted { updates_found });
    }
}

/// C# parity: abort a background cycle when only this many GitHub requests
/// remain in the window, keeping headroom for user-initiated checks.
const RATE_LIMIT_HEADROOM: i64 = 3;

impl Default for BackgroundMonitor {
    fn default() -> Self {
        Self::new(&AppConfig::default(), 6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_store::FileStore;
    use crate::github_client::GitHubClient;
    use crate::version_store::VersionStore;
    use appwatch_core::models::{AppCategory, AppSourceOrigin, UpdateKind, UpdateStrategy};
    use tempfile::TempDir;

    #[test]
    fn interval_seconds_from_config() {
        let config = AppConfig {
            check_interval_hours: 12,
            ..AppConfig::default()
        };
        let monitor = BackgroundMonitor::new(&config, 12);
        assert_eq!(monitor.interval_seconds(), 12 * 3600);
    }

    #[test]
    fn enabled_from_config() {
        let mut config = AppConfig {
            auto_check_enabled: true,
            ..AppConfig::default()
        };
        let monitor = BackgroundMonitor::new(&config, 6);
        assert!(monitor.is_enabled());

        config.auto_check_enabled = false;
        let monitor = BackgroundMonitor::new(&config, 6);
        assert!(!monitor.is_enabled());
    }

    #[test]
    fn subscribe_returns_receiver() {
        let config = AppConfig::default();
        let monitor = BackgroundMonitor::new(&config, 6);
        let _rx = monitor.subscribe();
        // Just verify it doesn't panic.
    }

    #[tokio::test]
    async fn empty_cycle_emits_cycle_completed() {
        let root = TempDir::new().unwrap();
        let config = Arc::new(RwLock::new(AppConfig::default()));
        let engine: Arc<tokio::sync::Mutex<UpdateEngine>> =
            Arc::new(tokio::sync::Mutex::new(UpdateEngine::new(
                GitHubClient::new(None),
                FileStore::new(),
                VersionStore::new(root.path()),
                root.path().join("staging"),
            )));
        let apps: Arc<tokio::sync::Mutex<Vec<TrackedApp>>> =
            Arc::new(tokio::sync::Mutex::new(Vec::new()));

        let monitor = BackgroundMonitor::new(&AppConfig::default(), 6);
        let mut rx = monitor.subscribe();

        monitor
            .start(engine, apps, config, SystemArchitecture::X86_64, None)
            .await
            .unwrap();

        // The initial cycle with no apps must emit CycleCompleted{0} promptly
        // (no network calls — the app list is empty).
        let ev = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("cycle event timed out")
            .expect("receiver error");
        assert!(matches!(ev, MonitorEvent::CycleCompleted { updates_found: 0 }));

        monitor.stop().await;
    }

    #[tokio::test]
    async fn start_and_stop() {
        let root = TempDir::new().unwrap();
        let config = Arc::new(RwLock::new(AppConfig::default()));
        let engine: Arc<tokio::sync::Mutex<UpdateEngine>> =
            Arc::new(tokio::sync::Mutex::new(UpdateEngine::new(
                GitHubClient::new(None),
                FileStore::new(),
                VersionStore::new(root.path()),
                root.path().join("staging"),
            )));
        let apps: Arc<tokio::sync::Mutex<Vec<TrackedApp>>> =
            Arc::new(tokio::sync::Mutex::new(Vec::new()));
        let arch = SystemArchitecture::X86_64;

        let monitor = BackgroundMonitor::new(&AppConfig::default(), 6);
        let _rx = monitor.subscribe();

        // Start and immediately stop.
        let start_result = monitor
            .start(engine, apps, config, arch, None)
            .await;
        assert!(start_result.is_ok());

        monitor.stop().await;
    }

    #[test]
    fn test_app_creation() {
        let app = TrackedApp::new(
            "test-app".to_string(),
            "owner".to_string(),
            "repo".to_string(),
        );
        assert_eq!(app.name, "test-app");
        assert_eq!(app.repo_owner, "owner");
        assert_eq!(app.repo_name, "repo");
        assert!(app.enabled);
        assert!(app.auto_detect_version);
        assert_eq!(app.update_kind, UpdateKind::PortableZip);
        assert_eq!(app.strategy, UpdateStrategy::Auto);
        assert_eq!(app.category, AppCategory::Uncategorized);
        assert_eq!(app.source_origin, AppSourceOrigin::GitHubRelease);
    }

}
