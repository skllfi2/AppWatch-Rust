//! Theme system — dark/light/system theme switching.
//! Ported from C# AppWatch.App.Styles.DesignSystem, Dark.xaml, Light.xaml.
//! Wave 4: T-027.

use appwatch_core::models::AppTheme;

/// Theme service — manages dark/light/system preference.
#[derive(Debug, Clone, Default)]
pub struct Theme {
    pub current: AppTheme,
}

impl Theme {
    pub fn new() -> Self {
        Self {
            current: AppTheme::System,
        }
    }

    /// Return the current resolved theme (System resolved to dark/light).
    pub fn current_theme(&self) -> AppTheme {
        self.current
    }

    /// Set theme.
    pub fn set_theme(&mut self, theme: AppTheme) {
        self.current = theme;
    }

    /// Resolve whether dark mode should be used, given the system dark state.
    pub fn is_dark(&self, system_dark: bool) -> bool {
        match self.current {
            AppTheme::System => system_dark,
            AppTheme::Dark => true,
            AppTheme::Light => false,
        }
    }
}
