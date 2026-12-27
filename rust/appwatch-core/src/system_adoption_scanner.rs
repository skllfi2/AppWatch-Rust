//! SystemAdoptionScanner — scans OS landscape to discover installed CLI/portable tools.
//! Ported from C# AppWatch.Core.Domain.SystemAdoptionScanner.
//!
//! Scans PATH, .cargo/bin, npm, pipx, local tools directories to discover
//! previously installed CLI and portable tools and match them against known repositories.

use crate::models::{AppCategory, AppSourceOrigin, CatalogEntry, TrackedApp};
use std::path::Path;

/// Source of a discovered binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdoptionSource {
    PathEnvironment,
    CargoBin,
    NpmGlobal,
    PipxBin,
    GoBin,
    DotnetTools,
    CustomDirectory,
}

/// A discovered binary executable.
#[derive(Debug, Clone)]
pub struct DiscoveredBinary {
    pub file_path: String,
    pub file_name: String,
    pub product_name: Option<String>,
    pub file_version: Option<String>,
    pub source: AdoptionSource,
    pub detected_repo_owner: Option<String>,
    pub detected_repo_name: Option<String>,
}

/// System adoption scanner — discovers and matches installed tools.
pub struct SystemAdoptionScanner;

impl SystemAdoptionScanner {
    /// Match a discovered binary candidate against the catalog of known repositories.
    ///
    /// Priority:
    /// 1. Exact ExecutableName match
    /// 2. Exact ProductName match
    /// 3. Name or RepoName match
    pub fn try_match(
        candidate: &DiscoveredBinary,
        catalog: &[CatalogEntry],
    ) -> Option<CatalogEntry> {
        // 1. Direct executable name match
        let exe_match = catalog.iter().find(|c| {
            if let Some(ref exe_name) = c.executable_name {
                !exe_name.is_empty() && exe_name.eq_ignore_ascii_case(&candidate.file_name)
            } else {
                false
            }
        });
        if let Some(entry) = exe_match {
            return Some(entry.clone());
        }

        // 2. File name without extension match with RepoName or ExecutableName
        let name_without_ext = Path::new(&candidate.file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&candidate.file_name);

        let base_match = catalog.iter().find(|c| {
            c.repo_name.eq_ignore_ascii_case(name_without_ext)
                || (c.executable_name.as_ref().is_some_and(|exe| {
                    Path::new(exe)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(|stem| stem.eq_ignore_ascii_case(name_without_ext))
                }))
        });
        if let Some(entry) = base_match {
            return Some(entry.clone());
        }

        // 3. ProductName from PE header match
        if let Some(ref product_name) = candidate.product_name
            && !product_name.trim().is_empty() {
                let product_match = catalog.iter().find(|c| {
                    c.name.eq_ignore_ascii_case(product_name)
                        || c.repo_name.eq_ignore_ascii_case(product_name)
                });
                if let Some(entry) = product_match {
                    return Some(entry.clone());
                }
            }

        None
    }

