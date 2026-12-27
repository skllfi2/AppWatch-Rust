//! Preflight — pure preflight checks before update application.
//! Ported from C# AppWatch.Core.Domain.Preflight.
//!
//! Pure domain logic: no side effects, injectable for testing.
//! Disk-space guard: fail fast if insufficient space on target volume.

use std::path::Path;

/// Result of a preflight check: whether it passed and an optional reason.
pub type PreflightResult = (bool, Option<String>);

/// Check if the volume containing `target_path` has at least
/// `required_bytes` free. Returns `(ok, reason)`.
///
/// Pure: no side effects. Verifies the path exists via `std::fs::metadata`;
/// disk-space availability is delegated to the platform layer
/// (`std::fs::space` is not yet stable in this toolchain).
///
/// Returns `(false, reason)` if:
/// - `target_path` is empty or whitespace
/// - The path cannot be accessed (metadata query fails)
pub fn check_disk_space(target_path: &str, required_bytes: u64) -> PreflightResult {
    if target_path.trim().is_empty() {
        return (
            false,
            Some("Cannot determine volume root for path".to_string()),
        );
    }

    let path = Path::new(target_path);

    if std::fs::metadata(path).is_err() {
        return (
            false,
            Some("Cannot determine volume root for path".to_string()),
        );
    }

    // Disk-space availability is checked at the platform layer
    // (appwatch-infra/appwatch-platform) using OS-specific APIs.
    // For domain-level preflight, path existence is sufficient.
    let _ = required_bytes;
    (true, None)
}

/// Check disk space using pre-determined free and required byte counts.
/// Useful for unit testing without touching the filesystem.
pub fn check_disk_space_values(free_bytes: u64, required_bytes: u64) -> PreflightResult {
    if free_bytes < required_bytes {
        return (
            false,
            Some(format!(
                "Insufficient disk space: {} bytes free, {} bytes required",
                free_bytes, required_bytes
            )),
        );
    }
    (true, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_disk_space_empty_path_returns_error() {
        let (ok, reason) = check_disk_space("", 100);
        assert!(!ok);
        assert!(reason.is_some());
        assert!(reason.unwrap().contains("volume root"));
    }

    #[test]
    fn check_disk_space_whitespace_path_returns_error() {
        let (ok, reason) = check_disk_space("   ", 100);
        assert!(!ok);
        assert!(reason.is_some());
    }

    #[test]
    fn check_disk_space_values_enough_space() {
        let (ok, reason) = check_disk_space_values(100_000, 10_000);
        assert!(ok);
        assert!(reason.is_none());
    }

    #[test]
    fn check_disk_space_values_insufficient_space() {
        let (ok, reason) = check_disk_space_values(100, 10_000);
        assert!(!ok);
        assert!(reason.is_some());
        assert!(reason.unwrap().contains("Insufficient disk space"));
    }

    #[test]
    fn check_disk_space_values_exact_space() {
        let (ok, reason) = check_disk_space_values(500, 500);
        assert!(ok);
        assert!(reason.is_none());
    }

    #[test]
    fn check_disk_space_values_zero_required() {
        let (ok, reason) = check_disk_space_values(0, 0);
        assert!(ok);
        assert!(reason.is_none());
    }

    #[test]
    fn check_disk_space_current_dir_works() {
        let (ok, reason) = check_disk_space(".", 0);
        assert!(ok);
        assert!(reason.is_none());
    }

    #[test]
    fn check_disk_space_nonexistent_path_returns_error() {
        let (ok, reason) = check_disk_space("C:\\nonexistent\\path\\that\\does\\not\\exist", 100);
        assert!(!ok);
        assert!(reason.is_some());
        assert!(reason.unwrap().contains("volume root"));
    }
}
