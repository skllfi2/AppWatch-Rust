//! CatalogMerger — pure catalog merge logic.
//! Ported from C# AppWatch.Core.Domain.CatalogMerger.
//!
//! User entries override seed entries by owner/repo (case-insensitive);
//! user-only entries are appended at the end alphabetically. Multi-source
//! merge: later sources override earlier ones by owner/repo, with a
//! repo→source attribution for UI badges.
//!
//! The merge functions are generic over [`CatalogEntryLike`] so both the core
//! [`crate::models::CatalogEntry`] and infra-layer catalog entries can use
//! the same logic without coupling core to infra.

use crate::models::CatalogEntry;
use std::collections::{HashMap, HashSet};

/// Minimal view of a catalog entry needed for merging.
pub trait CatalogEntryLike {
    fn entry_name(&self) -> &str;
    fn repo_owner(&self) -> &str;
    fn repo_name(&self) -> &str;
}

impl CatalogEntryLike for CatalogEntry {
    fn entry_name(&self) -> &str {
        &self.name
    }
    fn repo_owner(&self) -> &str {
        &self.repo_owner
    }
    fn repo_name(&self) -> &str {
        &self.repo_name
    }
}

/// Merge key: `owner/repo`, lowercased (case-insensitive identity).
///
/// Public so callers can build the same keys used in [`merge_sources`]'s
/// repo→source attribution map.
pub fn merge_key(owner: &str, repo: &str) -> String {
    format!("{}/{}", owner.to_lowercase(), repo.to_lowercase())
}

