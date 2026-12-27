//! CatalogSearch — fuzzy catalog search with culture-invariant scoring.
//! Ported from C# AppWatch.Core.Domain.CatalogSearch.
//!
//! Scoring tiers (highest wins):
//! - Exact match: 100
//! - Prefix match: 90
//! - Substring match: 80
//! - Typo (Levenshtein ≤ 2): 60
//! - Subsequence match: 50
//! - Description match: 40

/// Scoring constants for catalog search.
pub const SCORE_EXACT: i32 = 100;
pub const SCORE_PREFIX: i32 = 90;
pub const SCORE_SUBSTRING: i32 = 80;
pub const SCORE_TYPO: i32 = 60;
pub const SCORE_SUBSEQUENCE: i32 = 50;
pub const SCORE_DESCRIPTION: i32 = 40;

/// Minimum query length for fuzzy tiers (typo/subsequence).
const MIN_FUZZY_QUERY_LENGTH: usize = 3;

/// Catalog search — fuzzy matching with scoring.
pub struct CatalogSearch;

impl CatalogSearch {
    /// Score a query against a name and description.
    ///
    /// Returns 0 if no match, otherwise the highest matching tier score.
    pub fn score(query: Option<&str>, name: Option<&str>, description: Option<&str>) -> i32 {
        let query = match query {
            Some(q) if !q.trim().is_empty() => q.trim().to_uppercase(),
            _ => return 0,
        };

        let name = name.unwrap_or("").trim().to_uppercase();

        if !name.is_empty() {
            // Exact match
            if name == query {
                return SCORE_EXACT;
            }
            // Prefix match
            if name.starts_with(&query) {
                return SCORE_PREFIX;
            }
            // Substring match
            if name.contains(&query) {
                return SCORE_SUBSTRING;
            }
            // Fuzzy tiers (require minimum query length)
            if query.len() >= MIN_FUZZY_QUERY_LENGTH {
                // Typo match (Levenshtein distance ≤ 2)
                if Self::levenshtein(&query, &name) <= 2 {
                    return SCORE_TYPO;
                }
                // Subsequence match
                if Self::is_subsequence(&query, &name) {
                    return SCORE_SUBSEQUENCE;
                }
            }
        }

        // Description match
        let desc = description.unwrap_or("").to_uppercase();
        if desc.contains(&query) {
            return SCORE_DESCRIPTION;
        }

        0
    }

