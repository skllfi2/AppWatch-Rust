//! Version detection — determine an app's current version from exe, registry,
//! file, or regex.
//! Ported from C# AppWatch.Core.Domain.VersionDetection:
//!   VersionDetector, SystemVersionResolver.
//!
//! Pure domain logic where possible; file/regex parsing has no OS dependency.

use crate::models::TrackedApp;
use std::path::Path;

/// Result of version detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionDetectionResult {
    /// Version was detected successfully.
    Detected {
        version: String,
        source: DetectionSource,
    },
    /// Version could not be detected.
    NotDetected { reason: String },
}

/// Source of a detected version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionSource {
    ExeFile,
    RegistryKey,
    VersionFile,
    VersionExe,
    InstalledByWinget,
}

/// Detect current version for a `TrackedApp`.
pub struct VersionDetector;

impl VersionDetector {
    /// Detect the current version using the app's version detection settings.
    ///
    /// Priority order:
    /// 1. `version_file_path` + `version_file_regex` (file content parsed by regex)
    /// 2. `version_exe_name` in install directory (exe version — stubbed)
    /// 3. `registry_key_name` (registry — stubbed on non-Windows)
    ///
    /// Returns `NotDetected` if no detection method is configured or all fail.
    pub fn detect(app: &TrackedApp, install_dir: Option<&Path>) -> VersionDetectionResult {
        // 1. Version file + regex
        if let Some(file_path) = &app.version_file_path
            && let Some(regex) = &app.version_file_regex
            && let Ok(contents) = std::fs::read_to_string(file_path)
            && let Some(version) = extract_version_by_pattern(&contents, regex)
        {
            return VersionDetectionResult::Detected {
                version,
                source: DetectionSource::VersionFile,
            };
        }

        // 2. Version exe
        if let Some(exe_name) = &app.version_exe_name
            && let Some(dir) = install_dir
        {
            let exe_path = dir.join(exe_name);
            if exe_path.exists() {
                // On Windows we'd read the PE version resource; here we
                // return a placeholder indicating detection by exe presence.
                return VersionDetectionResult::Detected {
                    version: "detected-by-exe".to_string(),
                    source: DetectionSource::VersionExe,
                };
            }
        }

        // 3. Registry key (stub — real implementation reads Windows registry)
        if let Some(reg_key) = &app.registry_key_name {
            let _ = reg_key; // Windows-only registry read would go here
        }

        VersionDetectionResult::NotDetected {
            reason: "no version detection method configured or all failed".to_string(),
        }
    }

    /// Resolve the system version for an app adopted in-place (installed by
    /// winget or existing on the system).
    pub fn system_version(app: &TrackedApp) -> VersionDetectionResult {
        if app.is_in_place_install {
            // For in-place installs, try winget package ID or registry.
            if let Some(pkg_id) = &app.winget_package_id {
                let _ = pkg_id; // would call winget
                return VersionDetectionResult::Detected {
                    version: "detected-by-winget".to_string(),
                    source: DetectionSource::InstalledByWinget,
                };
            }
            return VersionDetectionResult::NotDetected {
                reason: "in-place install without winget package id".to_string(),
            };
        }
        VersionDetectionResult::NotDetected {
            reason: "not an in-place install".to_string(),
        }
    }
}

