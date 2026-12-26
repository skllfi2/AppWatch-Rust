//! File store — file verification, extraction, and safe replacement.
//! Ported from C# AppWatch.Infrastructure.System.FileStore.
//!
//! All mutating paths are atomic (write to temp, then rename) and every
//! extracted path is validated against the destination root to prevent
//! path-traversal via release tags.

use std::io::{self};
use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::io::AsyncReadExt;

/// Errors from file store operations.
#[derive(Debug, Error)]
pub enum FileStoreError {
    #[error("SHA-256 digest mismatch: expected {expected}, got {actual}")]
    DigestMismatch { expected: String, actual: String },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Path traversal detected: {path}")]
    PathTraversal { path: String },

    #[error("Archive error: {0}")]
    Archive(String),

    #[error("File not found: {path}")]
    NotFound { path: String },

    #[error("Unsupported archive format: {path}")]
    UnsupportedArchive { path: String },
}

pub type FileStoreResult<T> = Result<T, FileStoreError>;

/// File store — verification, extraction, and safe replacement of assets.
pub struct FileStore;

impl FileStore {
    pub fn new() -> Self {
        Self
    }

    /// Verify the SHA-256 digest of a file against an expected hex string.
    ///
    /// Reads the file in chunks to avoid loading large assets into memory.
    pub async fn verify_digest(&self, path: &Path, expected_sha256: &str) -> FileStoreResult<()> {
        use sha2::{Digest, Sha256};

        if !path.try_exists().map_err(FileStoreError::Io)? {
            return Err(FileStoreError::NotFound {
                path: path.display().to_string(),
            });
        }

        let mut file = tokio::fs::File::open(path)
            .await
            .map_err(FileStoreError::Io)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];

        loop {
            let n = file.read(&mut buffer).await.map_err(FileStoreError::Io)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }

        let result = hasher.finalize();
        let actual = hex::encode(result);