    /// Rank catalog entries by search score.
    ///
    /// Returns entries sorted by score (descending), then by name (ascending).
    /// Empty/whitespace query returns empty result.
    pub fn rank<T, F, G>(entries: &[T], query: Option<&str>, name_fn: F, desc_fn: G) -> Vec<T>
    where
        T: Clone,
        F: Fn(&T) -> String,
        G: Fn(&T) -> Option<String>,
    {
        let query = match query {
            Some(q) if !q.trim().is_empty() => q.trim(),
            _ => return Vec::new(),
        };

        let mut scored: Vec<(i32, String, T)> = entries
            .iter()
            .map(|e| {
                let name = name_fn(e);
                let desc = desc_fn(e);
                let score = Self::score(Some(query), Some(&name), desc.as_deref());
                (score, name, e.clone())
            })
            .filter(|(score, _, _)| *score > 0)
            .collect();

        // Sort by score (desc), then name (asc, case-insensitive)
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0) // Score descending
                .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())) // Name ascending
        });

        scored.into_iter().map(|(_, _, e)| e).collect()
    }

    /// Classic two-row Levenshtein edit distance (insert/delete/substitute).
    fn levenshtein(a: &str, b: &str) -> usize {
        if a == b {
            return 0;
        }
        if a.is_empty() {
            return b.len();
        }
        if b.is_empty() {
            return a.len();
        }

        let a_chars: Vec<char> = a.chars().collect();
        let b_chars: Vec<char> = b.chars().collect();

        // DP row init: prev[j] = j (edit distance of an empty prefix).
        let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
        let mut curr = vec![0; b_chars.len() + 1];

        for i in 1..=a_chars.len() {
            curr[0] = i;
            for j in 1..=b_chars.len() {
                let cost = if a_chars[i - 1] == b_chars[j - 1] {
                    0
                } else {
                    1
                };
                curr[j] = (curr[j - 1] + 1).min(prev[j] + 1).min(prev[j - 1] + cost);
            }
            std::mem::swap(&mut prev, &mut curr);
        }

        prev[b_chars.len()]
    }

    /// Check if needle is a subsequence of haystack.
    fn is_subsequence(needle: &str, haystack: &str) -> bool {
        let mut needle_chars = needle.chars().peekable();
        let mut current = needle_chars.next();

        for h_char in haystack.chars() {
            if current == Some(h_char) {
                current = needle_chars.next();
                if current.is_none() {
                    return true;
                }
            }
        }

        current.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_score_exact_match() {
        assert_eq!(
            CatalogSearch::score(Some("git"), Some("GIT"), None),
            SCORE_EXACT
        );
    }

    #[test]
    fn test_score_prefix_match() {
        assert_eq!(
            CatalogSearch::score(Some("git"), Some("GitHub"), None),
            SCORE_PREFIX
        );
    }

    #[test]
    fn test_score_substring_match() {
        assert_eq!(
            CatalogSearch::score(Some("hub"), Some("GitHub"), None),
            SCORE_SUBSTRING
        );
    }

    #[test]
    fn test_score_typo_match() {
        // "ytdl" should match "yt-dlp" (Levenshtein ≤ 2)
        assert_eq!(
            CatalogSearch::score(Some("ytdl"), Some("yt-dlp"), None),
            SCORE_TYPO
        );
    }

    #[test]
    fn test_score_subsequence_match() {
        // Test subsequence matching with a query that's clearly a subsequence
        // but not close enough to be a typo (Levenshtein > 2)
        // Using "xyzab" vs "x...y...z...a...b" pattern
        // Note: This tests that subsequence matching works when typo doesn't match
        let score = CatalogSearch::score(Some("abcde"), Some("aXbXcXde"), None);
        // Should be subsequence (50) or higher, not 0
        assert!(score >= SCORE_SUBSEQUENCE);
    }

    #[test]
    fn test_score_description_match() {
        assert_eq!(
            CatalogSearch::score(Some("editor"), None, Some("A text editor")),
            SCORE_DESCRIPTION
        );
    }

    #[test]
    fn test_score_no_match() {
        assert_eq!(CatalogSearch::score(Some("xyz"), Some("abc"), None), 0);
    }

    #[test]
    fn test_score_empty_query() {
        assert_eq!(CatalogSearch::score(None, Some("test"), None), 0);
        assert_eq!(CatalogSearch::score(Some(""), Some("test"), None), 0);
        assert_eq!(CatalogSearch::score(Some("   "), Some("test"), None), 0);
    }

    #[test]
    fn test_levenshtein() {
        assert_eq!(CatalogSearch::levenshtein("kitten", "sitting"), 3);
        assert_eq!(CatalogSearch::levenshtein("abc", "abc"), 0);
        assert_eq!(CatalogSearch::levenshtein("abc", ""), 3);
        assert_eq!(CatalogSearch::levenshtein("", "abc"), 3);
    }

    #[test]
    fn test_is_subsequence() {
        assert!(CatalogSearch::is_subsequence("ace", "abcde"));
        assert!(CatalogSearch::is_subsequence("ao", "anthony")); // a...o in "anthony"
        assert!(!CatalogSearch::is_subsequence("aec", "abcde")); // not in order
    }

    #[test]
    fn test_rank_empty_query() {
        let entries = vec!["test1", "test2"];
        let result = CatalogSearch::rank(&entries, None, |s| s.to_string(), |_| None);
        assert!(result.is_empty());
    }

    #[test]
    fn test_rank_sorts_by_score() {
        #[derive(Clone)]
        struct Entry {
            name: String,
        }

        let entries = vec![
            Entry {
                name: "GitHub".to_string(),
            },
            Entry {
                name: "git".to_string(),
            },
            Entry {
                name: "GitLab".to_string(),
            },
        ];

        let result = CatalogSearch::rank(&entries, Some("git"), |e| e.name.clone(), |_| None);

        // Should be: git (exact), GitHub (prefix), GitLab (prefix)
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].name, "git");
    }
}
