//! Winget service — invoke the Windows Winget CLI to list and upgrade packages.
//! Ported from C# AppWatch.Infrastructure.WingetService.
//!
//! Parses winget command output and maps exit codes to domain-relevant
//! errors (catalog broken, already installed, not found).

use thiserror::Error;

/// Errors from Winget operations.
#[derive(Debug, Error)]
pub enum WingetError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Winget command failed: {0}")]
    CommandFailed(String),

    #[error("Winget parse error: {0}")]
    ParseError(String),

    #[error("Package not found: {package_id}")]
    NotFound { package_id: String },

    #[error("Package already installed: {package_id}")]
    AlreadyInstalled { package_id: String },

    #[error("Winget catalog is broken")]
    CatalogBroken,
}

pub type WingetResult<T> = Result<T, WingetError>;

/// Exit codes returned by winget.exe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WingetExitCode {
    Success = 0,
    AlreadyInstalled = 1,
    NotFound = 2,
    Cancelled = 3,
    CatalogBroken = 4,
    InvalidArguments = 5,
    Unknown = 99,
}

impl From<i32> for WingetExitCode {
    fn from(code: i32) -> Self {
        match code {
            0 => WingetExitCode::Success,
            1 => WingetExitCode::AlreadyInstalled,
            2 => WingetExitCode::NotFound,
            3 => WingetExitCode::Cancelled,
            4 => WingetExitCode::CatalogBroken,
            5 => WingetExitCode::InvalidArguments,
            _ => WingetExitCode::Unknown,
        }
    }
}

/// A winget package available for upgrade.
#[derive(Debug, Clone)]
pub struct WingetPackage {
    pub package_id: String,
    pub name: String,
    pub current_version: Option<String>,
    pub available_version: Option<String>,
}

/// Winget service — wraps the winget.exe CLI.
pub struct WingetService;

impl WingetService {
    pub fn new() -> Self {
        Self
    }

    /// Check if winget is available on the system.
    pub fn is_available(&self) -> bool {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        cmd.arg("--version").output().is_ok()
    }

    /// List available upgrades: `winget upgrade --accept-package-agreements`.
    pub fn get_upgrades_async(&self) -> WingetResult<Vec<WingetPackage>> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args([
                "upgrade",
                "--accept-package-agreements",
                "--source",
                "winget",
            ])
            .output()
            .map_err(WingetError::Io)?;

        let exit_code = WingetExitCode::from(output.status.code().unwrap_or(99));

        match exit_code {
            WingetExitCode::CatalogBroken => {
                return Err(WingetError::CatalogBroken);
            }
            WingetExitCode::Success | WingetExitCode::Unknown => {}
            _ => {
                return Err(WingetError::CommandFailed(format!(
                    "winget upgrade exited with code {:?}",
                    exit_code
                )));
            }
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        self.parse_upgrades(&stdout)
    }

    /// Upgrade a single package: `winget upgrade <package_id> --accept-package-agreements`.
    pub fn upgrade_package_async(&self, package_id: &str) -> WingetResult<WingetExitCode> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args([
                "upgrade",
                package_id,
                "--accept-package-agreements",
                "--source",
                "winget",
            ])
            .output()
            .map_err(WingetError::Io)?;

        let exit_code = WingetExitCode::from(output.status.code().unwrap_or(99));