        if actual.eq_ignore_ascii_case(expected_sha256) {
            Ok(())
        } else {
            Err(FileStoreError::DigestMismatch {
                expected: expected_sha256.to_string(),
                actual,
            })
        }
    }

    /// Extract an archive (zip, tar.gz, or single file) into a staging directory.
    ///
    /// Every extracted entry is validated against `staging_dir` to prevent
    /// path-traversal attacks (e.g. `../../../etc/passwd` in a release tag).
    /// Returns the list of extracted file paths relative to `staging_dir`.
    pub async fn extract_to_staging(
        &self,
        archive_path: &Path,
        staging_dir: &Path,
    ) -> FileStoreResult<Vec<PathBuf>> {
        if !archive_path.try_exists().map_err(FileStoreError::Io)? {
            return Err(FileStoreError::NotFound {
                path: archive_path.display().to_string(),
            });
        }

        tokio::fs::create_dir_all(staging_dir)
            .await
            .map_err(FileStoreError::Io)?;

        let extension = archive_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        let extracted = match extension.as_str() {
            "zip" => {
                self.extract_zip_to_staging(archive_path, staging_dir)
                    .await?
            }
            "gz" if self.is_tar_gz(archive_path) => {
                self.extract_tar_gz_to_staging(archive_path, staging_dir)
                    .await?
            }
            "exe" | "msi" | "dll" => {
                // Single-file asset: copy as-is into staging with the original name.
                let file_name =
                    archive_path
                        .file_name()
                        .ok_or_else(|| FileStoreError::UnsupportedArchive {
                            path: archive_path.display().to_string(),
                        })?;
                let dest = staging_dir.join(file_name);
                tokio::fs::copy(archive_path, &dest)
                    .await
                    .map_err(FileStoreError::Io)?;
                vec![dest]
            }
            _ => {
                return Err(FileStoreError::UnsupportedArchive {
                    path: archive_path.display().to_string(),
                });
            }
        };

        Ok(extracted)
    }

    /// Atomic file replacement: write `replacement` into a temp file next to
    /// `target`, then atomically rename over `target`.
    ///
    /// The temp file is cleaned up on failure.
    pub async fn safe_replace_file(
        &self,
        target: &Path,
        replacement: &Path,
    ) -> FileStoreResult<()> {
        if !replacement.try_exists().map_err(FileStoreError::Io)? {
            return Err(FileStoreError::NotFound {
                path: replacement.display().to_string(),
            });
        }

        let parent = target.parent().ok_or_else(|| {
            FileStoreError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "target has no parent directory",
            ))
        })?;

        tokio::fs::create_dir_all(parent)
            .await
            .map_err(FileStoreError::Io)?;

        // Temp name next to target so rename stays on the same volume.
        let temp_name = format!(
            ".{}.tmp.{}",
            target
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file"),
            std::process::id()
        );
        let temp_path = parent.join(temp_name);

        // Copy replacement → temp.
        tokio::fs::copy(replacement, &temp_path)
            .await
            .map_err(FileStoreError::Io)?;

        // Atomic rename over target (fails cross-volume, which is by design).
        if let Err(e) = tokio::fs::rename(&temp_path, target).await {
            // Best-effort cleanup of the temp file.
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(FileStoreError::Io(e));
        }

        Ok(())
    }

    /// Replace `target_dir` with a backup copy at `backup_dir`.
    ///
    /// Moves `target_dir` to `backup_dir`, then moves `replacement_dir` into
    /// `target_dir`'s place. If anything fails after the backup is created,
    /// the caller can use [`restore_backup`] to roll back.
    pub async fn replace_with_rollback(
        &self,
        target_dir: &Path,
        replacement_dir: &Path,
        backup_dir: &Path,
    ) -> FileStoreResult<()> {
        if !target_dir.try_exists().map_err(FileStoreError::Io)? {
            return Err(FileStoreError::NotFound {
                path: target_dir.display().to_string(),
            });
        }

        if !replacement_dir.try_exists().map_err(FileStoreError::Io)? {
            return Err(FileStoreError::NotFound {
                path: replacement_dir.display().to_string(),
            });
        }

        // Ensure backup_dir parent exists.
        if let Some(parent) = backup_dir.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(FileStoreError::Io)?;
        }

        // Move target_dir → backup_dir.
        tokio::fs::rename(target_dir, backup_dir)
            .await
            .map_err(FileStoreError::Io)?;

        // Move replacement_dir → target_dir's old location.
        if let Err(e) = tokio::fs::rename(replacement_dir, target_dir).await {
            // Attempt rollback: move backup back to target_dir.
            let _ = tokio::fs::rename(backup_dir, target_dir).await;
            return Err(FileStoreError::Io(e));
        }

        Ok(())
    }

    /// Restore `target_dir` from `backup_dir`, discarding any current content.
    ///
    /// Moves `backup_dir` over `target_dir` (atomic rename).
    pub async fn restore_backup(
        &self,
        backup_dir: &Path,
        target_dir: &Path,
    ) -> FileStoreResult<()> {
        if !backup_dir.try_exists().map_err(FileStoreError::Io)? {
            return Err(FileStoreError::NotFound {
                path: backup_dir.display().to_string(),
            });
        }

        // Remove existing target if present.
        if target_dir.try_exists().map_err(FileStoreError::Io)? {
            tokio::fs::remove_dir_all(target_dir)
                .await
                .map_err(FileStoreError::Io)?;
        }

        // Ensure parent of target exists.
        if let Some(parent) = target_dir.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(FileStoreError::Io)?;
        }

        tokio::fs::rename(backup_dir, target_dir)
            .await
            .map_err(FileStoreError::Io)?;
        Ok(())
    }

    /// Discard (delete) a backup directory.
    pub async fn discard_backup(&self, backup_dir: &Path) -> FileStoreResult<()> {
        if !backup_dir.try_exists().map_err(FileStoreError::Io)? {
            return Ok(()); // already gone
        }
        tokio::fs::remove_dir_all(backup_dir)
            .await
            .map_err(FileStoreError::Io)?;
        Ok(())
    }

    // ── private helpers ──────────────────────────────────────────────

    fn is_tar_gz(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("gz"))
            .unwrap_or(false)
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.to_lowercase().ends_with(".tar.gz"))
                .unwrap_or(false)
    }

    async fn extract_zip_to_staging(
        &self,
        archive_path: &Path,
        staging_dir: &Path,
    ) -> FileStoreResult<Vec<PathBuf>> {
        // zip crate requires sync Read + Seek; open sync file for archive reading.
        let file = std::fs::File::open(archive_path).map_err(FileStoreError::Io)?;
        let mut reader =
            zip::ZipArchive::new(file).map_err(|e| FileStoreError::Archive(e.to_string()))?;

        let canonical_staging = staging_dir.canonicalize().map_err(FileStoreError::Io)?;

        let mut extracted = Vec::new();

        for i in 0..reader.len() {
            let mut entry = reader
                .by_index(i)
                .map_err(|e| FileStoreError::Archive(e.to_string()))?;

            let entry_name =
                entry
                    .enclosed_name()
                    .ok_or_else(|| FileStoreError::PathTraversal {
                        path: entry
                            .name()
                            .unwrap_or_else(|_| "unknown".into())
                            .to_string(),
                    })?;

            let target_path = staging_dir.join(entry_name);

            // Path traversal protection: canonicalize and verify prefix.
            // For files that don't exist yet (being extracted), canonicalize
            // the parent directory and join with the file name.
            let canonical_target = target_path
                .canonicalize()
                .or_else(|_| {
                    target_path
                        .parent()
                        .unwrap_or(target_path.as_ref())
                        .canonicalize()
                        .map(|p| p.join(target_path.file_name().unwrap_or_default()))
                        .or_else(|_| Ok(target_path.to_path_buf()))
                })
                .map_err(FileStoreError::Io)?;
            if !canonical_target.starts_with(&canonical_staging) {
                return Err(FileStoreError::PathTraversal {
                    path: target_path.display().to_string(),
                });
            }

            if entry.is_dir() {
                std::fs::create_dir_all(&target_path).map_err(FileStoreError::Io)?;
            } else {
                if let Some(parent) = target_path.parent() {
                    std::fs::create_dir_all(parent).map_err(FileStoreError::Io)?;
                }
                let mut out_file =
                    std::fs::File::create(&target_path).map_err(FileStoreError::Io)?;
                io::copy(&mut entry, &mut out_file).map_err(FileStoreError::Io)?;
            }

            extracted.push(target_path);
        }

        Ok(extracted)
    }

    async fn extract_tar_gz_to_staging(
        &self,
        archive_path: &Path,
        staging_dir: &Path,
    ) -> FileStoreResult<Vec<PathBuf>> {
        let file = std::fs::File::open(archive_path).map_err(FileStoreError::Io)?;
        let gz = flate2::read::GzDecoder::new(file);
        let mut archive = tar::Archive::new(gz);

        let canonical_staging = staging_dir.canonicalize().map_err(FileStoreError::Io)?;

        let mut extracted = Vec::new();

        for entry in archive
            .entries()
            .map_err(|e| FileStoreError::Archive(e.to_string()))?
        {
            let mut entry = entry.map_err(|e| FileStoreError::Archive(e.to_string()))?;
            let entry_path = entry
                .path()
                .map_err(|e| FileStoreError::Archive(e.to_string()))?;

            let target_path = staging_dir.join(entry_path.as_ref());

            // Path traversal protection.
            let canonical_target = target_path
                .canonicalize()
                .or_else(|_| {
                    target_path
                        .parent()
                        .unwrap_or(target_path.as_ref())
                        .canonicalize()
                        .map(|p| p.join(target_path.file_name().unwrap_or_default()))
                        .or_else(|_| Ok(target_path.to_path_buf()))
                })
                .map_err(FileStoreError::Io)?;
            if !canonical_target.starts_with(&canonical_staging) {
                return Err(FileStoreError::PathTraversal {
                    path: target_path.display().to_string(),
                });
            }

            entry
                .unpack_in(target_path.parent().unwrap_or(staging_dir))
                .map_err(|e| FileStoreError::Archive(e.to_string()))?;

            extracted.push(target_path);
        }

        Ok(extracted)
    }
}

