//! Minimal COM initialization guard shared by Windows shell services.
//!
//! Shell COM objects (`IShellLinkW`, `IFileOpenDialog`) require the calling
//! thread to be initialized. Each public service call is short-lived, so it
//! initializes COM for its duration and uninitializes it on drop.

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

/// RAII guard for a single-threaded COM apartment.
pub(crate) struct ComGuard {
    should_uninitialize: bool,
}

impl ComGuard {
    pub(crate) fn new() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // S_OK / S_FALSE: COM is initialized for this thread and must be
        // balanced with CoUninitialize. RPC_E_CHANGED_MODE means another
        // apartment model is already active: COM is still usable, but this
        // call must not be balanced.
        Self {
            should_uninitialize: hr.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninitialize {
            unsafe { CoUninitialize() };
        }
    }
}