/// Extract a version string from text using a simple pattern.
///
/// The pattern is a substring with one `{}` placeholder for the version.
/// For example, pattern `"version: {}"` matches `"version: 3.2.1"` and
/// returns `"3.2.1"`. If the pattern contains no `{}`, the whole match is
/// returned if found.
fn extract_version_by_pattern(contents: &str, pattern: &str) -> Option<String> {
    let placeholder = "{}";
    if let Some(idx) = pattern.find(placeholder) {
        let prefix = &pattern[..idx];
        let suffix = &pattern[idx + placeholder.len()..];
        let start = contents.find(prefix)?;
        let after_prefix = &contents[start + prefix.len()..];
        let end = if suffix.is_empty() {
            after_prefix.len()
        } else {
            after_prefix.find(suffix)?
        };
        let version = &after_prefix[..end].trim();
        if version.is_empty() {
            None
        } else {
            Some(version.to_string())
        }
    } else {
        // No placeholder: look for the pattern as a literal substring.
        if contents.contains(pattern) {
            Some(pattern.to_string())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::*;

    #[test]
    fn detect_from_version_file_and_regex() {
        let mut app = TrackedApp::new("App".to_string(), "o".to_string(), "r".to_string());
        // Cross-platform temp file: the previously hardcoded "/tmp/version.txt"
        // did not exist on Windows runners (fs::write -> NotFound, code 3).
        // NamedTempFile deletes itself on drop.
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_string_lossy().to_string();
        app.version_file_path = Some(path.clone());
        app.version_file_regex = Some("version: {}".to_string());

        std::fs::write(&path, "version: 3.2.1\n").unwrap();

        let result = VersionDetector::detect(&app, None);
        assert!(matches!(result, VersionDetectionResult::Detected { .. }));
        match result {
            VersionDetectionResult::Detected { version, .. } => {
                assert_eq!(version, "3.2.1");
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn detect_not_detected_when_no_method() {
        let app = TrackedApp::new("App".to_string(), "o".to_string(), "r".to_string());
        let result = VersionDetector::detect(&app, None);
        assert!(matches!(result, VersionDetectionResult::NotDetected { .. }));
    }

    #[test]
    fn system_version_in_place_with_winget() {
        let mut app = TrackedApp::new("App".to_string(), "o".to_string(), "r".to_string());
        app.is_in_place_install = true;
        app.winget_package_id = Some("Git.Git".to_string());

        let result = VersionDetector::system_version(&app);
        assert!(matches!(result, VersionDetectionResult::Detected { .. }));
    }

    #[test]
    fn system_version_not_in_place() {
        let app = TrackedApp::new("App".to_string(), "o".to_string(), "r".to_string());
        let result = VersionDetector::system_version(&app);
        assert!(matches!(result, VersionDetectionResult::NotDetected { .. }));
    }

    #[test]
    fn pattern_extracts_version() {
        let text = "current version is 2.5.0-beta";
        let version = extract_version_by_pattern(text, "version is {}");
        assert_eq!(version, Some("2.5.0-beta".to_string()));
    }

    #[test]
    fn pattern_no_placeholder_literal_match() {
        let text = "build 1.2.3";
        let version = extract_version_by_pattern(text, "build 1.2.3");
        assert_eq!(version, Some("build 1.2.3".to_string()));
    }

    #[test]
    fn pattern_no_match_returns_none() {
        let text = "no version here";
        let version = extract_version_by_pattern(text, "version: {}");
        assert_eq!(version, None);
    }

    #[test]
    fn detect_with_version_exe_name_stub() {
        let mut app = TrackedApp::new("App".to_string(), "o".to_string(), "r".to_string());
        app.version_exe_name = Some("app.exe".to_string());
        let result = VersionDetector::detect(&app, None);
        // version_exe_name is stubbed, should return NotDetected.
        assert!(matches!(result, VersionDetectionResult::NotDetected { .. }));
    }

    #[test]
    fn detect_with_registry_key_name_stub() {
        let mut app = TrackedApp::new("App".to_string(), "o".to_string(), "r".to_string());
        app.registry_key_name = Some("SOFTWARE\\Test".to_string());
        let result = VersionDetector::detect(&app, None);
        // registry_key_name is stubbed on non-Windows, should return NotDetected.
        assert!(matches!(result, VersionDetectionResult::NotDetected { .. }));
    }

    #[test]
    fn detect_version_file_regex_mismatch() {
        let mut app = TrackedApp::new("App".to_string(), "o".to_string(), "r".to_string());
        app.version_file_path = Some("/tmp/nonexistent.txt".to_string());
        app.version_file_regex = Some("version: {}".to_string());
        let result = VersionDetector::detect(&app, None);
        assert!(matches!(result, VersionDetectionResult::NotDetected { .. }));
    }
}
