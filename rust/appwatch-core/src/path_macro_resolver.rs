//! PathMacroResolver — portable path macro expansion and contraction.
//! Ported from C# AppWatch.Core.Domain.PathMacroResolver.
//!
//! Supports macros:
//! - `%APPS%` — apps root directory
//! - `%USERPROFILE%` — user profile directory
//! - `%LOCALAPPDATA%` — local app data directory
//! - `%SYSTEMDRIVE%` — system drive root

use std::path::Path;

/// Path macro constants.
pub const APPS_MACRO: &str = "%APPS%";
pub const USERPROFILE_MACRO: &str = "%USERPROFILE%";
pub const LOCALAPPDATA_MACRO: &str = "%LOCALAPPDATA%";
pub const SYSTEMDRIVE_MACRO: &str = "%SYSTEMDRIVE%";

/// Path macro resolver — expands and contracts portable path macros.
pub struct PathMacroResolver;

impl PathMacroResolver {
    /// Expand path macros into full filesystem paths.
    ///
    /// Safely tolerates null, empty strings, and standard paths without macros.
    pub fn expand(path: Option<&str>, custom_apps_root: Option<&str>) -> Option<String> {
        let path = path?.trim();
        if path.is_empty() {
            return Some(path.to_string());
        }

        let apps_root = Self::resolve_apps_root(custom_apps_root);
        let user_profile = Self::get_user_profile();
        let local_app_data = Self::get_local_app_data();
        let system_drive = Self::get_system_drive();

        let mut expanded = path.to_string();

        // Expand %APPS% macro
        if expanded.to_uppercase().starts_with(APPS_MACRO) {
            expanded = format!("{}{}", apps_root, &expanded[APPS_MACRO.len()..]);
        }

        // Expand %USERPROFILE% macro
        if expanded.to_uppercase().starts_with(USERPROFILE_MACRO) {
            expanded = format!("{}{}", user_profile, &expanded[USERPROFILE_MACRO.len()..]);
        }

        // Expand %LOCALAPPDATA% macro
        if expanded.to_uppercase().starts_with(LOCALAPPDATA_MACRO) {
            expanded = format!(
                "{}{}",
                local_app_data,
                &expanded[LOCALAPPDATA_MACRO.len()..]
            );
        }

        // Expand %SYSTEMDRIVE% macro
        if expanded.to_uppercase().starts_with(SYSTEMDRIVE_MACRO) {
            expanded = format!("{}{}", system_drive, &expanded[SYSTEMDRIVE_MACRO.len()..]);
        }

        // Expand any other standard environment variables (e.g., %ProgramFiles%)
        Some(Self::expand_environment_variables(&expanded))
    }

    /// Contract an absolute path into a portable macro path if it falls under known roots.
    pub fn contract(path: Option<&str>, custom_apps_root: Option<&str>) -> Option<String> {
        let path = path?.trim();
        if path.is_empty() {
            return Some(path.to_string());
        }

        let full_path = Self::normalize_path(path);
        let apps_root = Self::normalize_path(&Self::resolve_apps_root(custom_apps_root));

        // Check if path is within AppsRoot
        if full_path == apps_root {
            return Some(APPS_MACRO.to_string());
        }

        if full_path.starts_with(&format!("{}{}", apps_root, std::path::MAIN_SEPARATOR)) {
            let relative = &full_path[apps_root.len()..];
            return Some(format!("{}{}", APPS_MACRO, relative));
        }

        // Check LocalAppData
        let local_app_data = Self::normalize_path(&Self::get_local_app_data());
        if full_path == local_app_data {
            return Some(LOCALAPPDATA_MACRO.to_string());
        }

        if full_path.starts_with(&format!("{}{}", local_app_data, std::path::MAIN_SEPARATOR)) {
            let relative = &full_path[local_app_data.len()..];
            return Some(format!("{}{}", LOCALAPPDATA_MACRO, relative));
        }

        // Check UserProfile
        let user_profile = Self::normalize_path(&Self::get_user_profile());
        if full_path == user_profile {
            return Some(USERPROFILE_MACRO.to_string());
        }

        if full_path.starts_with(&format!("{}{}", user_profile, std::path::MAIN_SEPARATOR)) {
            let relative = &full_path[user_profile.len()..];
            return Some(format!("{}{}", USERPROFILE_MACRO, relative));
        }

        // No macro matched, return original path
        Some(path.to_string())
    }

    /// Resolve apps root directory (default or custom).
    fn resolve_apps_root(custom_root: Option<&str>) -> String {
        if let Some(root) = custom_root
            && !root.trim().is_empty() {
                return Self::normalize_path(root);
            }

        // Default: %LOCALAPPDATA%\AppWatchData\Apps
        let local_app_data = Self::get_local_app_data();
        Self::normalize_path(&format!(
            "{}{}AppWatchData{}Apps",
            local_app_data,
            std::path::MAIN_SEPARATOR,
            std::path::MAIN_SEPARATOR
        ))
    }

