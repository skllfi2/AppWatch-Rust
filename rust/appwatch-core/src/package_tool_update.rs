//! PackageToolUpdate — DTO for package tool update information.
//! Ported from C# AppWatch.Core.Domain.PackageToolUpdate.

use crate::console_tool_runner::PackageRunnerType;

/// Package tool update information.
#[derive(Debug, Clone)]
pub struct PackageToolUpdate {
    /// Type of package runner (npm, cargo, etc.)
    pub runner_type: PackageRunnerType,
    /// Name of the package
    pub package_name: String,
    /// Currently installed version
    pub current_version: String,
    /// Available version (if update exists)
    pub available_version: String,
    /// Optional command name (for display purposes)
    pub command_name: Option<String>,
}

impl PackageToolUpdate {
    /// Create a new PackageToolUpdate.
    pub fn new(
        runner_type: PackageRunnerType,
        package_name: impl Into<String>,
        current_version: impl Into<String>,
        available_version: impl Into<String>,
    ) -> Self {
        Self {
            runner_type,
            package_name: package_name.into(),
            current_version: current_version.into(),
            available_version: available_version.into(),
            command_name: None,
        }
    }

    /// Create a new PackageToolUpdate with command name.
    pub fn with_command_name(
        runner_type: PackageRunnerType,
        package_name: impl Into<String>,
        current_version: impl Into<String>,
        available_version: impl Into<String>,
        command_name: impl Into<String>,
    ) -> Self {
        Self {
            runner_type,
            package_name: package_name.into(),
            current_version: current_version.into(),
            available_version: available_version.into(),
            command_name: Some(command_name.into()),
        }
    }

    /// Check if an update is available.
    ///
    /// Returns true if:
    /// - available_version is not empty/whitespace
    /// - available_version differs from current_version (case-insensitive)
    pub fn has_update(&self) -> bool {
        let available = self.available_version.trim();
        if available.is_empty() {
            return false;
        }

        !self.current_version.eq_ignore_ascii_case(available)
    }

    /// Get the version difference description.
    pub fn version_diff(&self) -> String {
        if self.has_update() {
            format!("{} → {}", self.current_version, self.available_version)
        } else {
            format!("{} (up to date)", self.current_version)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_has_update_true() {
        let update = PackageToolUpdate::new(
            PackageRunnerType::Npm,
            "test-package",
            "1.0.0",
            "2.0.0",
        );
        assert!(update.has_update());
    }

    #[test]
    fn test_has_update_false_same_version() {
        let update = PackageToolUpdate::new(
            PackageRunnerType::Npm,
            "test-package",
            "1.0.0",
            "1.0.0",
        );
        assert!(!update.has_update());
    }

    #[test]
    fn test_has_update_false_empty_available() {
        let update = PackageToolUpdate::new(
            PackageRunnerType::Npm,
            "test-package",
            "1.0.0",
            "",
        );
        assert!(!update.has_update());
    }

    #[test]
    fn test_has_update_false_whitespace_available() {
        let update = PackageToolUpdate::new(
            PackageRunnerType::Npm,
            "test-package",
            "1.0.0",
            "   ",
        );
        assert!(!update.has_update());
    }

    #[test]
    fn test_has_update_case_insensitive() {
        let update = PackageToolUpdate::new(
            PackageRunnerType::Npm,
            "test-package",
            "1.0.0",
            "1.0.0",
        );
        assert!(!update.has_update());
    }

    #[test]
    fn test_version_diff_with_update() {
        let update = PackageToolUpdate::new(
            PackageRunnerType::Npm,
            "test-package",
            "1.0.0",
            "2.0.0",
        );
        assert_eq!(update.version_diff(), "1.0.0 → 2.0.0");
    }

    #[test]
    fn test_version_diff_no_update() {
        let update = PackageToolUpdate::new(
            PackageRunnerType::Npm,
            "test-package",
            "1.0.0",
            "1.0.0",
        );
        assert_eq!(update.version_diff(), "1.0.0 (up to date)");
    }

    #[test]
    fn test_with_command_name() {
        let update = PackageToolUpdate::with_command_name(
            PackageRunnerType::Npm,
            "@scope/package",
            "1.0.0",
            "2.0.0",
            "npm",
        );
        assert_eq!(update.command_name, Some("npm".to_string()));
        assert!(update.has_update());
    }
}
