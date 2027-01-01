//! Version store — archive backup, list, rollback, and pruning of old versions.
//! Ported from C# AppWatch.Infrastructure.System.VersionStore.
//!
//! Each installed version of an app is archived into a timestamped directory
//! under a per-app versions root. `list` returns newest-first; `prune` keeps
//! the most recent N archives and removes the rest.

use std::path::{Path, PathBuf};
use thiserror::Error;

/// Errors from version store operations.
#[derive(Debug, Error)]
pub enum VersionStoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Version not found: {version}")]
    NotFound { version: String },

    #[error("Invalid version directory name: {name}")]
    InvalidVersionDir { name: String },
}

pub type VersionStoreResult<T> = Result<T, VersionStoreError>;

/// Deterministic tie-break for two version labels: descending,
/// case-insensitive (C# `StringComparer.OrdinalIgnoreCase` parity).
fn version_label_tiebreak(a: &str, b: &str) -> std::cmp::Ordering {
    b.to_lowercase().cmp(&a.to_lowercase())
}

/// Metadata about a stored version archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionEntry {
    pub version: String,
    pub path: PathBuf,
    pub created_at: std::time::SystemTime,
}

/// Version store — manages per-app version archives under a versions root.
pub struct VersionStore {
    versions_root: PathBuf,
}

impl VersionStore {
    /// Create a new version store rooted at `versions_root`.
    pub fn new<P: Into<PathBuf>>(versions_root: P) -> Self {
        Self {
            versions_root: versions_root.into(),
        }
    }

    /// Return the versions root path.
    pub fn root(&self) -> &Path {
        &self.versions_root
    }

    /// Archive (copy) `source_dir` into a versioned directory named `version`
    /// under the versions root. Returns the path to the created archive.
    pub async fn archive(
        &self,
        app_name: &str,
        version: &str,
        source_dir: &Path,
    ) -> VersionStoreResult<PathBuf> {
        let app_dir = self.versions_root.join(safe_dir_name(app_name));
        tokio::fs::create_dir_all(&app_dir)
            .await
            .map_err(VersionStoreError::Io)?;

        let archive_path = app_dir.join(safe_dir_name(version));

        // Remove existing archive for this version if present.
        if archive_path.try_exists().map_err(VersionStoreError::Io)? {
            tokio::fs::remove_dir_all(&archive_path)
                .await
                .map_err(VersionStoreError::Io)?;
        }

        // Copy source_dir → archive_path recursively.
        copy_dir_recursive(source_dir, &archive_path).await?;

        Ok(archive_path)
    }

    /// List all archived versions for `app_name`, newest first by mtime.
    pub async fn list(&self, app_name: &str) -> VersionStoreResult<Vec<VersionEntry>> {
        let app_dir = self.versions_root.join(safe_dir_name(app_name));

        if !app_dir.try_exists().map_err(VersionStoreError::Io)? {
            return Ok(Vec::new());
        }

        let mut entries = Vec::new();
        let mut read_dir = tokio::fs::read_dir(&app_dir)
            .await
            .map_err(VersionStoreError::Io)?;

        while let Some(entry) = read_dir.next_entry().await.map_err(VersionStoreError::Io)? {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let version = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| VersionStoreError::InvalidVersionDir {
                    name: path.display().to_string(),
                })?
                .to_string();
            let metadata = entry.metadata().await.map_err(VersionStoreError::Io)?;
            let created_at = metadata.modified().map_err(VersionStoreError::Io)?;

            entries.push(VersionEntry {
                version,
                path,
                created_at,
            });
        }