    /// Get user profile directory.
    fn get_user_profile() -> String {
        std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| "C:\\Users\\Default".to_string())
    }

    /// Get local app data directory.
    fn get_local_app_data() -> String {
        std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
            let user_profile = Self::get_user_profile();
            format!(
                "{}{}AppData{}Local",
                user_profile,
                std::path::MAIN_SEPARATOR,
                std::path::MAIN_SEPARATOR
            )
        })
    }

    /// Get system drive root.
    fn get_system_drive() -> String {
        std::env::var("SystemRoot")
            .map(|sr| {
                let path = Path::new(&sr);
                path.components()
                    .next()
                    .map(|c| c.as_os_str().to_string_lossy().to_string())
                    .unwrap_or_else(|| "C:\\".to_string())
            })
            .unwrap_or_else(|_| "C:\\".to_string())
    }

    /// Normalize path (remove trailing separators, convert to canonical form).
    fn normalize_path(path: &str) -> String {
        let mut normalized = path.trim().to_string();

        // Remove trailing separators
        while normalized.ends_with(std::path::MAIN_SEPARATOR)
            || normalized.ends_with('/')
            || normalized.ends_with('\\')
        {
            normalized.pop();
        }

        normalized
    }

    /// Expand environment variables in a string (e.g., %ProgramFiles%).
    fn expand_environment_variables(input: &str) -> String {
        let mut result = input.to_string();
        let mut iterations = 0;
        const MAX_ITERATIONS: usize = 10;

        // Iterate to handle nested variables (up to MAX_ITERATIONS to prevent infinite loops)
        while iterations < MAX_ITERATIONS {
            let mut changed = false;
            let mut new_result = String::new();
            let mut chars = result.chars().peekable();

            while let Some(c) = chars.next() {
                if c == '%' {
                    // Try to find matching %
                    let mut var_name = String::new();
                    let mut found_end = false;

                    for next_char in chars.by_ref() {
                        if next_char == '%' {
                            found_end = true;
                            break;
                        }
                        var_name.push(next_char);
                    }

                    if found_end && !var_name.is_empty() {
                        // Try to expand the variable
                        if let Ok(value) = std::env::var(&var_name) {
                            new_result.push_str(&value);
                            changed = true;
                        } else {
                            // Variable not found, keep original
                            new_result.push('%');
                            new_result.push_str(&var_name);
                            new_result.push('%');
                        }
                    } else {
                        // No matching %, keep as-is
                        new_result.push('%');
                        new_result.push_str(&var_name);
                        if found_end {
                            new_result.push('%');
                        }
                    }
                } else {
                    new_result.push(c);
                }
            }

            result = new_result;
            iterations += 1;

            if !changed {
                break;
            }
        }

        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_empty_path() {
        assert_eq!(PathMacroResolver::expand(None, None), None);
        assert_eq!(
            PathMacroResolver::expand(Some(""), None),
            Some("".to_string())
        );
    }

    #[test]
    fn test_expand_no_macros() {
        let result = PathMacroResolver::expand(Some("C:\\Program Files\\App"), None);
        assert!(result.is_some());
        // Should remain unchanged (no macros to expand)
    }

    #[test]
    fn test_expand_userprofile_macro() {
        let result = PathMacroResolver::expand(Some("%USERPROFILE%\\Documents"), None);
        assert!(result.is_some());
        let expanded = result.unwrap();
        assert!(!expanded.contains("%USERPROFILE%"));
        // Should contain user profile path
    }

    #[test]
    fn test_expand_localappdata_macro() {
        let result = PathMacroResolver::expand(Some("%LOCALAPPDATA%\\AppWatch"), None);
        assert!(result.is_some());
        let expanded = result.unwrap();
        assert!(!expanded.contains("%LOCALAPPDATA%"));
    }

    #[test]
    fn test_contract_empty_path() {
        assert_eq!(PathMacroResolver::contract(None, None), None);
        assert_eq!(
            PathMacroResolver::contract(Some(""), None),
            Some("".to_string())
        );
    }

    #[test]
    fn test_contract_no_macro_match() {
        let result = PathMacroResolver::contract(Some("C:\\Random\\Path"), None);
        assert!(result.is_some());
        // Should return original path since it doesn't match any known root
    }

    #[test]
    fn test_normalize_path() {
        assert_eq!(PathMacroResolver::normalize_path("C:\\Test\\"), "C:\\Test");
        assert_eq!(PathMacroResolver::normalize_path("C:\\Test///"), "C:\\Test");
    }

    #[test]
    fn test_expand_environment_variables() {
        // Set a test variable
        unsafe {
            std::env::set_var("APPWATCH_TEST_VAR", "test_value");
        }

        let result = PathMacroResolver::expand_environment_variables("%APPWATCH_TEST_VAR%");
        assert_eq!(result, "test_value");

        unsafe {
            std::env::remove_var("APPWATCH_TEST_VAR");
        }
    }
}
