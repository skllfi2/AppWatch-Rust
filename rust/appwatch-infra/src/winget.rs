//! Winget service — invoke the Windows Winget CLI to list and upgrade packages.
//! Ported from C# AppWatch.Infrastructure.WingetService.
//!
//! Parses winget command output and maps exit codes to domain-relevant
//! errors (catalog broken, already installed). Winget exit codes are
//! HRESULTs, not small integers — the constants below are verified against
//! the C# original.

use thiserror::Error;

// ── winget exit codes (HRESULTs), verified against C# WingetService ────

/// APPINSTALLER_CLI_ERROR_PACKAGE_ALREADY_INSTALLED
const EXIT_ALREADY_INSTALLED: i32 = 0x8A150041u32 as i32;
/// E_INVALIDARG — winget's catalog data is broken (e.g. overlapping version
/// ranges, winget-cli#6613): `upgrade`/`list` die during package correlation
/// for ALL users until the CDN data is fixed.
const EXIT_CATALOG_BROKEN: i32 = 0x80070057u32 as i32;
/// Package requires an explicit install location (e.g. Blizzard.BattleNet).
const EXIT_LOCATION_REQUIRED: i32 = 0x8A15005Fu32 as i32;
/// ERROR_INTERNET_TIMEOUT
const EXIT_TRANSIENT_TIMEOUT: i32 = 0x80072EE2u32 as i32;
/// ERROR_INTERNET_SECURITY_CHANNEL_ERROR
const EXIT_TRANSIENT_CHANNEL: i32 = 0x80072F7Du32 as i32;

/// Errors from Winget operations.
#[derive(Debug, Error)]
pub enum WingetError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Winget command failed: {0}")]
    CommandFailed(String),

    #[error("Winget parse error: {0}")]
    ParseError(String),

    #[error("Package already installed: {package_id}")]
    AlreadyInstalled { package_id: String },

    #[error("Winget catalog is broken (winget-cli#6613)")]
    CatalogBroken,
}

pub type WingetResult<T> = Result<T, WingetError>;

/// Classification of a winget process exit code.
///
/// The raw code is preserved at call sites for error messages; anything not
/// in the verified set maps to [`WingetExitCode::Unknown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WingetExitCode {
    Success,
    AlreadyInstalled,
    CatalogBroken,
    LocationRequired,
    TransientTimeout,
    TransientChannelError,
    Unknown,
}

impl WingetExitCode {
    /// Classify a raw process exit code (winget returns HRESULTs).
    pub fn from_exit_code(code: i32) -> Self {
        match code {
            0 => WingetExitCode::Success,
            EXIT_ALREADY_INSTALLED => WingetExitCode::AlreadyInstalled,
            EXIT_CATALOG_BROKEN => WingetExitCode::CatalogBroken,
            EXIT_LOCATION_REQUIRED => WingetExitCode::LocationRequired,
            EXIT_TRANSIENT_TIMEOUT => WingetExitCode::TransientTimeout,
            EXIT_TRANSIENT_CHANNEL => WingetExitCode::TransientChannelError,
            _ => WingetExitCode::Unknown,
        }
    }

    /// Human-readable description of a raw exit code for error messages,
    /// e.g. `0x8A15005F (location required)`.
    pub fn describe(raw: i32) -> String {
        let name = match WingetExitCode::from_exit_code(raw) {
            WingetExitCode::Success => "success",
            WingetExitCode::AlreadyInstalled => "already installed",
            WingetExitCode::CatalogBroken => "catalog broken",
            WingetExitCode::LocationRequired => "location required",
            WingetExitCode::TransientTimeout => "transient timeout",
            WingetExitCode::TransientChannelError => "transient channel error",
            WingetExitCode::Unknown => "unknown",
        };
        format!("{:#010X} ({name})", raw as u32)
    }
}

