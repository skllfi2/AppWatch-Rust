//! UpdateErrorHints — human-readable hints for update errors.
//! Ported from C# AppWatch.Core.Domain.UpdateErrorHints.
//!
//! Pure domain logic: maps error types/codes to user-friendly hint strings.

/// Generate a user-friendly hint for a download error.
pub fn download_error_hint(detail: &str) -> String {
    let lower = detail.to_lowercase();
    if lower.contains("timeout") || lower.contains("timed out") {
        return "The download timed out. Check your internet connection and try again.".to_string();
    }
    if lower.contains("404") || lower.contains("not found") {
        return "The requested release file was not found on the server.".to_string();
    }
    if lower.contains("401") || lower.contains("403") || lower.contains("unauthorized") {
        return "Access to the download was denied. Check your GitHub PAT or repository permissions.".to_string();
    }
    if lower.contains("network") || lower.contains("connection") || lower.contains("unreachable") {
        return "Network error: unable to reach the download server. Check your internet connection.".to_string();
    }
    if lower.contains("rate limit") || lower.contains("api rate") {
        return "GitHub API rate limit reached. Wait a moment before checking again, or configure a GitHub PAT.".to_string();
    }
    format!("Download failed: {detail}")
}

/// Generate a user-friendly hint for a SHA-256 digest mismatch.
pub fn digest_mismatch_hint(expected: &str, actual: &str) -> String {
    format!(
        "SHA-256 verification failed: the downloaded file's digest ({actual}) \
         does not match the expected digest ({expected}). The file may be corrupted or tampered with."
    )
}

/// Generate a user-friendly hint for an installer trust failure.
pub fn installer_trust_hint(reason: &str, allow_unsigned: bool) -> String {
    if allow_unsigned {
        return format!(
            "Installer trust check failed ({reason}), but unsigned installers are allowed for this app."
        );
    }
    format!(
        "Installer trust check failed: {reason}. The installer will not be launched unless it is signed by a trusted certificate."
    )
}

/// Generate a user-friendly hint for an update gate conflict.
pub fn update_gate_hint(app_name: &str) -> String {
    format!(
        "An update for \"{app_name}\" is already in progress. Please wait for it to complete before checking again."
    )
}

/// Generate a user-friendly hint for no matching asset.
pub fn no_matching_asset_hint(app_name: &str, arch: &str) -> String {
    format!(
        "No release asset compatible with architecture \"{arch}\" was found for \"{app_name}\"."
    )
}

/// Generate a user-friendly hint for a pinned/skipped version.
pub fn pinned_version_hint(app_name: &str) -> String {
    format!(
        "Updates for \"{app_name}\" are pinned or skipped. Unpin or unskip the version to receive updates."
    )
}

/// Generate a user-friendly hint for a process stop failure.
pub fn process_stop_hint(process_name: &str) -> String {
    format!(
        "Could not stop the running process \"{process_name}\". Close the application manually and try again."
    )
}

/// Generate a user-friendly hint for insufficient disk space.
pub fn disk_space_hint(free_bytes: u64, required_bytes: u64) -> String {
    format!(
        "Insufficient disk space: {} bytes free, {} bytes required. Free up space and try again.",
        free_bytes, required_bytes
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_error_hint_timeout() {
        let hint = download_error_hint("connection timed out after 30s");
        assert!(hint.contains("timed out"));
        assert!(hint.contains("internet"));
    }

    #[test]
    fn download_error_hint_404() {
        let hint = download_error_hint("404 Not Found");
        assert!(hint.contains("not found"));
    }

    #[test]
    fn download_error_hint_rate_limit() {
        let hint = download_error_hint("API rate limit exceeded");
        assert!(hint.contains("rate limit"));
        assert!(hint.contains("PAT"));
    }

    #[test]
    fn download_error_hint_generic() {
        let hint = download_error_hint("some unknown error");
        assert!(hint.contains("Download failed"));
        assert!(hint.contains("some unknown error"));
    }

    #[test]
    fn digest_mismatch_hint_contains_digests() {
        let hint = digest_mismatch_hint("abc123", "def456");
        assert!(hint.contains("abc123"));
        assert!(hint.contains("def456"));
        assert!(hint.contains("SHA-256"));
    }

    #[test]
    fn installer_trust_hint_allows_unsigned() {
        let hint = installer_trust_hint("invalid signature", true);
        assert!(hint.contains("unsigned installers are allowed"));
    }

    #[test]
    fn installer_trust_hint_blocks_unsigned() {
        let hint = installer_trust_hint("invalid signature", false);
        assert!(!hint.contains("allowed"));
        assert!(hint.contains("trusted certificate"));
    }

    #[test]
    fn update_gate_hint_contains_app_name() {
        let hint = update_gate_hint("MyApp");
        assert!(hint.contains("MyApp"));
        assert!(hint.contains("already in progress"));
    }

    #[test]
    fn no_matching_asset_hint_contains_arch() {
        let hint = no_matching_asset_hint("MyApp", "x64");
        assert!(hint.contains("MyApp"));
        assert!(hint.contains("x64"));
    }

    #[test]
    fn pinned_version_hint_contains_app_name() {
        let hint = pinned_version_hint("MyApp");
        assert!(hint.contains("MyApp"));
    }

    #[test]
    fn process_stop_hint_contains_process_name() {
        let hint = process_stop_hint("notepad.exe");
        assert!(hint.contains("notepad.exe"));
    }

    #[test]
    fn disk_space_hint_contains_bytes() {
        let hint = disk_space_hint(1000, 5000);
        assert!(hint.contains("1000"));
        assert!(hint.contains("5000"));
    }
}
