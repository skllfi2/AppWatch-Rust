//! VersionArchive — policy for archived version snapshots.
//! Ported from C# AppWatch.Core.Domain.VersionArchive.
//!
//! Pure domain logic over `VersionArchiveEntry` so it is fully unit-testable;
//! the IO (VersionStore) lives in Infrastructure.

/// One archived snapshot: directory path, version label, archive write time (UTC).
/// `DisplayVersion` carries the human-readable version (e.g. "v0.5.6.0")
/// while `Label` stays the sanitized directory id (e.g. "0560").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionArchiveEntry {
    pub directory_path: String,
    pub label: String,
    pub written_utc: i64, // Unix timestamp seconds
    pub display_version: Option<String>,
}

/// Entries ordered newest-first (write time, then label, descending) —
/// this is the order the rollback UI shows them in. Label tie-break is
/// case-insensitive (C# `StringComparer.OrdinalIgnoreCase` parity).
pub fn newest_first(entries: &[VersionArchiveEntry]) -> Vec<VersionArchiveEntry> {
    let mut ordered = entries.to_vec();
    ordered.sort_by(|a, b| {
        b.written_utc
            .cmp(&a.written_utc)
            .then_with(|| b.label.to_lowercase().cmp(&a.label.to_lowercase()))
    });
    ordered
}

/// Archive directories to DELETE: everything beyond the newest `keep`.
pub fn pick_prune_targets(
    entries: &[VersionArchiveEntry],
    keep: usize,
) -> Vec<VersionArchiveEntry> {
    let ordered = newest_first(entries);
    if keep >= ordered.len() {
        return Vec::new();
    }
    ordered[keep..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(label: &str, written_utc: i64) -> VersionArchiveEntry {
        VersionArchiveEntry {
            directory_path: format!("/versions/{label}"),
            label: label.to_string(),
            written_utc,
            display_version: None,
        }
    }

    #[test]
    fn newest_first_empty() {
        let result = newest_first(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn newest_first_orders_by_time_desc() {
        let entries = vec![
            entry("old", 1000),
            entry("new", 2000),
            entry("mid", 1500),
        ];
        let result = newest_first(&entries);
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].label, "new");
        assert_eq!(result[1].label, "mid");
        assert_eq!(result[2].label, "old");
    }

    #[test]
    fn newest_first_breaks_ties_by_label_desc() {
        let entries = vec![
            entry("a", 1000),
            entry("b", 1000),
            entry("c", 1000),
        ];
        let result = newest_first(&entries);
        assert_eq!(result[0].label, "c");
        assert_eq!(result[1].label, "b");
        assert_eq!(result[2].label, "a");
    }

    #[test]
    fn newest_first_breaks_ties_case_insensitive() {
        // C# OrdinalIgnoreCase parity: "beta" > "alpha" regardless of case.
        let entries = vec![entry("Beta", 1000), entry("alpha", 1000)];
        let result = newest_first(&entries);
        assert_eq!(result[0].label, "Beta");
        assert_eq!(result[1].label, "alpha");
    }

    #[test]
    fn pick_prune_targets_keeps_n() {
        let entries = vec![
            entry("v1", 1000),
            entry("v2", 2000),
            entry("v3", 3000),
        ];
        let targets = pick_prune_targets(&entries, 1);
        assert_eq!(targets.len(), 2);
        assert!(targets.iter().any(|e| e.label == "v1"));
        assert!(targets.iter().any(|e| e.label == "v2"));
        assert!(!targets.iter().any(|e| e.label == "v3"));
    }

    #[test]
    fn pick_prune_targets_keep_all() {
        let entries = vec![entry("v1", 1000), entry("v2", 2000)];
        let targets = pick_prune_targets(&entries, 5);
        assert!(targets.is_empty());
    }

    #[test]
    fn pick_prune_targets_keep_zero() {
        let entries = vec![entry("v1", 1000)];
        let targets = pick_prune_targets(&entries, 0);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].label, "v1");
    }
}