impl From<i32> for WingetExitCode {
    fn from(code: i32) -> Self {
        WingetExitCode::from_exit_code(code)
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
    ///
    /// Exit-code handling mirrors C#: only a broken catalog is a hard error;
    /// any other exit code falls through to the structural parser, which
    /// rejects junk ("No packages found.", ambiguous-match dumps).
    pub fn get_upgrades_async(&self) -> WingetResult<Vec<WingetPackage>> {
        let (raw, stdout) = run_winget(&[
            "upgrade",
            "--disable-interactivity",
            "--accept-source-agreements",
        ])?;

        if WingetExitCode::from_exit_code(raw) == WingetExitCode::CatalogBroken {
            return Err(WingetError::CatalogBroken);
        }

        let mut packages = self.parse_upgrades(&stdout)?;
        // Never offer winget's own engine as an upgrade target (see
        // `is_winget_self`): upgrading it through winget swaps the MSIX the
        // running CLI lives in and can leave the tool half-updated.
        packages.retain(|p| !is_winget_self(&p.package_id));
        Ok(packages)
    }

    /// Currently registered version of one package:
    /// `winget list --id <id> --exact …`.
    ///
    /// Used to verify that an upgrade really landed — winget can exit 0
    /// without completing an MSIX deployment (the App Installer
    /// half-update), and trusting the exit code alone reported phantom
    /// successes. `Ok(None)` when the package is absent, the query fails,
    /// or the row has no version.
    pub fn installed_version(&self, package_id: &str) -> WingetResult<Option<String>> {
        let (raw, stdout) = run_winget(&[
            "list",
            "--id",
            package_id,
            "--exact",
            "--disable-interactivity",
            "--accept-source-agreements",
        ])?;

        if WingetExitCode::from_exit_code(raw) != WingetExitCode::Success {
            return Ok(None);
        }

        Ok(appwatch_core::winget_parser::parse_winget_upgrades(&stdout)
            .into_iter()
            .next()
            .and_then(|p| p.current_version))
    }

    /// Upgrade a single package: `winget upgrade --id <package_id> --exact …`.
    ///
    /// `--id … --exact` is mandatory: a positional package id is a fuzzy query
    /// that can match several installed packages and abort with "Multiple
    /// installed packages found matching input criteria".
    ///
    /// `package_name` (the display name, when known) enables the C# retry for
    /// `0x8A15005F` (package requires an explicit install location, e.g.
    /// Blizzard.BattleNet): the install location is looked up in Add/Remove
    /// Programs and the upgrade is retried with `--location`.
    pub fn upgrade_package_async(
        &self,
        package_id: &str,
        package_name: Option<&str>,
    ) -> WingetResult<WingetExitCode> {
        let mut args: Vec<String> = vec![
            "upgrade".to_string(),
            "--id".to_string(),
            package_id.to_string(),
            "--exact".to_string(),
            "--include-unknown".to_string(),
            "--disable-interactivity".to_string(),
            "--accept-source-agreements".to_string(),
            "--accept-package-agreements".to_string(),
        ];

        let (mut raw, _stdout) = run_winget_str(&args)?;

        // C# parity: 0x8A15005F — package requires an explicit install location.
        if WingetExitCode::from_exit_code(raw) == WingetExitCode::LocationRequired {
            if let Some(name) = package_name.map(str::trim).filter(|n| !n.is_empty())
                && let Some(location) = find_install_location(name)
            {
                args.push("--location".to_string());
                args.push(location);
                raw = run_winget_str(&args)?.0;
            }
        }
        // C# parity: 0x80072EE2 / 0x80072F7D — transient network errors,
        // retry once after 3 seconds.
        else if matches!(
            WingetExitCode::from_exit_code(raw),
            WingetExitCode::TransientTimeout | WingetExitCode::TransientChannelError
        ) {
            std::thread::sleep(std::time::Duration::from_secs(3));
            raw = run_winget_str(&args)?.0;
        }

        match WingetExitCode::from_exit_code(raw) {
            WingetExitCode::Success => Ok(WingetExitCode::Success),
            WingetExitCode::AlreadyInstalled => Err(WingetError::AlreadyInstalled {
                package_id: package_id.to_string(),
            }),
            WingetExitCode::CatalogBroken => Err(WingetError::CatalogBroken),
            _ => Err(WingetError::CommandFailed(format!(
                "winget upgrade exited with code {}",
                WingetExitCode::describe(raw)
            ))),
        }
    }

    /// Search for a package: `winget search <query>`.
    ///
    /// Exit-code handling mirrors C#: a broken catalog is an error; any other
    /// non-zero exit (no results, network) yields an empty list.
    pub fn search_async(&self, query: &str) -> WingetResult<Vec<WingetPackage>> {
        let (raw, stdout) = run_winget(&[
            "search",
            query,
            "--accept-source-agreements",
            "--disable-interactivity",
        ])?;

        let code = WingetExitCode::from_exit_code(raw);
        if code == WingetExitCode::CatalogBroken {
            return Err(WingetError::CatalogBroken);
        }
        if code != WingetExitCode::Success {
            return Ok(Vec::new());
        }

        // Search output has a different column layout (Match marker between
        // version and source) — parse it with the dedicated structural parser.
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
        let (raw, _stdout) = run_winget(&[
            "install",
            "--id",
            package_id,
            "--exact",
            "--silent",
            "--accept-source-agreements",
            "--accept-package-agreements",
            "--disable-interactivity",
        ])?;

        match WingetExitCode::from_exit_code(raw) {
            WingetExitCode::Success => Ok(WingetExitCode::Success),
            WingetExitCode::AlreadyInstalled => Err(WingetError::AlreadyInstalled {
                package_id: package_id.to_string(),
            }),
            WingetExitCode::CatalogBroken => Err(WingetError::CatalogBroken),
            _ => Err(WingetError::CommandFailed(format!(
                "winget install exited with code {}",
                WingetExitCode::describe(raw)
            ))),
        }
    }

    /// Uninstall a package: `winget uninstall --id <package_id> --exact …`.
    pub fn uninstall_async(&self, package_id: &str) -> WingetResult<WingetExitCode> {
        let (raw, _stdout) = run_winget(&[
            "uninstall",
            "--id",
            package_id,
            "--exact",
            "--silent",
            "--disable-interactivity",
            "--accept-source-agreements",
        ])?;

        match WingetExitCode::from_exit_code(raw) {
            WingetExitCode::Success => Ok(WingetExitCode::Success),
            WingetExitCode::CatalogBroken => Err(WingetError::CatalogBroken),
            _ => Err(WingetError::CommandFailed(format!(
                "winget uninstall exited with code {}",
                WingetExitCode::describe(raw)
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

/// True for winget's own engine packages (`Microsoft.AppInstaller` and
/// `Microsoft.DesktopAppInstaller`).
///
/// Upgrading these through winget replaces the MSIX that the running
/// winget CLI itself lives in: the deployment can stall half-committed
/// (CLI reporting the new version while the package registration keeps
/// the old one), the "upgrade available" row never clears, and winget
/// itself can stop working. They are excluded from upgrade lists — App
/// Installer updates belong to the Microsoft Store.
fn is_winget_self(package_id: &str) -> bool {
    matches!(
        package_id.to_ascii_lowercase().as_str(),
        "microsoft.appinstaller" | "microsoft.desktopappinstaller"
    )
}

/// Run winget with `&[&str]` args; returns `(exit_code, stdout)`.
fn run_winget(args: &[&str]) -> WingetResult<(i32, String)> {
    let mut cmd = appwatch_core::process_utils::hidden_command("winget");
    cmd.args(args);
    let output = cmd.output().map_err(WingetError::Io)?;
    Ok((
        output.status.code().unwrap_or(99),
        String::from_utf8_lossy(&output.stdout).to_string(),
    ))
}

/// Run winget with owned `Vec<String>` args (upgrade retry path appends
/// `--location`); returns `(exit_code, stdout)`.
fn run_winget_str(args: &[String]) -> WingetResult<(i32, String)> {
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_winget(&refs)
}

/// Find the install location registered in Add/Remove Programs for a display
/// name (C# `TryFindInstallLocation`), so winget packages that demand
/// `--location` can be upgraded non-interactively.
///
/// Searches the same three registry roots as C#: HKLM Uninstall,
/// HKLM WOW6432Node Uninstall, HKCU Uninstall. Matching is
/// case-insensitive and trims both sides, like the original.
#[cfg(windows)]
fn find_install_location(display_name: &str) -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let want = display_name.trim();
    let roots = [
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    for (hkey, path) in roots {
        let Ok(root) = RegKey::predef(hkey).open_subkey(path) else {
            continue;
        };
        let Ok(sub_keys) = root.enum_keys().collect::<Result<Vec<String>, _>>() else {
            continue;
        };
        for sub in sub_keys {
            let Ok(key) = root.open_subkey(&sub) else {
                continue;
            };
            let display: Result<String, _> = key.get_value("DisplayName");
            let Ok(display) = display else {
                continue;
            };
            if !display.trim().eq_ignore_ascii_case(want) {
                continue;
            }
            if let Ok(loc) = key.get_value::<String, _>("InstallLocation")
                && !loc.trim().is_empty()
            {
                return Some(loc);
            }
        }
    }
    None
}

/// Non-Windows: no registry, no install-location lookup.
#[cfg(not(windows))]
fn find_install_location(_display_name: &str) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_mapping_uses_real_hresult_values() {
        // Verified against the C# original (WingetService constants/comments).
        assert_eq!(WingetExitCode::from(0), WingetExitCode::Success);
        assert_eq!(
            WingetExitCode::from(0x8A150041u32 as i32),
            WingetExitCode::AlreadyInstalled
        );
        assert_eq!(
            WingetExitCode::from(0x80070057u32 as i32),
            WingetExitCode::CatalogBroken
        );
        assert_eq!(
            WingetExitCode::from(0x8A15005Fu32 as i32),
            WingetExitCode::LocationRequired
        );
        assert_eq!(
            WingetExitCode::from(0x80072EE2u32 as i32),
            WingetExitCode::TransientTimeout
        );
        assert_eq!(
            WingetExitCode::from(0x80072F7Du32 as i32),
            WingetExitCode::TransientChannelError
        );
        // The old fabricated small-integer mappings must NOT fire.
        assert_eq!(WingetExitCode::from(1), WingetExitCode::Unknown);
        assert_eq!(WingetExitCode::from(2), WingetExitCode::Unknown);
        assert_eq!(WingetExitCode::from(3), WingetExitCode::Unknown);
        assert_eq!(WingetExitCode::from(4), WingetExitCode::Unknown);
        assert_eq!(WingetExitCode::from(5), WingetExitCode::Unknown);
        assert_eq!(WingetExitCode::from(42), WingetExitCode::Unknown);
    }

    #[test]
    fn describe_formats_hresult_with_name() {
        let d = WingetExitCode::describe(0x8A15005Fu32 as i32);
        assert!(d.contains("0x8A15005F"), "got: {d}");
        assert!(d.contains("location required"), "got: {d}");
    }

    #[test]
    fn winget_self_packages_are_recognized() {
        // winget's own engine — must never be offered as an upgrade target
        // (self-swap can leave winget half-updated and broken).
        assert!(is_winget_self("Microsoft.AppInstaller"));
        assert!(is_winget_self("microsoft.appinstaller"));
        assert!(is_winget_self("Microsoft.DesktopAppInstaller"));
        // Lookalikes stay eligible.
        assert!(!is_winget_self("Microsoft.AppInstaller.X"));
        assert!(!is_winget_self("NowledgeLabs.Mem"));
        assert!(!is_winget_self(""));
    }

    #[cfg(windows)]
    #[test]
    fn find_install_location_unknown_name_returns_none() {
        // A display name that exists nowhere in Add/Remove Programs.
        assert_eq!(
            find_install_location("AppWatch Nonexistent Package 12345"),
            None
        );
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
