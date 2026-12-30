//! Disk space helpers — free bytes on the volume that contains a path.
//!
//! Completes the `preflight` domain logic: the pure comparison lives in
//! `appwatch_core::preflight::check_disk_space_values`, the OS query lives
//! here (the ported module documented this split but the query was never
//! written — disk preflight was effectively a stub).

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::PCWSTR;

/// Free bytes available to the caller on the volume that `path` lives on.
///
/// Pass an EXISTING path (or an existing ancestor) — the query empirically
/// fails on deep nonexistent paths despite the documented parent-walk.
/// Returns `None` when the query fails.
pub fn free_disk_space_bytes(path: &Path) -> Option<u64> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free: u64 = 0;
    // SAFETY: the wide buffer outlives the call; the out-params are stack
    // locals; no references cross the boundary.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR::from_raw(wide.as_ptr()),
            Some(&mut free),
            None,
            None,
        )
    }
    .is_ok();
    ok.then_some(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_volume_reports_free_space() {
        let dir = std::env::temp_dir();
        assert!(free_disk_space_bytes(&dir).is_some_and(|f| f > 0));
    }

    #[test]
    fn system_drive_root_resolves() {
        // The volume root always exists and must answer.
        let root = std::path::Path::new(r"C:\");
        if root.exists() {
            assert!(free_disk_space_bytes(root).is_some_and(|f| f > 0));
        }
    }
}
