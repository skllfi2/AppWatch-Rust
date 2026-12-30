//! Process DPI awareness — must be established BEFORE winit/tao query the
//! monitor scale.
//!
//! tao's `EventLoop::new` asks for `PER_MONITOR_AWARE_V2`, but its monitor
//! scale query (`GetDpiForMonitor` via shcore) is incompatible with V2
//! contexts: the call fails, winit falls back to scale 1.0, and the window
//! opens at its *physical* size on 125–150% displays — everything renders
//! too small and the shell's compact breakpoints misfire. Setting
//! `PER_MONITOR_AWARE` (V1) here keeps `GetDpiForMonitor` working; tao's own
//! `become_dpi_aware()` then no-ops (awareness cannot be re-set) and the
//! window is created at the correct physical size with matching runtime
//! scale.
//!
//! Borrowed from Zapret GUI (same author, same rune stack).

/// Establish per-monitor V1 DPI awareness for this process. Idempotent in
/// effect: the first call wins, later calls (including tao's) fail silently.
pub fn establish_process_dpi_awareness() {
    unsafe {
        use windows::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE, SetProcessDpiAwarenessContext,
        };
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE);
    }
}
