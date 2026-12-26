//! RepositoryBlacklistFilter — filters blacklisted repositories.
//! Ported from C# AppWatch.Core.Domain.RepositoryBlacklistFilter.
//!
//! Pure domain logic: checks whether a repository owner/name combination
//! appears on a configurable blacklist.

use std::collections::HashSet;

/// Filter that blocks updates from blacklisted repositories.
pub struct RepositoryBlacklistFilter {
    blacklist: HashSet<String>,
}

impl RepositoryBlacklistFilter {
    /// Create a new filter with an empty blacklist.
    pub fn new() -> Self {
        Self { blacklist: HashSet::new() }
    }

    /// Create a filter prepopulated with the given entries (`"owner/repo"`).
    pub fn with_entries(entries: &[&str]) -> Self {
        Self {
            blacklist: entries.iter().map(|e| e.to_string()).collect(),
        }
    }

    /// Check whether `owner/repo` is blacklisted.
    pub fn is_blacklisted(&self, owner: &str, repo: &str) -> bool {
        self.blacklist.contains(&format!("{owner}/{repo}"))
    }

    /// Add a repository to the blacklist (`"owner/repo"` format).
    pub fn add(&mut self, entry: &str) {
        self.blacklist.insert(entry.to_string());
    }

    /// Remove a repository from the blacklist.
    pub fn remove(&mut self, entry: &str) {
        self.blacklist.remove(entry);
    }

    /// Number of blacklisted entries.
    pub fn len(&self) -> usize {
        self.blacklist.len()
    }

    /// Whether the blacklist is empty.
    pub fn is_empty(&self) -> bool {
        self.blacklist.is_empty()
    }
}

impl Default for RepositoryBlacklistFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_filter_blacklists_nothing() {
        let f = RepositoryBlacklistFilter::new();
        assert!(!f.is_blacklisted("owner", "repo"));
        assert!(f.is_empty());
        assert_eq!(f.len(), 0);
    }

    #[test]
    fn blacklisted_entry_is_detected() {
        let mut f = RepositoryBlacklistFilter::new();
        f.add("bad-owner/malware-repo");
        assert!(f.is_blacklisted("bad-owner", "malware-repo"));
        assert!(!f.is_blacklisted("good-owner", "good-repo"));
        assert_eq!(f.len(), 1);
    }

    #[test]
    fn with_entries_prepopulates() {
        let f = RepositoryBlacklistFilter::with_entries(&["a/b", "c/d"]);
        assert!(f.is_blacklisted("a", "b"));
        assert!(f.is_blacklisted("c", "d"));
        assert!(!f.is_blacklisted("a", "c"));
        assert_eq!(f.len(), 2);
    }

    #[test]
    fn remove_entry_unblacklists() {
        let mut f = RepositoryBlacklistFilter::with_entries(&["a/b"]);
        assert!(f.is_blacklisted("a", "b"));
        f.remove("a/b");
        assert!(!f.is_blacklisted("a", "b"));
        assert_eq!(f.len(), 0);
    }

    #[test]
    fn is_case_sensitive() {
        let mut f = RepositoryBlacklistFilter::new();
        f.add("Owner/Repo");
        assert!(f.is_blacklisted("Owner", "Repo"));
        assert!(!f.is_blacklisted("owner", "repo"));
    }
}