    /// Build a TrackedApp entity for In-Place management (without moving original user files).
    pub fn create_in_place_tracked_app(
        binary: &DiscoveredBinary,
        catalog: &CatalogEntry,
    ) -> TrackedApp {
        let install_dir = Path::new(&binary.file_path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let category = if let Some(ref cat_str) = catalog.category {
            if !cat_str.is_empty() {
                // Try to parse category from string
                Self::parse_category(cat_str)
            } else {
                AppCategory::Uncategorized
            }
        } else {
            AppCategory::Uncategorized
        };

        let mut app = TrackedApp::new(
            catalog.name.clone(),
            catalog.repo_owner.clone(),
            catalog.repo_name.clone(),
        );

        app.description = catalog.description.clone();
        app.install_directory = Some(install_dir);
        app.executable_name = Some(
            Path::new(&binary.file_path)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
        );
        app.current_version = binary.file_version.clone();
        app.update_kind = catalog.update_kind;
        app.category = category;
        app.source_origin = AppSourceOrigin::LocalInPlace;
        app.is_in_place_install = true;
        app.enabled = true;

        app
    }

    /// Extract PE FileVersionInfo metadata from a Windows executable safely.
    #[cfg(windows)]
    pub fn inspect_executable(file_path: &str, source: AdoptionSource) -> DiscoveredBinary {
        let file_name = Path::new(file_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        let mut product_name = None;
        let mut file_version = None;

        // Try to read PE version info
        if let Ok(metadata) = std::fs::metadata(file_path)
            && metadata.is_file() {
                // Use winapi to read version info
                // For now, we'll use a simplified approach
                // In a full implementation, you'd use GetFileVersionInfoSizeW and GetFileVersionInfoW
                product_name = None;
                file_version = None;
            }

        DiscoveredBinary {
            file_path: file_path.to_string(),
            file_name,
            product_name,
            file_version,
            source,
            detected_repo_owner: None,
            detected_repo_name: None,
        }
    }

    /// Extract PE FileVersionInfo metadata (non-Windows stub).
    #[cfg(not(windows))]
    pub fn inspect_executable(file_path: &str, source: AdoptionSource) -> DiscoveredBinary {
        let file_name = Path::new(file_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        DiscoveredBinary {
            file_path: file_path.to_string(),
            file_name,
            product_name: None,
            file_version: None,
            source,
            detected_repo_owner: None,
            detected_repo_name: None,
        }
    }

    /// Scan a directory for executable files (.exe on Windows, any on Unix).
    pub fn scan_directory(
        directory: &str,
        source: AdoptionSource,
        top_directory_only: bool,
    ) -> Vec<DiscoveredBinary> {
        let mut result = Vec::new();

        if !Path::new(directory).exists() {
            return result;
        }

        let entries = match std::fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(_) => return result, // Tolerate permission denied
        };

        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue,
            };

            let path = entry.path();

            // Skip directories if top_directory_only is true
            if top_directory_only && path.is_dir() {
                continue;
            }

            // Check if it's an executable
            #[cfg(windows)]
            let is_exe = path
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("exe"))
                .unwrap_or(false);

            #[cfg(not(windows))]
            let is_exe = {
                // On Unix, check if file is executable
                path.is_file()
                    && std::os::unix::fs::PermissionsExt::from_metadata(&entry.metadata().unwrap())
                        .mode()
                        & 0o111
                        != 0
            };

            if is_exe {
                let file_path = path.to_string_lossy().to_string();
                result.push(Self::inspect_executable(&file_path, source));
            }
        }

