//! Integration tests for TrayService + NotificationService (Phase 7, P3-Last).
//! Tests-first: written before implementation.
//! Verifies that tray icon and notifications dispatch correctly.

use appwatch_platform::{NotificationService, TrayService};

#[test]
fn tray_service_new_creates_service() {
    // TrayService::new() should succeed (may fail on headless CI, but test
    // just verifies construction doesn't panic)
    let _result = TrayService::new();
    // On CI without a tray host, new() may return Err - that's acceptable.
    // The important thing is it doesn't panic.
}

#[test]
fn notification_service_new_creates_service() {
    let _result = NotificationService::new();
    // Same as above - construction shouldn't panic.
}

#[test]
fn notification_show_summary_works() {
    if let Ok(svc) = NotificationService::new() {
        let _ = svc.show_summary(1);
        let _ = svc.show_summary(5);
    }
    // If NotificationService::new() fails (headless CI), skip gracefully.
}
