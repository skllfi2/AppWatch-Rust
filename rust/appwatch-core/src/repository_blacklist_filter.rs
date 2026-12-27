//! RepositoryBlacklistFilter — filters out documentation repos, samples, test suites,
//! or user-defined blacklist patterns during Stars import, system discovery, or catalog
//! browsing.
//! Ported from C# AppWatch.Core.Domain.RepositoryBlacklistFilter.
//!
//! Pure domain logic: case-insensitive regex matching against the repo name and the
//! `owner/repo` full name, with simple `*` wildcard support in custom patterns.

use regex::RegexBuilder;

/// Default noise patterns, ported verbatim from C# `DefaultPatterns`.
/// Matched case-insensitively against the repo name and the `owner/repo` full name.
pub const DEFAULT_PATTERNS: &[&str] = &[
    r"^docs?$",
    r"^documentation$",
    r"-docs?$",
    r"^docs?-",
    r"-documentation$",
    r"^awesome$",
    r"-awesome$",
    r"^awesome-",
    r"-cheatsheet$",
    r"-interview-",
    r"-roadmap$",
    r"-tutorials?$",
    r"-samples?$",
    r"-examples?$",
];

/// Check whether a repository is blacklisted.
///
/// Mirrors C# `RepositoryBlacklistFilter.IsBlacklisted`:
/// - empty/whitespace `repo_name` → not blacklisted
/// - default patterns always apply; `custom_patterns` are appended
/// - patterns containing `*` are escaped and joined with `.*` (anchored)
/// - matching is case-insensitive against both `repo_name` and `owner/repo`
pub fn is_blacklisted(
    repo_owner: Option<&str>,
    repo_name: &str,
    custom_patterns: Option<&[String]>,
) -> bool {
    if repo_name.trim().is_empty() {
        return false;
    }

    let full: String = match repo_owner {
        Some(owner) if !owner.trim().is_empty() => format!("{owner}/{repo_name}"),
        _ => repo_name.to_string(),
    };

    let patterns: Vec<&str> = match custom_patterns {
        Some(custom) => DEFAULT_PATTERNS
            .iter()
            .copied()
            .chain(custom.iter().map(|s| s.as_str()))
            .collect(),
        None => DEFAULT_PATTERNS.to_vec(),
    };

    for pat in patterns {
        if pat.trim().is_empty() {
            continue;
        }

        // Simple wildcard support: e.g. *awesome* or *-docs (C# parity).
        // Escape each literal segment, join with `.*`, anchor the whole pattern.
        let pattern = if pat.contains('*') {
            let segments: Vec<String> = pat.split('*').map(regex::escape).collect();
            format!("^{}$", segments.join(".*"))
        } else {
            pat.to_string()
        };

        // Invalid user-supplied regex: skip instead of panicking (C# would throw;
        // skipping keeps the app resilient while default patterns stay valid).
        let Ok(re) = RegexBuilder::new(&pattern).case_insensitive(true).build() else {
            continue;
        };

        if re.is_match(repo_name) || re.is_match(&full) {
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── Ported from C# RepositoryBlacklistFilterTests ──────────────────

    #[test]
    fn default_patterns_identify_noise() {
        // C# [InlineData] rows, verbatim.
        let cases: &[(&str, &str, bool)] = &[
            ("dotnet", "docs", true),
            ("facebook", "react-docs", true),
            ("vinta", "awesome-python", true),
            ("sindresorhus", "awesome", true),
            ("code-yeongyu", "oh-my-openagent", false),
            ("notepad-plus-plus", "notepad-plus-plus", false),
            ("BurntSushi", "ripgrep", false),
        ];
        for (owner, name, expected) in cases {
            assert_eq!(
                is_blacklisted(Some(owner), name, None),
                *expected,
                "owner={owner} name={name}"
            );
        }
    }

    #[test]
    fn custom_wildcard_patterns_match_correctly() {
        // C# IsBlacklisted_CustomWildcardPatterns_MatchesCorrectly, verbatim.
        let custom: Vec<String> = ["*-temp", "experimental/*"]
            .iter()
            .map(|s| s.to_string())
            .collect();

        assert!(is_blacklisted(Some("user"), "my-repo-temp", Some(&custom)));
        assert!(is_blacklisted(
            Some("experimental"),
            "cool-tool",
            Some(&custom)
        ));
        assert!(!is_blacklisted(
            Some("user"),
            "production-app",
            Some(&custom)
        ));
    }

    // ── Additional coverage ────────────────────────────────────────────

    #[test]
    fn empty_repo_name_is_never_blacklisted() {
        assert!(!is_blacklisted(Some("dotnet"), "", None));
        assert!(!is_blacklisted(Some("dotnet"), "   ", None));
    }

    #[test]
    fn missing_owner_matches_repo_name_only() {
        // full == repo_name when owner is absent; "docs" still hits ^docs$
        assert!(is_blacklisted(None, "docs", None));
        assert!(!is_blacklisted(None, "ripgrep", None));
    }

    #[test]
    fn matching_is_case_insensitive() {
        assert!(is_blacklisted(Some("DotNet"), "DOCS", None));
        let custom: Vec<String> = ["*-TEMP"].iter().map(|s| s.to_string()).collect();
        assert!(is_blacklisted(Some("user"), "my-repo-temp", Some(&custom)));
    }

    #[test]
    fn whitespace_patterns_are_skipped() {
        let custom: Vec<String> = ["", "   "].iter().map(|s| s.to_string()).collect();
        assert!(!is_blacklisted(
            Some("user"),
            "production-app",
            Some(&custom)
        ));
    }

    #[test]
    fn invalid_custom_regex_is_skipped_not_fatal() {
        let custom: Vec<String> = ["[unclosed"].iter().map(|s| s.to_string()).collect();
        // Invalid pattern is skipped; valid default patterns still apply.
        assert!(!is_blacklisted(
            Some("user"),
            "production-app",
            Some(&custom)
        ));
        assert!(is_blacklisted(Some("user"), "docs", Some(&custom)));
    }

    #[test]
    fn full_name_wildcard_matches_owner_prefix() {
        // "experimental/*" must match via the owner/repo full name, not the repo name.
        let custom: Vec<String> = ["experimental/*"].iter().map(|s| s.to_string()).collect();
        assert!(is_blacklisted(
            Some("experimental"),
            "cool-tool",
            Some(&custom)
        ));
        assert!(!is_blacklisted(Some("stable"), "cool-tool", Some(&custom)));
    }
}
