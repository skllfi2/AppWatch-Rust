//! UpdatePolicy — consent gate for auto-applying updates.
//! Ported from C# AppWatch.Core.Domain.UpdatePolicy.
//!
//! Safe by default: requires the GLOBAL flag, per-app Enabled, AND per-app
//! AutoApplyConsent (trust model — no unattended updates without explicit
//! opt-in for that specific app; user-imported stars entries never auto-apply
//! until the user consents).

use crate::models::{AppConfig, TrackedApp};

/// Determine whether an update should be auto-applied for the given app.
///
/// Returns `true` only when ALL conditions are met:
/// 1. `config.auto_apply_updates` is true (global flag)
/// 2. `app.enabled` is true
/// 3. `app.auto_apply_consent` is true (per-app explicit consent)
/// 4. `app.launch_after_update` is true
pub fn should_auto_apply(config: &AppConfig, app: &TrackedApp) -> bool {
    config.auto_apply_updates && app.enabled && app.auto_apply_consent && app.launch_after_update
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_config() -> AppConfig {
        AppConfig {
            auto_apply_updates: false,
            ..Default::default()
        }
    }

    fn make_app() -> TrackedApp {
        let mut app = TrackedApp::new("Test".to_string(), "o".to_string(), "r".to_string());
        app.enabled = true;
        app.auto_apply_consent = true;
        app.launch_after_update = true;
        app
    }

    #[test]
    fn default_config_auto_apply_false_returns_false() {
        let cfg = make_config();
        let app = make_app();
        assert!(!should_auto_apply(&cfg, &app));
    }

    #[test]
    fn config_true_app_enabled_launch_after_true_returns_true() {
        let mut cfg = make_config();
        cfg.auto_apply_updates = true;
        let app = make_app();
        assert!(should_auto_apply(&cfg, &app));
    }

    #[test]
    fn app_disabled_returns_false() {
        let mut cfg = make_config();
        cfg.auto_apply_updates = true;
        let mut app = make_app();
        app.enabled = false;
        assert!(!should_auto_apply(&cfg, &app));
    }

    #[test]
    fn launch_after_update_false_returns_false() {
        let mut cfg = make_config();
        cfg.auto_apply_updates = true;
        let mut app = make_app();
        app.launch_after_update = false;
        assert!(!should_auto_apply(&cfg, &app));
    }

    #[test]
    fn per_app_consent_off_returns_false_even_with_global_flag() {
        let mut cfg = make_config();
        cfg.auto_apply_updates = true;
        let mut app = make_app();
        app.auto_apply_consent = false;
        assert!(!should_auto_apply(&cfg, &app));
    }

    #[test]
    fn new_app_default_consent_off_never_auto_applies() {
        let mut cfg = make_config();
        cfg.auto_apply_updates = true;
        let fresh = TrackedApp::new("Fresh".to_string(), "o".to_string(), "r".to_string());
        assert!(!fresh.auto_apply_consent); // safe-by-default invariant
        assert!(!should_auto_apply(&cfg, &fresh));
    }

    #[test]
    fn all_flags_off_returns_false() {
        let cfg = make_config();
        let app = make_app();
        // cfg.auto_apply_updates is false by default in make_config
        assert!(!should_auto_apply(&cfg, &app));
    }

    #[test]
    fn config_on_app_off_returns_false() {
        let mut cfg = make_config();
        cfg.auto_apply_updates = true;
        let mut app = make_app();
        app.enabled = false;
        assert!(!should_auto_apply(&cfg, &app));
    }

    #[test]
    fn config_off_app_on_returns_false() {
        let cfg = make_config(); // auto_apply_updates = false
        let app = make_app();    // enabled = true, consent = true
        assert!(!should_auto_apply(&cfg, &app));
    }
}