/// Merge seed + user entries.
///
/// User entries with the same owner/repo as a seed entry replace it (user's
/// config wins). User-only entries are appended at the end alphabetically.
/// Seed order is preserved.
pub fn merge<'a, E: CatalogEntryLike>(seed: &[&'a E], user: &[&'a E]) -> Vec<&'a E> {
    let mut user_by_key: HashMap<String, &E> = HashMap::new();
    for e in user {
        user_by_key.insert(merge_key(e.repo_owner(), e.repo_name()), e);
    }

    let mut result: Vec<&E> = Vec::with_capacity(seed.len() + user.len());
    let mut used_user_keys: HashSet<String> = HashSet::new();

    // seed entries, replaced by user overrides where present
    for entry in seed {
        let k = merge_key(entry.repo_owner(), entry.repo_name());
        match user_by_key.get(&k) {
            Some(user_entry) => {
                result.push(user_entry);
                used_user_keys.insert(k);
            }
            None => result.push(entry),
        }
    }

    // user-only entries appended alphabetically (C# OrdinalIgnoreCase ≈
    // ASCII-lowercase comparison here)
    let mut remaining: Vec<&E> = user
        .iter()
        .filter(|e| !used_user_keys.contains(&merge_key(e.repo_owner(), e.repo_name())))
        .copied()
        .collect();
    remaining.sort_by(|a, b| {
        a.entry_name()
            .to_lowercase()
            .cmp(&b.entry_name().to_lowercase())
    });
    result.extend(remaining);

    result
}

/// True when this owner/repo pair exists in the user file (not the seed).
pub fn is_user_entry<E: CatalogEntryLike>(
    user_entries: &[E],
    repo_owner: &str,
    repo_name: &str,
) -> bool {
    user_entries.iter().any(|e| {
        e.repo_owner().eq_ignore_ascii_case(repo_owner)
            && e.repo_name().eq_ignore_ascii_case(repo_name)
    })
}

/// Multi-source merge: an ordered list of (source_name, entries). Later
/// sources override earlier ones by owner/repo. Returns merged entries plus
/// a repo→source lookup (`merge_key` format) for UI badges.
///
/// Entry position follows first occurrence; entry content follows the last
/// (winning) source — mirroring C# `CatalogMerger.MergeSources`.
pub fn merge_sources<'a, 'b, E: CatalogEntryLike>(
    sources: &[(&'a str, Vec<&'b E>)],
) -> (Vec<&'b E>, HashMap<String, String>) {
    // build final map: later sources win
    let mut by_repo: HashMap<String, (&'b E, &'a str)> = HashMap::new();
    for (source_name, entries) in sources {
        for e in entries {
            by_repo.insert(merge_key(e.repo_owner(), e.repo_name()), (e, *source_name));
        }
    }

    // preserve insertion order: first occurrence position wins
    let mut seen: HashSet<String> = HashSet::new();
    let mut ordered: Vec<&'b E> = Vec::new();
    let mut source_by_repo: HashMap<String, String> = HashMap::new();

    // The winning source comes from `by_repo` (later sources win), not from
    // the iteration variable — hence `_source_name` here, mirroring C#.
    for (_source_name, entries) in sources {
        for e in entries {
            let k = merge_key(e.repo_owner(), e.repo_name());
            if seen.insert(k.clone())
                && let Some((winner, winner_source)) = by_repo.get(&k)
            {
                ordered.push(winner);
                source_by_repo.insert(k, winner_source.to_string());
            }
        }
    }

    (ordered, source_by_repo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{UpdateKind, UpdateStrategy};

    fn entry(name: &str, owner: &str, repo: &str, description: Option<&str>) -> CatalogEntry {
        CatalogEntry {
            name: name.to_string(),
            repo_owner: owner.to_string(),
            repo_name: repo.to_string(),
            description: description.map(|s| s.to_string()),
            category: None,
            source: "test".to_string(),
            update_kind: UpdateKind::default(),
            strategy: UpdateStrategy::default(),
            winget_package_id: None,
            executable_name: None,
        }
    }

    fn refs(entries: &[CatalogEntry]) -> Vec<&CatalogEntry> {
        entries.iter().collect()
    }

    // ── Ported from C# CatalogMergerTests ─────────────────────────────

    #[test]
    fn merge_empty_user_returns_seed() {
        let seed = vec![
            entry("yt-dlp", "yt-dlp", "yt-dlp", None),
            entry("Vesktop", "Vencord", "Vesktop", None),
        ];
        let merged = merge(&refs(&seed), &[]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].name, "yt-dlp");
        assert_eq!(merged[1].name, "Vesktop");
    }

    #[test]
    fn merge_user_overrides_seed() {
        let seed = vec![entry(
            "yt-dlp",
            "yt-dlp",
            "yt-dlp",
            Some("original description"),
        )];
        let user = vec![entry(
            "yt-dlp",
            "yt-dlp",
            "yt-dlp",
            Some("my custom description"),
        )];
        let merged = merge(&refs(&seed), &refs(&user));
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].description.as_deref(),
            Some("my custom description")
        );
    }

    #[test]
    fn merge_user_only_entry_appended() {
        let seed = vec![entry("yt-dlp", "yt-dlp", "yt-dlp", None)];
        let user = vec![entry("MyTool", "me", "mytool", None)];
        let merged = merge(&refs(&seed), &refs(&user));
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].name, "yt-dlp");
        assert_eq!(merged[1].name, "MyTool"); // appended after seed
    }

    #[test]
    fn merge_multiple_user_only_entries_appended_alphabetically() {
        let seed = vec![entry("zapret", "Flowseal", "zapret", None)];
        let user = vec![
            entry("ZooTool", "me", "zootool", None),
            entry("AlphaTool", "me", "alphatool", None),
        ];
        let merged = merge(&refs(&seed), &refs(&user));
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].name, "zapret");
        assert_eq!(merged[1].name, "AlphaTool"); // alphabetical
        assert_eq!(merged[2].name, "ZooTool");
    }

    #[test]
    fn merge_case_insensitive_override() {
        // seed uses "yt-dlp", user file has "YT-DLP" (different case) — should
        // still override.
        let seed = vec![entry("yt-dlp", "yt-dlp", "yt-dlp", None)];
        let user = vec![entry("Yt-Dlp", "yt-dlp", "yt-dlp", Some("overridden"))];
        let merged = merge(&refs(&seed), &refs(&user));
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].description.as_deref(), Some("overridden"));
    }

    #[test]
    fn is_user_entry_matches_case_insensitive() {
        let user = vec![entry("MyTool", "Me", "MyTool", None)];
        assert!(is_user_entry(&user, "me", "mytool"));
        assert!(is_user_entry(&user, "ME", "MYTOOL"));
        assert!(!is_user_entry(&user, "other", "repo"));
    }

    #[test]
    fn is_user_entry_empty_list_returns_false() {
        let empty: Vec<CatalogEntry> = vec![];
        assert!(!is_user_entry(&empty, "any", "repo"));
    }

    // ── MergeSources (C# CatalogMerger.MergeSources) ──────────────────

    #[test]
    fn merge_sources_later_source_wins_first_position_kept() {
        let seed = vec![
            entry("App", "owner", "app", Some("seed desc")),
            entry("Other", "owner", "other", None),
        ];
        let remote = vec![entry("App", "owner", "app", Some("remote desc"))];
        let sources: Vec<(&str, Vec<&CatalogEntry>)> =
            vec![("seed", refs(&seed)), ("remote:x", refs(&remote))];

        let (merged, by_repo) = merge_sources(&sources);

        assert_eq!(merged.len(), 2);
        // first-occurrence position (seed slot) but winning (remote) content
        assert_eq!(merged[0].description.as_deref(), Some("remote desc"));
        assert_eq!(merged[1].name, "Other");
        assert_eq!(
            by_repo.get("owner/app").map(String::as_str),
            Some("remote:x")
        );
        assert_eq!(by_repo.get("owner/other").map(String::as_str), Some("seed"));
    }

    #[test]
    fn merge_sources_empty_input_returns_empty() {
        let sources: Vec<(&str, Vec<&CatalogEntry>)> = vec![];
        let (merged, by_repo) = merge_sources(&sources);
        assert!(merged.is_empty());
        assert!(by_repo.is_empty());
    }

    #[test]
    fn merge_sources_duplicate_within_same_source_last_wins() {
        let dup_a = entry("App", "owner", "app", Some("first"));
        let dup_b = entry("App", "owner", "app", Some("second"));
        let one = vec![dup_a, dup_b];
        let sources: Vec<(&str, Vec<&CatalogEntry>)> = vec![("s", refs(&one))];

        let (merged, by_repo) = merge_sources(&sources);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].description.as_deref(), Some("second"));
        assert_eq!(by_repo.get("owner/app").map(String::as_str), Some("s"));
    }
}