        // Newest first: mtime descending, then version label descending
        // (case-insensitive) as a deterministic tie-break. Directory mtimes
        // can collide when archives are created back-to-back (filesystem
        // timestamp granularity), and an unstable order would make `prune`
        // delete the wrong version and rollback restore the wrong one.
        // Mirrors C# VersionArchive.NewestFirst
        // (OrderByDescending(WrittenUtc).ThenByDescending(Label, OrdinalIgnoreCase)).
        entries.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| version_label_tiebreak(&a.version, &b.version))
        });
        Ok(entries)
    }

    /// Roll back `app_name` to `version`: copy the archived version over the
    /// live install directory.
    pub async fn rollback(
        &self,
        app_name: &str,
        version: &str,
        live_dir: &Path,
    ) -> VersionStoreResult<()> {
        let archive = self
            .versions_root
            .join(safe_dir_name(app_name))
            .join(safe_dir_name(version));

        if !archive.try_exists().map_err(VersionStoreError::Io)? {
            return Err(VersionStoreError::NotFound {
                version: version.to_string(),
            });
        }

        // Remove existing live dir.
        if live_dir.try_exists().map_err(VersionStoreError::Io)? {
            tokio::fs::remove_dir_all(live_dir)
                .await
                .map_err(VersionStoreError::Io)?;
        }

        if let Some(parent) = live_dir.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(VersionStoreError::Io)?;
        }

        copy_dir_recursive(&archive, live_dir).await?;

        Ok(())
    }

    /// Prune archived versions for `app_name`, keeping only the newest `keep`
    /// entries. Returns the list of removed version names.
    ///
    /// The ordering/pruning policy lives in the pure, unit-tested
    /// [`appwatch_core::version_archive`] module (the store used to
    /// reimplement it inline).
    pub async fn prune(&self, app_name: &str, keep: usize) -> VersionStoreResult<Vec<String>> {
        use appwatch_core::version_archive::{VersionArchiveEntry, pick_prune_targets};
        use std::time::UNIX_EPOCH;

        let entries = self.list(app_name).await?;
        let archive: Vec<VersionArchiveEntry> = entries
            .iter()
            .map(|e| VersionArchiveEntry {
                directory_path: e.path.to_string_lossy().to_string(),
                label: e.version.clone(),
                written_utc: e
                    .created_at
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
                display_version: Some(e.version.clone()),
            })
            .collect();

        let mut removed = Vec::new();
        for target in pick_prune_targets(&archive, keep) {
            tokio::fs::remove_dir_all(Path::new(&target.directory_path))
                .await
                .map_err(VersionStoreError::Io)?;
            removed.push(target.label);
        }

        Ok(removed)
    }

    /// Remove a specific archived version for `app_name`.
    pub async fn remove(&self, app_name: &str, version: &str) -> VersionStoreResult<()> {
        let archive = self
            .versions_root
            .join(safe_dir_name(app_name))
            .join(safe_dir_name(version));

        if !archive.try_exists().map_err(VersionStoreError::Io)? {
            return Err(VersionStoreError::NotFound {
                version: version.to_string(),
            });
        }

        tokio::fs::remove_dir_all(&archive)
            .await
            .map_err(VersionStoreError::Io)?;
        Ok(())
    }
}

// ── private helpers ────────────────────────────────────────────────

/// Flatten a label (app name / version tag) into one safe directory name.
///
/// App names and release tags reach `versions_root.join(name).join(version)`,
/// so a `..` or a separator would escape the versions root. The intake
/// validation rejects such names up front; this is defence in depth — the
/// store never builds a path outside its root even if an unsafe label slips
/// through. Windows-illegal characters (`\ / : * ? " < > |`) and control
/// characters become `_`; an empty result becomes `_`.
fn safe_dir_name(label: &str) -> String {
    let mut out: String = label
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if out.is_empty() || out == "." || out == ".." {
        out = "_".to_string();
    }
    out
}

