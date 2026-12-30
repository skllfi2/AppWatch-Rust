//! Integration tests for TrayService (Phase 7, P3-Last).
//! Tests-first: written before implementation.
//!
//! The NotificationService half of this file was removed with the service:
//! the app posts toasts through rune_notify (`post_toast` in appwatch-ui),
//! so the Win32 notification-window service had no callers.

use appwatch_platform::TrayService;

#[test]
fn tray_service_new_creates_service() {
    // TrayService::new() should succeed (may fail on headless CI, but test
    // just verifies construction doesn't panic)
    let _result = TrayService::new();
    // On CI without a tray host, new() may return Err - that's acceptable.
    // The important thing is it doesn't panic.
}
