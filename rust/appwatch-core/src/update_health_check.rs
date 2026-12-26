//! UpdateHealthCheck — post-install health verification.
//! Ported from C# AppWatch.Core.Domain.UpdateHealthCheck.
//!
//! Pure domain logic: accepts injectable callbacks for process checking,
//! launching, and delay so no OS dependencies leak into the core.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// Outcome of a post-update health check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthCheckOutcome {
    pub healthy: bool,
    pub reason: Option<String>,
}

impl HealthCheckOutcome {
    pub fn healthy() -> Self {
        Self { healthy: true, reason: None }
    }

    pub fn unhealthy(reason: impl Into<String>) -> Self {
        Self { healthy: false, reason: Some(reason.into()) }
    }
}

/// Default observation window in seconds (overridable via `window_seconds`).
pub const DEFAULT_WINDOW_SECONDS: u32 = 6;

/// Startup grace delay in milliseconds before the first process check.
const STARTUP_GRACE_MS: u64 = 1500;

/// Polling step in milliseconds.
const POLL_STEP_MS: u64 = 500;

/// Verify that the updated executable starts and stays alive for the
/// observation window.
///
/// # Parameters
/// - `executable_path` — path to the updated executable (`None` = trivially healthy)
/// - `process_name` — process name to monitor (`None` = trivially healthy)
/// - `is_running` — callback: returns `true` if the named process is running
/// - `launch` — callback: launches the executable
/// - `delay_ms` — sync callback: delay for polling (milliseconds)
/// - `window_seconds` — observation window (default 6s)
/// - `cancel_requested` — atomic flag checked during polling; if set, returns unhealthy
pub fn verify_startup(
    executable_path: Option<&str>,
    process_name: Option<&str>,
    is_running: impl Fn(&str) -> bool + Send + Sync + 'static,
    launch: impl Fn(&str) + Send + Sync + 'static,
    delay_ms: impl Fn(u64) + Send + Sync + 'static,
    window_seconds: Option<u32>,
    cancel_requested: &AtomicBool,
) -> HealthCheckOutcome {
    // No executable or process name = trivially healthy (nothing to verify)
    let Some(exe) = executable_path.filter(|s| !s.is_empty()) else {
        return HealthCheckOutcome::healthy();
    };
    let Some(proc) = process_name.filter(|s| !s.is_empty()) else {
        return HealthCheckOutcome::healthy();
    };

    let window = window_seconds.unwrap_or(DEFAULT_WINDOW_SECONDS).max(1);
    let window_ms = window as u64 * 1000;

    // Launch the updated executable
    launch(exe);

    // Startup grace: the process must appear within the first samples
    delay_ms(STARTUP_GRACE_MS);

    let mut seen_alive = false;
    let mut waited = 0u64;

    while waited < window_ms {
        if cancel_requested.load(Ordering::SeqCst) {
            return HealthCheckOutcome::unhealthy("cancelled");
        }

        if is_running(proc) {
            seen_alive = true;
        } else if seen_alive {
            return HealthCheckOutcome::unhealthy(format!(
                "{proc} exited within {window}s after start"
            ));
        }

        thread::sleep(Duration::from_millis(POLL_STEP_MS));
        delay_ms(POLL_STEP_MS);
        waited += POLL_STEP_MS;
    }

    if !is_running(proc) {
        return HealthCheckOutcome::unhealthy(if seen_alive {
            format!("{proc} exited within {window}s after start")
        } else {
            format!("{proc} did not start within the {window}s health-check window")
        });
    }

    HealthCheckOutcome::healthy()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn health_check_healthy() {
        let outcome = HealthCheckOutcome::healthy();
        assert!(outcome.healthy);
        assert!(outcome.reason.is_none());
    }

    #[test]
    fn health_check_unhealthy_with_reason() {
        let outcome = HealthCheckOutcome::unhealthy("process died");
        assert!(!outcome.healthy);
        assert_eq!(outcome.reason, Some("process died".to_string()));
    }

    #[test]
    fn verify_startup_trivially_healthy_when_no_exe() {
        let cancel = AtomicBool::new(false);
        let outcome = verify_startup(
            None,
            None,
            |_| false,
            |_| {},
            |_| {},
            None,
            &cancel,
        );
        assert!(outcome.healthy);
    }

    #[test]
    fn verify_startup_trivially_healthy_when_no_proc_name() {
        let cancel = AtomicBool::new(false);
        let outcome = verify_startup(
            Some("app.exe"),
            None,
            |_| false,
            |_| {},
            |_| {},
            None,
            &cancel,
        );
        assert!(outcome.healthy);
    }

    #[test]
    fn verify_startup_unhealthy_when_process_not_running() {
        let cancel = AtomicBool::new(false);
        let outcome = verify_startup(
            Some("app.exe"),
            Some("app"),
            |_| false,
            |_| {},
            |_| {},
            Some(1), // 1 second window
            &cancel,
        );
        assert!(!outcome.healthy);
        assert!(outcome.reason.unwrap().contains("did not start"));
    }

    #[test]
    fn verify_startup_healthy_when_process_stays_alive() {
        let cancel = AtomicBool::new(false);
        let running = AtomicBool::new(true);
        let outcome = verify_startup(
            Some("app.exe"),
            Some("app"),
            move |_| running.load(Ordering::SeqCst),
            |_| {},
            |_| {},
            Some(1),
            &cancel,
        );
        assert!(outcome.healthy);
    }

    #[test]
    fn verify_startup_unhealthy_on_cancel() {
        let cancel = AtomicBool::new(true);
        let outcome = verify_startup(
            Some("app.exe"),
            Some("app"),
            |_| true,
            |_| {},
            |_| {},
            Some(1),
            &cancel,
        );
        assert!(!outcome.healthy);
        assert_eq!(outcome.reason, Some("cancelled".to_string()));
    }

    #[test]
    fn verify_startup_process_exits_after_start() {
        let cancel = AtomicBool::new(false);
        // Simulate: process starts alive, then exits on second check
        let call_count = AtomicBool::new(false);
        let outcome = verify_startup(
            Some("app.exe"),
            Some("app"),
            move |_| {
                if call_count.swap(true, Ordering::SeqCst) {
                    false // second call: process exited
                } else {
                    true // first call: process running
                }
            },
            |_| {},
            |_| {},
            Some(1),
            &cancel,
        );
        assert!(!outcome.healthy);
        assert!(outcome.reason.unwrap().contains("exited"));
    }
}
