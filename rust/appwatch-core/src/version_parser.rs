//! VersionParser — semantic version parsing and comparison.
//! Ported from C# AppWatch.Core.Domain.VersionParser.

use thiserror::Error;

/// A parsed semantic version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
    pub build: Option<String>,
}

impl ParsedVersion {
    /// SemVer precedence comparison. Build metadata is ignored; a release
    /// (no pre-release) is newer than a prerelease of the same major.minor.patch.
    pub fn cmp_precedence(&self, other: &ParsedVersion) -> std::cmp::Ordering {
        match self.major.cmp(&other.major) {
            std::cmp::Ordering::Equal => {}
            ord => return ord,
        }
        match self.minor.cmp(&other.minor) {
            std::cmp::Ordering::Equal => {}
            ord => return ord,
        }
        match self.patch.cmp(&other.patch) {
            std::cmp::Ordering::Equal => {}
            ord => return ord,
        }
        match (self.pre.as_deref(), other.pre.as_deref()) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(_), None) => std::cmp::Ordering::Less,
            (Some(a), Some(b)) => a.cmp(b),
        }
    }
}

/// Error parsing a version string.
#[derive(Debug, Error)]
#[error("failed to parse version: {0}")]
pub struct VersionParseError(pub String);

/// Try to parse a version tag into a ParsedVersion.
/// Returns None if the tag cannot be parsed as a version.
pub fn try_parse(tag: &str) -> Option<ParsedVersion> {
    let tag = tag.trim();
    if tag.is_empty() {
        return None;
    }

    // Strip leading 'v' if present
    let tag = tag.strip_prefix('v').unwrap_or(tag);

    // Split into main and pre-release/build parts
    let (main_part, rest) = match tag.find(['-', '+']) {
        Some(idx) => (&tag[..idx], &tag[idx..]),
        None => (tag, ""),
    };

    let parts: Vec<&str> = main_part.split('.').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }

    let major: u64 = parts[0].parse().ok()?;
    let minor: u64 = parts[1].parse().ok()?;
    let patch: u64 = if parts.len() == 3 {
        parts[2].parse().ok()?
    } else {
        0
    };

    let (pre, build) = parse_prerelease_build(rest);

    Some(ParsedVersion {
        major,
        minor,
        patch,
        pre,
        build,
    })
}

/// Check if version_a is newer than version_b.
pub fn is_newer(version_a: &str, version_b: &str) -> bool {
    match (try_parse(version_a), try_parse(version_b)) {
        (Some(va), Some(vb)) => va.cmp_precedence(&vb) == std::cmp::Ordering::Greater,
        (Some(_), None) => true,  // A parses, B doesn't → A is newer
        (None, Some(_)) => false, // A doesn't parse, B does → A is not newer
        (None, None) => false,    // Neither parses → not newer
    }
}

fn parse_prerelease_build(rest: &str) -> (Option<String>, Option<String>) {
    if rest.is_empty() {
        return (None, None);
    }

    let first_char = rest.as_bytes()[0];
    let rest = &rest[1..]; // skip the '-' or '+'

    if first_char == b'+' {
        // Build metadata only
        (None, Some(rest.to_string()))
    } else if rest.contains('+') {
        // Pre-release + build metadata
        let idx = rest.find('+').unwrap();
        (
            Some(rest[..idx].to_string()),
            Some(rest[idx + 1..].to_string()),
        )
    } else {
        // Pre-release only
        (Some(rest.to_string()), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_parse_basic() {
        let v = try_parse("1.2.3").unwrap();
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 3);
        assert_eq!(v.pre, None);
        assert_eq!(v.build, None);
    }

    #[test]
    fn try_parse_with_v_prefix() {
        let v = try_parse("v2.0.0").unwrap();
        assert_eq!(v.major, 2);
        assert_eq!(v.minor, 0);
        assert_eq!(v.patch, 0);
    }

    #[test]
    fn try_parse_with_prerelease() {
        let v = try_parse("1.0.0-alpha.1").unwrap();
        assert_eq!(v.pre, Some("alpha.1".to_string()));
    }

    #[test]
    fn try_parse_with_build() {
        let v = try_parse("1.0.0+build.123").unwrap();
        assert_eq!(v.build, Some("build.123".to_string()));
    }

    #[test]
    fn try_parse_invalid() {
        assert!(try_parse("").is_none());
        assert!(try_parse("not-a-version").is_none());
        assert!(try_parse("1").is_none());
    }

    #[test]
    fn is_newer_comparison() {
        assert!(is_newer("2.0.0", "1.0.0"));
        assert!(!is_newer("1.0.0", "2.0.0"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(is_newer("1.1.0", "1.0.0"));
        assert!(is_newer("1.0.1", "1.0.0"));
    }

    #[test]
    fn is_newer_with_prerelease() {
        // 1.0.0 > 1.0.0-alpha (release is newer than prerelease)
        assert!(is_newer("1.0.0", "1.0.0-alpha"));
        // 1.0.0-alpha.1 > 1.0.0-alpha.0
        assert!(is_newer("1.0.0-alpha.1", "1.0.0-alpha.0"));
    }

    #[test]
    fn try_parse_two_part() {
        let v = try_parse("1.0").unwrap();
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 0);
        assert_eq!(v.patch, 0);
    }

    #[test]
    fn try_parse_with_prerelease_and_build() {
        let v = try_parse("1.0.0-alpha.1+build.123").unwrap();
        assert_eq!(v.pre, Some("alpha.1".to_string()));
        assert_eq!(v.build, Some("build.123".to_string()));
    }

    #[test]
    fn is_newer_with_invalid_versions() {
        // Invalid versions: neither parses → not newer.
        assert!(!is_newer("invalid", "invalid"));
        // When A parses but B doesn't, A is considered newer (by design).
        assert!(is_newer("1.0.0", "not-a-version"));
    }

    #[test]
    fn cmp_precedence_equal() {
        let v1 = try_parse("1.2.3").unwrap();
        let v2 = try_parse("1.2.3").unwrap();
        assert_eq!(v1.cmp_precedence(&v2), std::cmp::Ordering::Equal);
    }

    #[test]
    fn cmp_precedence_greater_minor() {
        let v1 = try_parse("1.3.0").unwrap();
        let v2 = try_parse("1.2.0").unwrap();
        assert_eq!(v1.cmp_precedence(&v2), std::cmp::Ordering::Greater);
    }

    #[test]
    fn cmp_precedence_greater_patch() {
        let v1 = try_parse("1.2.4").unwrap();
        let v2 = try_parse("1.2.3").unwrap();
        assert_eq!(v1.cmp_precedence(&v2), std::cmp::Ordering::Greater);
    }
}
