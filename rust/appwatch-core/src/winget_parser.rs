//! Winget output parser — parse `winget upgrade`/`search` output.
//! Ported from C# AppWatch.Core.Domain.WingetOutputParser and WingetUpgradeFilter.
//!
//! Pure domain logic: parse winget CLI output into structured entries.
//!
//! Locale-independent: no reliance on localized headers or column widths. A data
//! row is recognized structurally — after the `---`/`===` separator, the last
//! tokens are the version/Id columns and every token is shape-validated. Lines
//! that fail the shape checks (error text like "Multiple installed packages
//! found matching input criteria…", summary lines like "1 upgrades available.",
//! progress chatter) are skipped, so a broken winget invocation can never
//! flood the UI with bogus "upgrades".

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

/// A parsed winget search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedWingetSearchResult {
    pub name: String,
    pub package_id: String,
    pub version: String,
    pub source: String,
}

/// winget package Id shape: `^[A-Za-z0-9][A-Za-z0-9._+-]*$`.
fn is_id_shape(tok: &str) -> bool {
    let mut chars = tok.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
}

/// winget version shape: `Unknown`, `-` (unknown), or `^[0-9][0-9A-Za-z.+-]*$`.
fn is_version_shape(tok: &str) -> bool {
    if tok == "Unknown" || tok == "-" {
        return true;
    }
    let mut chars = tok.chars();
    match chars.next() {
        Some(c) if c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
}

/// winget source-name shape: `^[A-Za-z][A-Za-z0-9.-]*$`.
fn is_source_shape(tok: &str) -> bool {
    let mut chars = tok.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

/// `-` renders as "unknown" (None); anything else is kept verbatim.
fn version_opt(tok: &str) -> Option<String> {
    if tok == "-" {
        None
    } else {
        Some(tok.to_string())
    }
}

/// True for the table separator line winget prints under the header.
fn is_separator(line: &str) -> bool {
    line.contains("---") || line.contains("===")
}

/// Parse the `winget upgrade` table from CLI output.
///
/// winget output format (simplified):
///   Name                Id             Version      Available    Source
///   -------------------------------------------------------------------
///   Git                 Git.Git        2.45.0       2.46.0       winget
///
/// The header decides whether a trailing Source column exists (5+ columns).
/// Everything before the separator (preamble, error text) is ignored; rows
/// failing Id/version shape checks are skipped.
pub fn parse_winget_upgrades(output: &str) -> Vec<ParsedWingetUpgrade> {
    // winget sometimes emits UTF-16LE that arrives NUL-separated when decoded as UTF-8
    let text = output.replace('\0', "");
    let mut results = Vec::new();
    let mut table_started = false;
    let mut header_columns = 0;

    for raw_line in text.lines() {
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            continue;
        }

        if !table_started {
            if is_separator(line) {
                table_started = true;
            } else {
                header_columns = line.split_whitespace().count();
            }
            continue;
        }

        let has_source = header_columns >= 5;
        let all: Vec<&str> = line.split_whitespace().collect();
        let (tokens, source) = if has_source && all.len() >= 5 {
            (all[..all.len() - 1].to_vec(), all[all.len() - 1])
        } else {
            (all, "")
        };
        if tokens.len() < 4 {
            continue;
        }

        let n = tokens.len();
        let id = tokens[n - 3];
        let current = tokens[n - 2];
        let available = tokens[n - 1];
        let name = tokens[..n - 3].join(" ");

        if name.is_empty() || !is_id_shape(id) {
            continue;
        }
        if !is_version_shape(current) || !is_version_shape(available) {
            continue;
        }

        results.push(ParsedWingetUpgrade {
            name,
            package_id: id.to_string(),
            current_version: version_opt(current),
            available_version: version_opt(available),
            source: source.to_string(),
        });
    }

    results
}

/// Parse the `winget search` table from CLI output.
///
/// Search rows carry a "Match" column ("Tag:"/"Moniker:" marker) between the
/// version and the source, so the Id is located structurally: the first
/// id-shaped token followed by a version-shaped token, then either directly
/// the source (4-column shape) or a match marker (5-column shape).
pub fn parse_winget_search(output: &str) -> Vec<ParsedWingetSearchResult> {
    let text = output.replace('\0', "");
    let mut results = Vec::new();
    let mut table_started = false;

    for raw_line in text.lines() {
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if !table_started {
            if is_separator(line) {
                table_started = true;
            }
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        let n = tokens.len();
        if n < 4 || !is_source_shape(tokens[n - 1]) {
            continue;
        }

        let mut i = 1;
        while i + 2 < n {
            if is_id_shape(tokens[i]) && is_version_shape(tokens[i + 1]) {
                // 4-column shape: [name…, id, version, source]
                if i + 2 == n - 1 {
                    results.push(build_search_row(&tokens, i));
                    break;
                }
                // 5-column shape: [name…, id, version, "Tag:"-marker…, source]
                if tokens[i + 2].ends_with(':') {
                    results.push(build_search_row(&tokens, i));
                    break;
                }
                // plausible Id but wrong shape — keep scanning (multi-word names)
            }
            i += 1;
        }
    }

    results
}

fn build_search_row(tokens: &[&str], id_index: usize) -> ParsedWingetSearchResult {
    ParsedWingetSearchResult {
        name: tokens[..id_index].join(" "),
        package_id: tokens[id_index].to_string(),
        version: tokens[id_index + 1].to_string(),
        source: tokens[tokens.len() - 1].to_string(),
    }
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
        let output = "Name                            Id                           Version      Available  Source\n\
                      ================================================================================\n\
                      Git                             Git.Git                      2.45.0       2.46.0     winget\n\
                      PowerShell                      Microsoft.PowerShell         7.4.0        7.4.1        winget\n";
        let upgrades = parse_winget_upgrades(output);
        assert_eq!(upgrades.len(), 2);
        assert_eq!(upgrades[0].package_id, "Git.Git");
        assert_eq!(upgrades[0].name, "Git");
        assert_eq!(upgrades[0].current_version, Some("2.45.0".to_string()));
        assert_eq!(upgrades[0].available_version, Some("2.46.0".to_string()));
        assert_eq!(upgrades[0].source, "winget");
        assert_eq!(upgrades[1].package_id, "Microsoft.PowerShell");
    }

    #[test]
    fn parse_winget_upgrades_real_dashes_output() {
        // Real winget v1.x output: dashes separator, localized name with spaces.
        let output = "Name                                   Id             Version     Available    Source\n\
                      -------------------------------------------------------------------------------------\n\
                      Я Bro с Алисой AI (All Users) Yandex.Browser 26.11.3.960 26.12.1.2556 winget\n\
                      1 upgrades available.\n";
        let upgrades = parse_winget_upgrades(output);
        assert_eq!(upgrades.len(), 1);
        assert_eq!(upgrades[0].package_id, "Yandex.Browser");
        assert_eq!(upgrades[0].current_version, Some("26.11.3.960".to_string()));
        assert_eq!(
            upgrades[0].available_version,
            Some("26.12.1.2556".to_string())
        );
    }

    #[test]
    fn parse_winget_upgrades_four_columns_without_source() {
        // `winget upgrade --source winget` prints a 4-column table (no Source).
        let output = "Name        Id             Version     Available\n\
                      ---------------------------------------------\n\
                      App Name    App.Id         1.0.0       2.0.0\n";
        let upgrades = parse_winget_upgrades(output);
        assert_eq!(upgrades.len(), 1);
        assert_eq!(upgrades[0].package_id, "App.Id");
        assert_eq!(upgrades[0].source, "");
    }

    #[test]
    fn parse_winget_upgrades_ignores_ambiguous_match_dump() {
        // Regression: a broken winget invocation prints an error plus a full
        // Name/Id list of every installed package. None of it may be parsed
        // as upgrades.
        let output = "Multiple installed packages found matching input criteria. Please refine the input.\n\
                      Name                                                       Id\n\
                      -----------------------------------------------------------------------------------------------\n\
                      Denuvo Anti-Cheat                                          ARP\\Machine\\X64\\Denuvo Anti-Cheat\n\
                      Microsoft Visual C++ 2010 x64 Redistributable              Microsoft.VCRedist.2010.x64\n\
                      Git                                                        Git.Git\n\
                      Intel(R) Management Engine Components                      ARP\\Machine\\X64\\{1CEAC85D-2590-4760-800F-8DE5E91F3700}\n";
        let upgrades = parse_winget_upgrades(output);
        assert!(upgrades.is_empty(), "got: {upgrades:?}");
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
        // Separator must come before rows for the structural parser.
        let output = "App   App.Id   Version   Available   Source\n\
                      ---\n\
                      App   App.Id   -   -   winget\n";
        let upgrades = parse_winget_upgrades(output);
        assert_eq!(upgrades.len(), 1);
        assert_eq!(upgrades[0].current_version, None);
        assert_eq!(upgrades[0].available_version, None);
    }

    #[test]
    fn parse_winget_upgrades_with_spaces_in_name() {
        let output = "Name                    Id                           Version   Available   Source\n\
                      ---------------------------------------------------------------\n\
                      Visual Studio Code      Microsoft.VisualStudioCode   1.85.0    1.86.0      winget\n";
        let upgrades = parse_winget_upgrades(output);
        assert_eq!(upgrades.len(), 1);
        assert_eq!(upgrades[0].name, "Visual Studio Code");
        assert_eq!(upgrades[0].package_id, "Microsoft.VisualStudioCode");
    }

    #[test]
    fn parse_winget_upgrades_invalid_line_skipped() {
        let output = "Short line\nName   Id   Version   Available   Source\n";
        let upgrades = parse_winget_upgrades(output);
        // No separator → table never starts → nothing parsed.
        assert!(upgrades.is_empty());
    }

    #[test]
    fn parse_winget_search_basic() {
        let output = "Name       Id              Version    Match                 Source\n\
                      ---------  --------------  ---------  --------------------  --------\n\
                      Git        Git.Git         2.45.0     Moniker: git          winget\n\
                      CMake      Kitware.CMake   3.28.0     Tag: cmake            winget\n";
        let results = parse_winget_search(output);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].package_id, "Git.Git");
        assert_eq!(results[0].name, "Git");
        assert_eq!(results[0].version, "2.45.0");
        assert_eq!(results[0].source, "winget");
        assert_eq!(results[1].package_id, "Kitware.CMake");
        assert_eq!(results[1].name, "CMake");
    }

    #[test]
    fn parse_winget_search_ignores_preamble_and_summary() {
        let output = "Searching for packages...\n\
                      No package matched the input.\n";
        assert!(parse_winget_search(output).is_empty());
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
