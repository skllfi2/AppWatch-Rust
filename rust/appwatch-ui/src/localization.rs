//! Localization — language switching without restart.
//! Ported from C# AppWatch.App.Localization.en.json, ru.json.
//! Wave 5: US5 — full dictionaries (516+ keys per language) loaded from
//! assets/i18n/{en,ru}.json at startup.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::RwLock;

/// Supported languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    English,
    Russian,
}

impl Language {
    pub fn code(&self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Russian => "ru",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Russian => "Русский",
        }
    }
}

/// Localization service — string lookup with hot language switching.
///
/// Strings are stored as `HashMap<language_code, HashMap<key, value>>`.
/// Loaded from `assets/i18n/{en,ru}.json` at startup (see `main.rs`).
#[derive(Debug, Clone)]
pub struct Localization {
    current: Arc<RwLock<Language>>,
    /// lang → (key → value)
    strings: Arc<RwLock<HashMap<String, HashMap<String, String>>>>,
}

impl Localization {
    /// Create an empty localization service.
    /// Use [`Localization::load`] to populate from JSON assets.
    pub fn new() -> Self {
        Self {
            current: Arc::new(RwLock::new(Language::Russian)),
            strings: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Load string dictionaries for `en` and `ru` from pre-serialized
    /// `HashMap<String, String>` maps.
    pub fn load(&self, en: HashMap<String, String>, ru: HashMap<String, String>) {
        let mut strings = self.strings.write().unwrap();
        strings.insert("en".to_string(), en);
        strings.insert("ru".to_string(), ru);
    }

    /// Return the current language.
    pub fn language(&self) -> Language {
        *self.current.read().unwrap()
    }

    /// Set the language (hot switch — no restart required).
    pub fn set_language(&self, lang: Language) {
        *self.current.write().unwrap() = lang;
    }

    /// Look up a translated string by key.
    ///
    /// Falls back to the key itself if no translation is found, and to
    /// English if the active language lacks the key.
    pub fn t(&self, key: &str) -> String {
        let lang = self.current.read().unwrap();
        let strings = self.strings.read().unwrap();

        let value = strings.get(lang.code()).and_then(|m| m.get(key)).cloned();

        match value {
            Some(v) => v,
            None => {
                // Fallback to English.
                strings
                    .get("en")
                    .and_then(|m| m.get(key))
                    .cloned()
                    .unwrap_or_else(|| key.to_string())
            }
        }
    }
}

impl Default for Localization {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localization_load_and_translate() {
        let loc = Localization::new();
        let mut en = HashMap::new();
        en.insert("app.title".to_string(), "AppWatch".to_string());
        en.insert("nav.apps".to_string(), "Apps".to_string());
        let mut ru = HashMap::new();
        ru.insert("app.title".to_string(), "AppWatch".to_string());
        ru.insert("nav.apps".to_string(), "Приложения".to_string());
        loc.load(en, ru);

        assert_eq!(loc.language(), Language::Russian);
        assert_eq!(loc.t("app.title"), "AppWatch");
        assert_eq!(loc.t("nav.apps"), "Приложения");

        // Fallback to key when missing.
        assert_eq!(loc.t("missing.key"), "missing.key");

        // Switch language hot.
        loc.set_language(Language::English);
        assert_eq!(loc.language(), Language::English);
        assert_eq!(loc.t("nav.apps"), "Apps");
    }

    #[test]
    fn language_code_and_name() {
        assert_eq!(Language::English.code(), "en");
        assert_eq!(Language::English.name(), "English");
        assert_eq!(Language::Russian.code(), "ru");
        assert_eq!(Language::Russian.name(), "Русский");
    }
}
