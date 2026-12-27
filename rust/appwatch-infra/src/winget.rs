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

    /// List available upgrades: `winget upgrade --disable-interactivity --accept-source-agreements`.
    ///
    /// NOTE: do NOT add `--accept-package-agreements` to the listing command —
    /// winget v1.30 misparses it as an ambiguous query and dumps "Multiple
    /// installed packages found matching input criteria" plus the full list of
    /// installed apps (Name/Id only), which the parser then rejects.
    /// `--include-unknown` is also omitted on purpose: it lists packages whose
    /// installed version winget cannot determine (perpetual false upgrades);
    /// the C# original compensated with WingetUpgradeFilter, which is not wired
    /// here, so we simply exclude them.
    pub fn get_upgrades_async(&self) -> WingetResult<Vec<WingetPackage>> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args(["upgrade", "--disable-interactivity", "--accept-source-agreements"])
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

    /// Upgrade a single package: `winget upgrade --id <package_id> --exact …`.
    ///
    /// `--id … --exact` is mandatory: a positional package id is a fuzzy query
    /// that can match several installed packages and abort with "Multiple
    /// installed packages found matching input criteria".
    pub fn upgrade_package_async(&self, package_id: &str) -> WingetResult<WingetExitCode> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args([
                "upgrade",
                "--id",
                package_id,
                "--exact",
                "--include-unknown",
                "--disable-interactivity",
                "--accept-source-agreements",
                "--accept-package-agreements",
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
            .args([
                "search",
                query,
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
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

        // Search output has a different column layout (Match marker between
        // version and source) — parse it with the dedicated structural parser.
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(appwatch_core::winget_parser::parse_winget_search(&stdout)
            .into_iter()
            .map(|r| WingetPackage {
                package_id: r.package_id,
                name: r.name,
                current_version: Some(r.version),
                available_version: None,
            })
            .collect())
    }

    /// Install a package: `winget install --id <package_id> --exact …`.
    pub fn install_async(&self, package_id: &str) -> WingetResult<WingetExitCode> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args([
                "install",
                "--id",
                package_id,
                "--exact",
                "--silent",
                "--accept-source-agreements",
                "--accept-package-agreements",
                "--disable-interactivity",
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

    /// Uninstall a package: `winget uninstall --id <package_id> --exact …`.
    pub fn uninstall_async(&self, package_id: &str) -> WingetResult<WingetExitCode> {
        let mut cmd = appwatch_core::process_utils::hidden_command("winget");
        let output = cmd
            .args([
                "uninstall",
                "--id",
                package_id,
                "--exact",
                "--silent",
                "--disable-interactivity",
                "--accept-source-agreements",
            ])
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

    /// Parse winget upgrade output into WingetPackage entries.
    ///
    /// Delegates to the structural parser in `appwatch_core::winget_parser`
    /// (ported from C# WingetOutputParser): rows are validated by Id/version
    /// shape, so error dumps ("Multiple installed packages found…") and
    /// summary lines ("1 upgrades available.") never become fake upgrades.
    fn parse_upgrades(&self, output: &str) -> WingetResult<Vec<WingetPackage>> {
        Ok(appwatch_core::winget_parser::parse_winget_upgrades(output)
            .into_iter()
            .map(|p| WingetPackage {
                package_id: p.package_id,
                name: p.name,
                current_version: p.current_version,
                available_version: p.available_version,
            })
            .collect())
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

    #[test]
    fn parse_upgrades_rejects_ambiguous_match_dump() {
        // Regression (real bug): `winget upgrade --accept-package-agreements`
        // on winget v1.30 prints an ambiguous-match error plus the full list
        // of installed packages (Name/Id columns). The UI showed every
        // installed app as an "upgrade". The structural parser must reject
        // all of it.
        let svc = WingetService::new();
        let output = "Multiple installed packages found matching input criteria. Please refine the input.\n\
                      Name                                                       Id\n\
                      -----------------------------------------------------------------------------------------------\n\
                      Denuvo Anti-Cheat                                          ARP\\Machine\\X64\\Denuvo Anti-Cheat\n\
                      GBT_Dynamic_Lighting_Lib_UC 25.07.21.01                    ARP\\Machine\\X64\\GBT_Dynamic_Lighting_Lib_UC\n\
                      Microsoft Visual C++ 2010 x64 Redistributable              Microsoft.VCRedist.2010.x64\n\
                      Git                                                        Git.Git\n\
                      NVIDIA App 11.0.9.603                                      ARP\\Machine\\X64\\{B2FE1952-0186-46C3-BAEC-A80AA35AC5B8}_Display.NvApp\n";
        let pkgs = svc.parse_upgrades(output).unwrap();
        assert!(pkgs.is_empty(), "got: {pkgs:?}");
    }

    #[test]
    fn parse_upgrades_real_winget_output() {
        // Real winget v1.30 output (dashes separator, trailing summary line).
        let svc = WingetService::new();
        let output = "Name                                   Id             Version     Available    Source\n\
                      -------------------------------------------------------------------------------------\n\
                      Яндекс Браузер с Алисой AI (All Users) Yandex.Browser 26.11.3.960 26.12.1.2556 winget\n\
                      1 upgrades available.\n";
        let pkgs = svc.parse_upgrades(output).unwrap();
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0].package_id, "Yandex.Browser");
        assert_eq!(pkgs[0].name, "Яндекс Браузер с Алисой AI (All Users)");
        assert_eq!(pkgs[0].current_version, Some("26.11.3.960".to_string()));
        assert_eq!(pkgs[0].available_version, Some("26.12.1.2556".to_string()));
    }
}