        result
    }

    /// Parse category from string (case-insensitive).
    fn parse_category(cat_str: &str) -> AppCategory {
        match cat_str.to_lowercase().as_str() {
            "devtoolsandcli" | "development" | "dev" | "devtools" => AppCategory::DevToolsAndCli,
            "aiandllm" | "ai" => AppCategory::AiAndLlm,
            "media" => AppCategory::Media,
            "network" => AppCategory::Network,
            "productivity" => AppCategory::Productivity,
            "systemutilities" | "utility" | "utilities" | "system" | "security" => {
                AppCategory::SystemUtilities
            }
            _ => AppCategory::Uncategorized,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::UpdateKind;

    #[test]
    fn test_try_match_exact_executable_name() {
        let candidate = DiscoveredBinary {
            file_path: "C:\\tools\\git.exe".to_string(),
            file_name: "git.exe".to_string(),
            product_name: None,
            file_version: None,
            source: AdoptionSource::PathEnvironment,
            detected_repo_owner: None,
            detected_repo_name: None,
        };

        let catalog = vec![CatalogEntry {
            name: "Git".to_string(),
            repo_owner: "git".to_string(),
            repo_name: "git".to_string(),
            description: Some("Version control".to_string()),
            category: Some("devtools".to_string()),
            source: "seed".to_string(),
            update_kind: UpdateKind::PortableZip,
            strategy: crate::models::UpdateStrategy::Auto,
            winget_package_id: None,
            executable_name: Some("git.exe".to_string()),
        }];

        let result = SystemAdoptionScanner::try_match(&candidate, &catalog);
        assert!(result.is_some());
        assert_eq!(result.unwrap().name, "Git");
    }

    #[test]
    fn test_try_match_product_name() {
        let candidate = DiscoveredBinary {
            file_path: "C:\\tools\\app.exe".to_string(),
            file_name: "app.exe".to_string(),
            product_name: Some("MyApp".to_string()),
            file_version: None,
            source: AdoptionSource::CustomDirectory,
            detected_repo_owner: None,
            detected_repo_name: None,
        };

        let catalog = vec![CatalogEntry {
            name: "MyApp".to_string(),
            repo_owner: "myapp".to_string(),
            repo_name: "myapp".to_string(),
            description: None,
            category: None,
            source: "seed".to_string(),
            update_kind: UpdateKind::PortableZip,
            strategy: crate::models::UpdateStrategy::Auto,
            winget_package_id: None,
            executable_name: None,
        }];

        let result = SystemAdoptionScanner::try_match(&candidate, &catalog);
        assert!(result.is_some());
        assert_eq!(result.unwrap().name, "MyApp");
    }

    #[test]
    fn test_try_match_no_match() {
        let candidate = DiscoveredBinary {
            file_path: "C:\\tools\\unknown.exe".to_string(),
            file_name: "unknown.exe".to_string(),
            product_name: None,
            file_version: None,
            source: AdoptionSource::PathEnvironment,
            detected_repo_owner: None,
            detected_repo_name: None,
        };

        let catalog = vec![CatalogEntry {
            name: "Git".to_string(),
            repo_owner: "git".to_string(),
            repo_name: "git".to_string(),
            description: None,
            category: None,
            source: "seed".to_string(),
            update_kind: UpdateKind::PortableZip,
            strategy: crate::models::UpdateStrategy::Auto,
            winget_package_id: None,
            executable_name: Some("git.exe".to_string()),
        }];

        let result = SystemAdoptionScanner::try_match(&candidate, &catalog);
        assert!(result.is_none());
    }

    #[test]
    fn test_create_in_place_tracked_app() {
        let binary = DiscoveredBinary {
            file_path: "C:\\tools\\git.exe".to_string(),
            file_name: "git.exe".to_string(),
            product_name: Some("Git".to_string()),
            file_version: Some("2.40.0".to_string()),
            source: AdoptionSource::PathEnvironment,
            detected_repo_owner: None,
            detected_repo_name: None,
        };

        let catalog = CatalogEntry {
            name: "Git".to_string(),
            repo_owner: "git".to_string(),
            repo_name: "git".to_string(),
            description: Some("Version control".to_string()),
            category: Some("devtools".to_string()),
            source: "seed".to_string(),
            update_kind: UpdateKind::PortableZip,
            strategy: crate::models::UpdateStrategy::Auto,
            winget_package_id: None,
            executable_name: Some("git.exe".to_string()),
        };

        let app = SystemAdoptionScanner::create_in_place_tracked_app(&binary, &catalog);

        assert_eq!(app.name, "Git");
        assert_eq!(app.repo_owner, "git");
        assert_eq!(app.repo_name, "git");
        assert_eq!(app.current_version, Some("2.40.0".to_string()));
        assert!(app.is_in_place_install);
        assert_eq!(app.source_origin, AppSourceOrigin::LocalInPlace);
    }

    #[test]
    fn test_parse_category() {
        assert_eq!(
            SystemAdoptionScanner::parse_category("devtools"),
            AppCategory::DevToolsAndCli
        );
        assert_eq!(
            SystemAdoptionScanner::parse_category("AI"),
            AppCategory::AiAndLlm
        );
        assert_eq!(
            SystemAdoptionScanner::parse_category("system"),
            AppCategory::SystemUtilities
        );
        assert_eq!(
            SystemAdoptionScanner::parse_category("unknown"),
            AppCategory::Uncategorized
        );
    }

    #[test]
    fn test_scan_directory_nonexistent() {
        let result = SystemAdoptionScanner::scan_directory(
            "C:\\nonexistent\\dir",
            AdoptionSource::PathEnvironment,
            true,
        );
        assert!(result.is_empty());
    }
}