impl Default for FileStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    fn sha256_hex(data: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(data);
        hex::encode(hasher.finalize())
    }

    #[tokio::test]
    async fn verify_digest_matches() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.bin");
        let content = b"hello world";
        std::fs::write(&file, content).unwrap();

        let store = FileStore::new();
        let expected = sha256_hex(content);
        assert!(store.verify_digest(&file, &expected).await.is_ok());
    }

    #[tokio::test]
    async fn verify_digest_mismatch() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.bin");
        std::fs::write(&file, b"hello").unwrap();

        let store = FileStore::new();
        let result = store.verify_digest(&file, "deadbeef").await;
        assert!(matches!(result, Err(FileStoreError::DigestMismatch { .. })));
    }

    #[tokio::test]
    async fn verify_digest_not_found() {
        let store = FileStore::new();
        let result = store
            .verify_digest(Path::new("/nonexistent/file.bin"), "deadbeef")
            .await;
        assert!(matches!(result, Err(FileStoreError::NotFound { .. })));
    }

    #[tokio::test]
    async fn safe_replace_file_atomic() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("target.txt");
        let replacement = dir.path().join("replacement.txt");
        std::fs::write(&target, b"old").unwrap();
        std::fs::write(&replacement, b"new").unwrap();

        let store = FileStore::new();
        assert!(store.safe_replace_file(&target, &replacement).await.is_ok());

        let contents = std::fs::read_to_string(&target).unwrap();
        assert_eq!(contents, "new");
        // Temp file should not remain.
        let tmp_files: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(tmp_files.is_empty());
    }

    #[tokio::test]
    async fn extract_zip_protects_against_traversal() {
        let dir = TempDir::new().unwrap();
        let staging = dir.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();

        // Create a zip with a traversal entry.
        let zip_path = dir.path().join("traversal.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::FileOptions::<()>::default();
            zip.start_file("../../../evil.txt", options).unwrap();
            zip.write_all(b"evil").unwrap();
            zip.finish().unwrap();
        }

        let store = FileStore::new();
        let result = store.extract_to_staging(&zip_path, &staging).await;
        assert!(matches!(result, Err(FileStoreError::PathTraversal { .. })));
    }

    #[tokio::test]
    async fn extract_single_file() {
        let dir = TempDir::new().unwrap();
        let staging = dir.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();

        let exe_path = dir.path().join("app.exe");
        std::fs::write(&exe_path, b"PE executable").unwrap();

        let store = FileStore::new();
        let extracted = store.extract_to_staging(&exe_path, &staging).await.unwrap();
        assert_eq!(extracted.len(), 1);
        assert!(extracted[0].ends_with("app.exe"));

        let contents = std::fs::read_to_string(&extracted[0]).unwrap();
        assert_eq!(contents, "PE executable");
    }

    #[tokio::test]
    async fn replace_with_rollback_and_restore() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("app");
        let replacement = dir.path().join("app_new");
        let backup = dir.path().join("app_backup");

        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("version.txt"), b"1.0.0").unwrap();
        std::fs::create_dir_all(&replacement).unwrap();
        std::fs::write(replacement.join("version.txt"), b"2.0.0").unwrap();

        let store = FileStore::new();
        assert!(
            store
                .replace_with_rollback(&target, &replacement, &backup)
                .await
                .is_ok()
        );

        // Target now has new version.
        let contents = std::fs::read_to_string(target.join("version.txt")).unwrap();
        assert_eq!(contents, "2.0.0");
        // Backup has old version.
        let backup_contents = std::fs::read_to_string(backup.join("version.txt")).unwrap();
        assert_eq!(backup_contents, "1.0.0");

        // Restore rollback.
        assert!(store.restore_backup(&backup, &target).await.is_ok());
        let restored = std::fs::read_to_string(target.join("version.txt")).unwrap();
        assert_eq!(restored, "1.0.0");
    }

    #[tokio::test]
    async fn discard_backup_removes_directory() {
        let dir = TempDir::new().unwrap();
        let backup = dir.path().join("backup");
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::write(backup.join("file.txt"), b"data").unwrap();

        let store = FileStore::new();
        assert!(store.discard_backup(&backup).await.is_ok());
        assert!(!backup.exists());
    }
}