        match exit_code {
            WingetExitCode::Success => Ok(WingetExitCode::Success),
            WingetExitCode::AlreadyInstalled => Err(WingetError::AlreadyInstalled {
                package_id: package_id.to_string(),
            }),
            WingetExitCode::NotFound => Err(WingetError::NotFound {
                package_id: package_id.to_string(),
            }),
            WingetExitCode::CatalogBroken => Err(WingetError::CatalogBroken),
            _ => Err(WingetError::CommandFailed(format!(
                "winget upgrade exited with code {:?}",
                exit_code
            ))),
        }
    }

    /// Search for a package: `winget search <query>`.
    pub fn search_async(&self, query: &str) -> WingetResult<Vec<WingetPackage>> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args(["search", query, "--source", "winget"])
            .output()
            .map_err(WingetError::Io)?;

        let exit_code = WingetExitCode::from(output.status.code().unwrap_or(99));
        match exit_code {
            WingetExitCode::CatalogBroken => {
                return Err(WingetError::CatalogBroken);
            }
            WingetExitCode::Success | WingetExitCode::NotFound | WingetExitCode::Unknown => {}
            _ => {
                return Err(WingetError::CommandFailed(format!(
                    "winget search exited with code {:?}",
                    exit_code
                )));
            }
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        self.parse_upgrades(&stdout)
    }

    /// Install a package: `winget install <package_id> --accept-package-agreements`.
    pub fn install_async(&self, package_id: &str) -> WingetResult<WingetExitCode> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args([
                "install",
                package_id,
                "--accept-package-agreements",
                "--source",
                "winget",
            ])
            .output()
            .map_err(WingetError::Io)?;

        let exit_code = WingetExitCode::from(output.status.code().unwrap_or(99));

        match exit_code {
            WingetExitCode::Success => Ok(WingetExitCode::Success),
            WingetExitCode::AlreadyInstalled => Err(WingetError::AlreadyInstalled {
                package_id: package_id.to_string(),
            }),
            WingetExitCode::CatalogBroken => Err(WingetError::CatalogBroken),
            _ => Err(WingetError::CommandFailed(format!(
                "winget install exited with code {:?}",
                exit_code
            ))),
        }
    }

    /// Uninstall a package: `winget uninstall <package_id>`.
    pub fn uninstall_async(&self, package_id: &str) -> WingetResult<WingetExitCode> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args(["uninstall", package_id])
            .output()
            .map_err(WingetError::Io)?;

        let exit_code = WingetExitCode::from(output.status.code().unwrap_or(99));

        match exit_code {
            WingetExitCode::Success => Ok(WingetExitCode::Success),
            WingetExitCode::NotFound => Err(WingetError::NotFound {
                package_id: package_id.to_string(),
            }),
            WingetExitCode::CatalogBroken => Err(WingetError::CatalogBroken),
            _ => Err(WingetError::CommandFailed(format!(
                "winget uninstall exited with code {:?}",
                exit_code
            ))),
        }
    }

    // ── private helpers ──────────────────────────────────────────────

    /// Parse winget upgrade output lines into WingetPackage entries.
    ///
    /// winget output format (simplified):
    ///   Name                            Id                           Version      Available  Source
    ///   ========================================================================
    ///   Git                             Git.Git                      2.45.0       2.46.0     winget
    ///
    /// Lines starting with "Name" or "===" are skipped.
    fn parse_upgrades(&self, output: &str) -> WingetResult<Vec<WingetPackage>> {
        let mut packages = Vec::new();

        for line in output.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with("Name")
                || trimmed.starts_with("===")
                || trimmed.starts_with("No packages")
            {
                continue;
            }

            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() < 5 {
                continue;
            }

            // Winget columns: Name, Id, Version, Available, Source
            // Name may contain spaces, so we take the last 4 columns as fixed.
            let len = parts.len();
            let _source = parts[len - 1];
            let available = parts[len - 2];
            let version = parts[len - 3];
            let id = parts[len - 4];
            let name = parts[..len - 4].join(" ");

            packages.push(WingetPackage {
                package_id: id.to_string(),
                name,
                current_version: if version == "-" {
                    None
                } else {
                    Some(version.to_string())
                },
                available_version: if available == "-" {
                    None
                } else {
                    Some(available.to_string())
                },
            });
        }

        Ok(packages)
    }
}

impl Default for WingetService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_mapping() {
        assert_eq!(WingetExitCode::from(0), WingetExitCode::Success);
        assert_eq!(WingetExitCode::from(1), WingetExitCode::AlreadyInstalled);
        assert_eq!(WingetExitCode::from(2), WingetExitCode::NotFound);
        assert_eq!(WingetExitCode::from(3), WingetExitCode::Cancelled);
        assert_eq!(WingetExitCode::from(4), WingetExitCode::CatalogBroken);
        assert_eq!(WingetExitCode::from(5), WingetExitCode::InvalidArguments);
        assert_eq!(WingetExitCode::from(99), WingetExitCode::Unknown);
        assert_eq!(WingetExitCode::from(42), WingetExitCode::Unknown);
    }

    #[test]
    fn parse_upgrades_basic() {
        let output = r"
Name                            Id                           Version      Available  Source
================================================================================
Git                             Git.Git                      2.45.0       2.46.0     winget
PowerShell                      Microsoft.PowerShell         7.4.0        7.4.1        winget
";
        let svc = WingetService::new();
        let pkgs = svc.parse_upgrades(output).unwrap();
        assert_eq!(pkgs.len(), 2);
        assert_eq!(pkgs[0].package_id, "Git.Git");
        assert_eq!(pkgs[0].name, "Git");
        assert_eq!(pkgs[0].current_version, Some("2.45.0".to_string()));
        assert_eq!(pkgs[0].available_version, Some("2.46.0".to_string()));
        assert_eq!(pkgs[1].package_id, "Microsoft.PowerShell");
        assert_eq!(pkgs[1].name, "PowerShell");
    }

    #[test]
    fn parse_upgrades_skips_header() {
        let output = "No packages found.";
        let svc = WingetService::new();
        let pkgs = svc.parse_upgrades(output).unwrap();
        assert!(pkgs.is_empty());
    }

    #[test]
    fn parse_upgrades_empty() {
        let svc = WingetService::new();
        let pkgs = svc.parse_upgrades("").unwrap();
        assert!(pkgs.is_empty());
    }

    #[test]
    fn parse_upgrades_dash_means_none() {
        let svc = WingetService::new();
        let output = "Name                            Id                           Version      Available  Source\n\
                      ========================================================================\n\
                      App                             App.Id                         -            1.0.0      winget";
        let pkgs = svc.parse_upgrades(output).unwrap();
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0].current_version, None);
        assert_eq!(pkgs[0].available_version, Some("1.0.0".to_string()));
    }
}