/// Recursively copy `src` directory to `dst` (async tokio fs — the archive
/// copy used to block the executor for the whole install directory).
async fn copy_dir_recursive(src: &Path, dst: &Path) -> VersionStoreResult<()> {
    tokio::fs::create_dir_all(dst)
        .await
        .map_err(VersionStoreError::Io)?;

    let mut read = tokio::fs::read_dir(src)
        .await
        .map_err(VersionStoreError::Io)?;
    while let Some(entry) = read.next_entry().await.map_err(VersionStoreError::Io)? {
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        let metadata = entry.metadata().await.map_err(VersionStoreError::Io)?;
        if metadata.is_dir() {
            Box::pin(copy_dir_recursive(&src_path, &dst_path)).await?;
        } else {
            tokio::fs::copy(&src_path, &dst_path)
                .await
                .map_err(VersionStoreError::Io)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn archive_and_list_newest_first() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());

        let app_name = "test-app";

        // Create three version dirs with distinct content.
        for ver in ["1.0.0", "2.0.0", "1.5.0"] {
            let src = root.path().join(format!("src_{ver}"));
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(src.join("version.txt"), ver).unwrap();

            // Stagger creation times so ordering is deterministic.
            std::thread::sleep(std::time::Duration::from_millis(10));
            store.archive(app_name, ver, &src).await.unwrap();
        }

        let list = store.list(app_name).await.unwrap();
        assert_eq!(list.len(), 3);

        // Newest first: 1.5.0 was created last.
        assert_eq!(list[0].version, "1.5.0");
        assert_eq!(list[1].version, "2.0.0");
        assert_eq!(list[2].version, "1.0.0");
    }

    #[tokio::test]
    async fn list_empty_for_unknown_app() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());
        let list = store.list("nonexistent").await.unwrap();
        assert!(list.is_empty());
    }

    #[test]
    fn safe_dir_name_flattens_unsafe_labels() {
        assert_eq!(safe_dir_name("test-app"), "test-app");
        assert_eq!(safe_dir_name("v1.0.0"), "v1.0.0");
        // Separators and Windows-illegal characters become underscores.
        assert_eq!(safe_dir_name(r"..\..\evil"), ".._.._evil");
        assert_eq!(
            safe_dir_name("a/b\\c:d*e?f\"g<h>i|j"),
            "a_b_c_d_e_f_g_h_i_j"
        );
        // Control characters.
        assert_eq!(safe_dir_name("app\0name"), "app_name");
        // Degenerate labels collapse to a single underscore.
        assert_eq!(safe_dir_name(""), "_");
        assert_eq!(safe_dir_name("."), "_");
        assert_eq!(safe_dir_name(".."), "_");
    }

    /// An app name or version tag that tries to escape the versions root is
    /// flattened, so the archive stays under the root (defence in depth — the
    /// intake validation rejects such labels up front).
    #[tokio::test]
    async fn archive_cannot_escape_versions_root() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());
        let src = root.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("f.txt"), "x").unwrap();

        let escaped_app = "..\\..\\escaped";
        let escaped_ver = "..\\..\\escaped-ver";
        let path = store.archive(escaped_app, escaped_ver, &src).await.unwrap();

        // The returned archive path must live under the versions root.
        assert!(path.starts_with(root.path()), "{path:?} escaped the root");
        // And the flattened name is what landed on disk.
        let listed = store.list(escaped_app).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].version, safe_dir_name(escaped_ver));
    }

    #[tokio::test]
    async fn rollback_restores_version() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());

        let app_name = "test-app";
        let live = root.path().join("live");

        // Archive a version.
        let src = root.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("version.txt"), b"3.0.0").unwrap();
        store.archive(app_name, "3.0.0", &src).await.unwrap();

        // Set up a live dir with older content.
        std::fs::create_dir_all(&live).unwrap();
        std::fs::write(live.join("version.txt"), b"1.0.0").unwrap();

        // Rollback.
        assert!(store.rollback(app_name, "3.0.0", &live).await.is_ok());
        let contents = std::fs::read_to_string(live.join("version.txt")).unwrap();
        assert_eq!(contents, "3.0.0");
    }

    #[tokio::test]
    async fn rollback_not_found() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());
        let live = root.path().join("live");
        let result = store.rollback("app", "9.9.9", &live).await;
        assert!(matches!(result, Err(VersionStoreError::NotFound { .. })));
    }

    #[tokio::test]
    async fn prune_keeps_n_newest() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());

        let app_name = "test-app";
        for ver in ["1.0.0", "2.0.0", "3.0.0", "4.0.0"] {
            let src = root.path().join(format!("src_{ver}"));
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(src.join("version.txt"), ver).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(10));
            store.archive(app_name, ver, &src).await.unwrap();
        }

        // Keep only 2 newest.
        let removed = store.prune(app_name, 2).await.unwrap();
        assert_eq!(removed.len(), 2);
        assert!(removed.contains(&"1.0.0".to_string()));
        assert!(removed.contains(&"2.0.0".to_string()));
        assert!(!removed.contains(&"3.0.0".to_string()));
        assert!(!removed.contains(&"4.0.0".to_string()));

        // Remaining list should have exactly 2 entries.
        let list = store.list(app_name).await.unwrap();
        assert_eq!(list.len(), 2);
    }

    #[tokio::test]
    async fn prune_no_op_when_under_limit() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());

        let app_name = "test-app";
        let src = root.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        store.archive(app_name, "1.0.0", &src).await.unwrap();

        let removed = store.prune(app_name, 10).await.unwrap();
        assert!(removed.is_empty());
    }

    #[tokio::test]
    async fn remove_specific_version() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());

        let app_name = "test-app";
        let src = root.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        store.archive(app_name, "1.0.0", &src).await.unwrap();

        assert!(store.remove(app_name, "1.0.0").await.is_ok());
        let list = store.list(app_name).await.unwrap();
        assert!(list.is_empty());
    }

    #[tokio::test]
    async fn remove_nonexistent_returns_error() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());
        let result = store.remove("app", "1.0.0").await;
        assert!(matches!(result, Err(VersionStoreError::NotFound { .. })));
    }

    #[tokio::test]
    async fn archive_creates_versioned_directory() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());

        let app_name = "test-app";
        let src = root.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("file.txt"), b"content").unwrap();

        let archived = store.archive(app_name, "1.0.0", &src).await.unwrap();
        assert!(archived.exists());
        assert!(archived.join("file.txt").exists());
        let contents = std::fs::read_to_string(archived.join("file.txt")).unwrap();
        assert_eq!(contents, "content");
    }

    #[test]
    fn version_label_tiebreak_is_case_insensitive_desc() {
        use std::cmp::Ordering;
        // "2.0.0" is newer than "1.0.0" → sorts first (Less = a before b).
        assert_eq!(version_label_tiebreak("2.0.0", "1.0.0"), Ordering::Less);
        assert_eq!(version_label_tiebreak("1.0.0", "2.0.0"), Ordering::Greater);
        // Case-insensitive: "Beta" beats "alpha" in descending order.
        assert_eq!(version_label_tiebreak("Beta", "alpha"), Ordering::Less);
        assert_eq!(version_label_tiebreak("beta", "ALPHA"), Ordering::Less);
    }

    #[tokio::test]
    async fn list_returns_versions_for_app() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());

        let app_name = "test-app";
        let src = root.path().join("src");
        std::fs::create_dir_all(&src).unwrap();

        store.archive(app_name, "1.0.0", &src).await.unwrap();
        store.archive(app_name, "2.0.0", &src).await.unwrap();

        let list = store.list(app_name).await.unwrap();
        assert_eq!(list.len(), 2);
        // Newest first.
        assert_eq!(list[0].version, "2.0.0");
        assert_eq!(list[1].version, "1.0.0");
    }

    #[tokio::test]
    async fn root_returns_versions_root() {
        let dir = TempDir::new().unwrap();
        let store = VersionStore::new(dir.path());
        assert_eq!(store.root(), dir.path());
    }

    #[tokio::test]
    async fn new_creates_store() {
        let dir = TempDir::new().unwrap();
        let _store = VersionStore::new(dir.path());
    }

    #[tokio::test]
    async fn prune_empty_app() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());
        let removed = store.prune("nonexistent", 5).await.unwrap();
        assert!(removed.is_empty());
    }

    #[tokio::test]
    async fn archive_creates_unique_directories() {
        let root = TempDir::new().unwrap();
        let store = VersionStore::new(root.path());

        let app_name = "test-app";
        let src1 = root.path().join("src1");
        let src2 = root.path().join("src2");
        std::fs::create_dir_all(&src1).unwrap();
        std::fs::create_dir_all(&src2).unwrap();
        std::fs::write(src1.join("file.txt"), b"v1").unwrap();
        std::fs::write(src2.join("file.txt"), b"v2").unwrap();

        let arch1 = store.archive(app_name, "1.0.0", &src1).await.unwrap();
        std::thread::sleep(std::time::Duration::from_millis(10));
        let arch2 = store.archive(app_name, "2.0.0", &src2).await.unwrap();

        assert_ne!(arch1, arch2);
        assert!(arch1.exists());
        assert!(arch2.exists());
    }
}
