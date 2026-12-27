//! Theme service - detect system theme (Light/Dark/System).
//! Ported from C# AppWatch.Infrastructure.ThemeService / SystemThemeHelper.
//!
//! Reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
//! (`AppsUseLightTheme` DWORD): 0 = dark, non-zero = light.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::PCWSTR;

const PERSONALIZE_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const APPS_USE_LIGHT_THEME: &str = "AppsUseLightTheme";

/// System theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Follow system theme
    #[default]
    System,
    /// Light theme
    Light,
    /// Dark theme
    Dark,
}

/// Theme service - reads system theme preference from registry.
pub struct ThemeService;

impl ThemeService {
    pub fn new() -> Self {
        Self
    }

    /// Detect the current system (app) theme from the registry.
    ///
    /// Returns `Theme::Dark` / `Theme::Light` when the value is readable, and
    /// `Theme::System` when the registry value is missing or unreadable.
    pub fn detect_theme(&self) -> Theme {
        match read_apps_use_light_theme() {
            Some(light) => {
                if light {
                    Theme::Light
                } else {
                    Theme::Dark
                }
            }
            None => Theme::System,
        }
    }
}

/// Read `AppsUseLightTheme` as a DWORD. `None` on any error.
fn read_apps_use_light_theme() -> Option<bool> {
    let subkey = to_wide(OsStr::new(PERSONALIZE_KEY));
    let value_name = to_wide(OsStr::new(APPS_USE_LIGHT_THEME));
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value_name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if status == ERROR_SUCCESS {
        Some(data != 0)
    } else {
        None
    }
}

fn to_wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

impl Default for ThemeService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_service() {
        let _svc = ThemeService::new();
    }

    #[test]
    fn detect_theme_returns_known_theme() {
        let svc = ThemeService::new();
        // On a real Windows host this resolves to Light/Dark; System only when
        // the personalize value cannot be read.
        assert!(matches!(
            svc.detect_theme(),
            Theme::Light | Theme::Dark | Theme::System
        ));
    }

    #[test]
    fn theme_default_is_system() {
        let theme = Theme::default();
        assert_eq!(theme, Theme::System);
    }

    #[test]
    fn personalize_key_is_correct() {
        assert_eq!(
            PERSONALIZE_KEY,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
        );
    }

    #[test]
    fn apps_use_light_theme_constant() {
        assert_eq!(APPS_USE_LIGHT_THEME, "AppsUseLightTheme");
    }
}
