//! AppPaths — data/config/install paths, mirroring C# AppWatch.Core.Domain.AppPaths.
//! Supports both installed mode (%LocalAppData%\AppWatchData) and True Portable
//! Mode (via portable.flag next to the executable), plus legacy-path migration.

use std::path::PathBuf;
use thiserror::Error;

/// Errors from AppPaths operations.
#[derive(Debug, Error)]
pub enum AppPathsError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Could not determine executable directory")]
    ExeDirNotFound,
}

/// AppPaths resolves all on-disk locations used by AppWatch.
///
/// In normal (installed) mode:
///   - DataRoot        = %LocalAppData%\AppWatchData
///   - ConfigDirectory = %AppData%\AppWatch
///   - ConfigFile      = %AppData%\AppWatch\config.json
///
/// In portable mode (when `portable.flag` sits next to the executable):
///   - DataRoot        = <exe-dir>\Data
///   - ConfigDirectory = <exe-dir>\Data\Config
///   - ConfigFile      = <exe-dir>\Data\Config\config.json
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_root: PathBuf,
    pub config_directory: PathBuf,
    pub config_file: PathBuf,
    pub apps_root: PathBuf,
    pub versions_root: PathBuf,
    pub logs_root: PathBuf,
    pub history_file: PathBuf,
    pub journal_file: PathBuf,
    pub portable: bool,
    pub exe_dir: PathBuf,
}

impl AppPaths {
    /// Resolve paths based on the executable directory.
    ///
    /// If `<exe_dir>/portable.flag` exists, portable mode is used and all
    /// data lives under `<exe_dir>/Data/`. Otherwise standard Windows
    /// %LocalAppData% / %AppData% folders are used.
    pub fn resolve(exe_dir: impl Into<PathBuf>) -> Result<Self, AppPathsError> {
        let exe_dir = exe_dir.into();
        let portable_flag = exe_dir.join("portable.flag");
        let portable = portable_flag.try_exists().map_err(AppPathsError::Io)?;

        let (data_root, config_directory) = if portable {
            let data_root = exe_dir.join("Data");
            let config_directory = data_root.join("Config");
            (data_root, config_directory)
        } else {
            let local_app_data = std::env::var("LOCALAPPDATA")
                .map(PathBuf::from)
                .map_err(|_| AppPathsError::ExeDirNotFound)?
                .join("AppWatchData");
            let roaming_app_data = std::env::var("APPDATA")
                .map(PathBuf::from)
                .map_err(|_| AppPathsError::ExeDirNotFound)?
                .join("AppWatch");
            (local_app_data, roaming_app_data)
        };

        let config_file = config_directory.join("config.json");
        let apps_root = data_root.join("Apps");
        let versions_root = data_root.join("Versions");
        let logs_root = data_root.join("logs");
        let history_file = data_root.join("history.json");
        let journal_file = data_root.join("journal.json");

        Ok(Self {
            data_root,
            config_directory,
            config_file,
            apps_root,
            versions_root,
            logs_root,
            history_file,
            journal_file,
            portable,
            exe_dir,
        })
    }

    /// Legacy install directory (%LocalAppData%\AppWatch\Apps) used prior to v0.2.2.
    pub fn legacy_install_root(&self) -> PathBuf {
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| self.exe_dir.clone())
            .join("AppWatch")
            .join("Apps")
    }

    /// Return whether portable mode is active.
    pub fn is_portable(&self) -> bool {
        self.portable
    }

    /// Ensure all required directories exist.
    pub fn ensure_dirs(&self) -> Result<(), AppPathsError> {
        for dir in [
            &self.data_root,
            &self.config_directory,
            &self.apps_root,
            &self.versions_root,
            &self.logs_root,
        ] {
            std::fs::create_dir_all(dir).map_err(AppPathsError::Io)?;
        }
        Ok(())
    }
}

impl Default for AppPaths {
    fn default() -> Self {
        // Fallback for non-Windows / tests: resolve against current exe dir.
        Self::resolve(std::env::current_exe().unwrap_or_else(|_| PathBuf::from(".")))
            .unwrap_or_else(|_| Self {
                data_root: PathBuf::from("."),
                config_directory: PathBuf::from("."),
                config_file: PathBuf::from("."),
                apps_root: PathBuf::from("."),
                versions_root: PathBuf::from("."),
                logs_root: PathBuf::from("."),
                history_file: PathBuf::from("."),
                journal_file: PathBuf::from("."),
                portable: false,
                exe_dir: PathBuf::from("."),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn normal_mode_uses_standard_dirs() {
        // Can't easily override env dirs; just ensure resolve doesn't panic.
        let dir = TempDir::new().unwrap();
        let exe = dir.path().join("app.exe");
        let _ = std::fs::write(&exe, b"");
        let paths = AppPaths::resolve(&exe).unwrap();
        assert!(!paths.portable);
    }

    #[test]
    fn portable_flag_activates_portable_mode() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("portable.flag"), b"").unwrap();
        let paths = AppPaths::resolve(dir.path()).unwrap();
        assert!(paths.portable);
        assert_eq!(
            paths.config_file,
            dir.path().join("Data").join("Config").join("config.json")
        );
        assert_eq!(paths.apps_root, dir.path().join("Data").join("Apps"));
    }

    #[test]
    fn ensure_dirs_creates_directories() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("portable.flag"), b"").unwrap();
        let paths = AppPaths::resolve(dir.path()).unwrap();
        assert!(paths.ensure_dirs().is_ok());
        assert!(paths.data_root.exists());
        assert!(paths.config_directory.exists());
        assert!(paths.apps_root.exists());
    }

    #[test]
    fn portable_mode_sets_all_paths() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("portable.flag"), b"").unwrap();
        let paths = AppPaths::resolve(dir.path()).unwrap();
        assert!(paths.portable);
        assert_eq!(paths.data_root, dir.path().join("Data"));
        assert_eq!(
            paths.config_directory,
            dir.path().join("Data").join("Config")
        );
        assert_eq!(
            paths.config_file,
            dir.path().join("Data").join("Config").join("config.json")
        );
        assert_eq!(paths.apps_root, dir.path().join("Data").join("Apps"));
        assert_eq!(
            paths.versions_root,
            dir.path().join("Data").join("Versions")
        );
        assert_eq!(paths.logs_root, dir.path().join("Data").join("logs"));
    }

    #[test]
    fn ensure_dirs_creates_all_directories() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("portable.flag"), b"").unwrap();
        let paths = AppPaths::resolve(dir.path()).unwrap();
        assert!(paths.ensure_dirs().is_ok());
        assert!(paths.data_root.exists());
        assert!(paths.config_directory.exists());
        assert!(paths.apps_root.exists());
        assert!(paths.versions_root.exists());
        assert!(paths.logs_root.exists());
    }
}
