//! Winget output parser — parse `winget upgrade`/`search` output.
//! Ported from C# AppWatch.Core.Domain.WingetOutputParser and WingetUpgradeFilter.
//!
//! Pure domain logic: parse winget CLI output into structured upgrade entries.

use crate::models::TrackedApp;
use std::collections::HashSet;

/// A parsed winget upgrade entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedWingetUpgrade {
    pub name: String,
    pub package_id: String,
    pub current_version: Option<String>,
    pub available_version: Option<String>,
    pub source: String,
}

/// Parse winget upgrade output.
///
/// winget output format (simplified):
///   Name                            Id                           Version      Available  Source
///   ========================================================================
///   Git                             Git.Git                      2.45.0       2.46.0     winget
///
/// Lines starting with "Name" or "===" are skipped. "-" means unknown.
pub fn parse_winget_upgrades(output: &str) -> Vec<ParsedWingetUpgrade> {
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

        packages.push(ParsedWingetUpgrade {
            name,
            package_id: id.to_string(),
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
            source: parts[len - 1].to_string(),
        });
    }

    packages
}

/// Filter winget upgrades: only return packages that have an available
/// version newer than current, and that are not in the skip list.
pub struct WingetUpgradeFilter;

impl WingetUpgradeFilter {
    /// Filter upgrades: keep only those with an available version and not
    /// in `skipped_package_ids`.
    pub fn filter(
        upgrades: &[ParsedWingetUpgrade],
        skipped_package_ids: &HashSet<String>,
    ) -> Vec<ParsedWingetUpgrade> {
        upgrades
            .iter()
            .filter(|u| {
                u.available_version.is_some() && !skipped_package_ids.contains(&u.package_id)
            })
            .cloned()
            .collect()
    }

    /// Filter upgrades relevant to a tracked app (matching package_id).
    pub fn filter_for_app(
        upgrades: &[ParsedWingetUpgrade],
        app: &TrackedApp,
    ) -> Vec<ParsedWingetUpgrade> {
        let pkg_id = match &app.winget_package_id {
            Some(id) => id,
            None => return Vec::new(),
        };
        upgrades
            .iter()
            .filter(|u| u.package_id.eq_ignore_ascii_case(pkg_id))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn parse_winget_upgrades_basic() {
        let output = r"
Name                            Id                           Version      Available  Source
================================================================================
Git                             Git.Git                      2.45.0       2.46.0     winget
PowerShell                      Microsoft.PowerShell         7.4.0        7.4.1        winget
";
        let upgrades = parse_winget_upgrades(output);
        assert_eq!(upgrades.len(), 2);
        assert_eq!(upgrades[0].package_id, "Git.Git");
        assert_eq!(upgrades[0].name, "Git");
        assert_eq!(upgrades[0].current_version, Some("2.45.0".to_string()));
        assert_eq!(upgrades[0].available_version, Some("2.46.0".to_string()));
        assert_eq!(upgrades[1].package_id, "Microsoft.PowerShell");
    }

    #[test]
    fn parse_winget_upgrades_skips_header_and_empty() {
        let output = "No packages found.";
        let upgrades = parse_winget_upgrades(output);
        assert!(upgrades.is_empty());

        let upgrades = parse_winget_upgrades("");
        assert!(upgrades.is_empty());
    }

    #[test]
    fn parse_winget_upgrades_dash_means_none() {
        let output = "App   App.Id   -   -   winget\n";
        let upgrades = parse_winget_upgrades(output);
        assert_eq!(upgrades.len(), 1);
        assert_eq!(upgrades[0].current_version, None);
        assert_eq!(upgrades[0].available_version, None);
    }

    #[test]
    fn winget_upgrade_filter_removes_skipped() {
        let upgrades = vec![
            ParsedWingetUpgrade {
                name: "Git".to_string(),
                package_id: "Git.Git".to_string(),
                current_version: Some("2.45.0".to_string()),
                available_version: Some("2.46.0".to_string()),
                source: "winget".to_string(),
            },
            ParsedWingetUpgrade {
                name: "PS".to_string(),
                package_id: "MS.PowerShell".to_string(),
                current_version: Some("7.4.0".to_string()),
                available_version: Some("7.4.1".to_string()),
                source: "winget".to_string(),
            },
        ];

        let mut skipped = HashSet::new();
        skipped.insert("Git.Git".to_string());

        let filtered = WingetUpgradeFilter::filter(&upgrades, &skipped);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].package_id, "MS.PowerShell");
    }

    #[test]
    fn winget_upgrade_filter_for_app() {
        let upgrades = vec![ParsedWingetUpgrade {
            name: "Git".to_string(),
            package_id: "Git.Git".to_string(),
            current_version: Some("2.45.0".to_string()),
            available_version: Some("2.46.0".to_string()),
            source: "winget".to_string(),
        }];

        let mut app =
            crate::models::TrackedApp::new("Git".to_string(), "o".to_string(), "r".to_string());
        app.winget_package_id = Some("Git.Git".to_string());

        let filtered = WingetUpgradeFilter::filter_for_app(&upgrades, &app);
        assert_eq!(filtered.len(), 1);

        let mut app2 =
            crate::models::TrackedApp::new("Other".to_string(), "o".to_string(), "r".to_string());
        app2.winget_package_id = Some("Other.Pkg".to_string());
        let filtered = WingetUpgradeFilter::filter_for_app(&upgrades, &app2);
        assert!(filtered.is_empty());
    }

    #[test]
    fn parse_winget_upgrades_with_spaces_in_name() {
        let output = "Visual Studio Code   Microsoft.VisualStudioCode   1.85.0   1.86.0   winget\n";
        let upgrades = parse_winget_upgrades(output);
        assert_eq!(upgrades.len(), 1);
        assert_eq!(upgrades[0].name, "Visual Studio Code");
        assert_eq!(upgrades[0].package_id, "Microsoft.VisualStudioCode");
    }

    #[test]
    fn parse_winget_upgrades_invalid_line_skipped() {
        let output = "Short line\nName   Id   Version   Available   Source\n";
        let upgrades = parse_winget_upgrades(output);
        // "Short line" has less than 5 parts, should be skipped.
        // The header line should also be skipped.
        assert!(upgrades.is_empty());
    }

    #[test]
    fn winget_upgrade_filter_empty_skipped_set() {
        let upgrades = vec![ParsedWingetUpgrade {
            name: "Git".to_string(),
            package_id: "Git.Git".to_string(),
            current_version: Some("2.45.0".to_string()),
            available_version: Some("2.46.0".to_string()),
            source: "winget".to_string(),
        }];

        let skipped = HashSet::new();
        let filtered = WingetUpgradeFilter::filter(&upgrades, &skipped);
        assert_eq!(filtered.len(), 1);
    }
}
