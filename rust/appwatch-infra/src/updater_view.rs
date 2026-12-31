//! Pure UI-facing projection types for AppWatch self-update (no `rune-update`
//! dependency — compiled on every target so the UI crate can hold the same
//! type cross-platform). The `rune-update` conversions live in
//! [`crate::updater`] (Windows only).

/// UI projection of `rune_update::machine::View` — what the dialog, toasts
/// and the Settings card render.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdatePhase {
    /// Worker still inspecting the install (first frames only).
    Starting,
    /// This build cannot self-update (unsupported install, policy off).
    Disabled,
    Idle,
    Checking,
    Downloading,
    UpToDate,
    /// Another process put this version in place; it runs next launch.
    Installed,
    /// Downloaded and verified; waiting for "Restart and install".
    Ready,
    /// Only a manual installer download is offered (dev copies).
    DownloadRequired,
    Installing,
    Error,
}

/// Read-only UI projection of an updater snapshot: phase + version + download
/// progress + error, nothing else (mirrors OpenCode's `StateView`).
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateMirror {
    pub phase: UpdatePhase,
    /// Version carried by the phase payload (`Ready(v)`, `Downloading(v)`…).
    pub version: Option<String>,
    /// A newer release currently being staged in the background while this
    /// one stays installed (`Snapshot::staging`).
    pub staging: Option<String>,
    /// `Progress::fraction()` — `Some(0.0..=1.0)` while a download streams.
    pub progress: Option<f32>,
    /// Bytes downloaded so far (only while the step downloads).
    pub downloaded: Option<u64>,
    pub total: Option<u64>,
    /// `View::Error` message, already formatted by the hooks.
    pub error: Option<String>,
}
