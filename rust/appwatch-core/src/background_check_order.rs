//! BackgroundCheckOrder — rate-limit-aware ordering of background check cycle.
//! Ported from C# AppWatch.Core.Domain.BackgroundCheckOrder.
//!
//! Tier 1: apps with known available update (checked before, update pending)
//! Tier 2: apps checked before with settled state (up-to-date / error / pinned)
//! Tier 2 backoff: apps with >=3 consecutive errors (deprioritized)
//! Tier 3: never checked yet (no cached verdict)

use crate::models::{TrackedApp, UpdateStatus};

/// Error backoff threshold — apps with this many consecutive errors are deprioritized.
const ERROR_BACKOFF_THRESHOLD: i32 = 3;

/// Background check order — prioritizes apps for background checking.
pub struct BackgroundCheckOrder;

impl BackgroundCheckOrder {
    /// Prioritize apps for background checking.
    ///
    /// Returns apps sorted by priority:
    /// 1. Apps with available updates (must survive any budget cut)
    /// 2. Apps with settled state (up-to-date, error, pinned)
    /// 3. Apps with high consecutive errors (deprioritized)
    /// 4. Never-checked apps (last in line)
    ///
    /// Order inside a tier is stable (original config order preserved).
    pub fn prioritize(apps: &[TrackedApp]) -> Vec<TrackedApp> {
        let mut tier1 = Vec::new();
        let mut tier2 = Vec::new();
        let mut tier2_backoff = Vec::new();
        let mut tier3 = Vec::new();

        for app in apps {
            match app.last_check_status {
                Some(UpdateStatus::UpdateAvailable) => {
                    tier1.push(app.clone());
                }
                None => {
                    tier3.push(app.clone());
                }
                _ => {
                    // Tier 2: settled state — but deprioritize high consecutive errors
                    if app.last_check_status == Some(UpdateStatus::Error)
                        && app.consecutive_error_count >= ERROR_BACKOFF_THRESHOLD
                    {
                        tier2_backoff.push(app.clone());
                    } else {
                        tier2.push(app.clone());
                    }
                }
            }
        }

        // Combine tiers in order
        let mut result = Vec::with_capacity(apps.len());
        result.extend(tier1);
        result.extend(tier2);
        result.extend(tier2_backoff);
        result.extend(tier3);

        result
    }

    /// Record a check outcome — keeps LastCheckStatus/LastCheckUtc and the
    /// consecutive-error counter in one place so every check flow maintains backoff state.
    ///
    /// Any non-Error outcome resets the counter (one good check clears the backoff).
    pub fn record_outcome(app: &mut TrackedApp, status: UpdateStatus) {
        app.last_check_status = Some(status);
        app.last_check_utc = Some(chrono::Utc::now());

        app.consecutive_error_count = if status == UpdateStatus::Error {
            app.consecutive_error_count + 1
        } else {
            0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSourceOrigin, UpdateKind, UpdateStrategy};

    fn make_app(name: &str, status: Option<UpdateStatus>, error_count: i32) -> TrackedApp {
        let mut app = TrackedApp::new(
            name.to_string(),
            "owner".to_string(),
            "repo".to_string(),
        );
        app.last_check_status = status;
        app.consecutive_error_count = error_count;
        app
    }

    #[test]
    fn test_prioritize_tier1_first() {
        let apps = vec![
            make_app("never_checked", None, 0),
            make_app("update_available", Some(UpdateStatus::UpdateAvailable), 0),
            make_app("up_to_date", Some(UpdateStatus::UpToDate), 0),
        ];

        let result = BackgroundCheckOrder::prioritize(&apps);

        // Update available should be first
        assert_eq!(result[0].name, "update_available");
        // Never checked should be last
        assert_eq!(result[result.len() - 1].name, "never_checked");
    }

    #[test]
    fn test_prioritize_tier2_order() {
        let apps = vec![
            make_app("never_checked", None, 0),
            make_app("up_to_date", Some(UpdateStatus::UpToDate), 0),
            make_app("error_low", Some(UpdateStatus::Error), 1),
            make_app("error_high", Some(UpdateStatus::Error), 5),
        ];

        let result = BackgroundCheckOrder::prioritize(&apps);

        // Tier 2 (up_to_date, error_low) should come before tier2_backoff (error_high)
        let up_to_date_idx = result.iter().position(|a| a.name == "up_to_date").unwrap();
        let error_low_idx = result.iter().position(|a| a.name == "error_low").unwrap();
        let error_high_idx = result.iter().position(|a| a.name == "error_high").unwrap();
        let never_checked_idx = result.iter().position(|a| a.name == "never_checked").unwrap();

        assert!(up_to_date_idx < error_high_idx);
        assert!(error_low_idx < error_high_idx);
        assert!(error_high_idx < never_checked_idx);
    }

    #[test]
    fn test_record_outcome_error_increments() {
        let mut app = make_app("test", None, 0);

        BackgroundCheckOrder::record_outcome(&mut app, UpdateStatus::Error);
        assert_eq!(app.consecutive_error_count, 1);

        BackgroundCheckOrder::record_outcome(&mut app, UpdateStatus::Error);
        assert_eq!(app.consecutive_error_count, 2);

        BackgroundCheckOrder::record_outcome(&mut app, UpdateStatus::Error);
        assert_eq!(app.consecutive_error_count, 3);
    }

    #[test]
    fn test_record_outcome_success_resets() {
        let mut app = make_app("test", Some(UpdateStatus::Error), 5);

        BackgroundCheckOrder::record_outcome(&mut app, UpdateStatus::UpToDate);
        assert_eq!(app.consecutive_error_count, 0);
        assert_eq!(app.last_check_status, Some(UpdateStatus::UpToDate));
    }

    #[test]
    fn test_record_outcome_update_available_resets() {
        let mut app = make_app("test", Some(UpdateStatus::Error), 3);

        BackgroundCheckOrder::record_outcome(&mut app, UpdateStatus::UpdateAvailable);
        assert_eq!(app.consecutive_error_count, 0);
        assert_eq!(app.last_check_status, Some(UpdateStatus::UpdateAvailable));
    }
}
