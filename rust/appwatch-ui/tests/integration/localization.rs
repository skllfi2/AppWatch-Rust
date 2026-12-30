//! Localization tests (Phase 5, NEW-GAP-US-5 — T069/T070).
//!
//! T069: every i18n key referenced by production code exists in BOTH
//!       dictionaries (en + ru), and the two dictionaries have full parity.
//! T070: hot language switch (en <-> ru) changes the text returned by
//!       `AppState::t()` for every view family, without a restart.

use appwatch_ui::{AppState, CommandResult, HostCommand, Language};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn load_dict(lang: &str) -> BTreeSet<String> {
    let path = manifest_dir()
        .join("assets")
        .join("i18n")
        .join(format!("{lang}.json"));
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", path.display()));
    map.keys().cloned().collect()
}

/// Collect all `.rs` files under `dir` recursively.
fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("failed to read dir {}: {e}", dir.display()));
    for entry in entries {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Extract every double-quoted string literal from a Rust source file.
fn string_literals(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let mut lit = String::new();
            let mut j = i + 1;
            let mut closed = false;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' if j + 1 < bytes.len() => {
                        lit.push(bytes[j + 1] as char);
                        j += 2;
                    }
                    b'"' => {
                        closed = true;
                        break;
                    }
                    b => {
                        lit.push(b as char);
                        j += 1;
                    }
                }
            }
            if closed {
                out.push(lit);
            }
            i = if closed { j + 1 } else { j };
        } else {
            i += 1;
        }
    }
    out
}

/// File extensions that disqualify a literal from being an i18n key
/// (e.g. "journal.json", "history.json" share a prefix with real key
/// families but are file names, not keys).
const FILE_EXTENSIONS: &[&str] = &[
    "json", "rs", "toml", "log", "txt", "exe", "dll", "md", "yaml", "yml", "lock", "png", "svg",
    "ico", "zip",
];

/// A string looks like an i18n key when it is `prefix.segment(.segment)*`
/// with lowercase-alphanumeric segments (e.g. `nav.apps`, `settings.tray.hide`).
fn is_key_like(s: &str) -> bool {
    let mut segments = s.split('.');
    let Some(first) = segments.next() else {
        return false;
    };
    if segments.next().is_none() {
        return false; // single segment — not a key
    }
    let last = s.rsplit('.').next().unwrap_or("");
    if FILE_EXTENSIONS.contains(&last) {
        return false; // file name, not a key
    }
    let valid_segment = |seg: &str| -> bool {
        !seg.is_empty()
            && seg
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let first_ok = !first.is_empty()
        && first.starts_with(|c: char| c.is_ascii_lowercase())
        && valid_segment(first);
    first_ok && s.split('.').skip(1).all(valid_segment)
}

// ── T069: all keys used in code exist in both dictionaries ──────────

#[test]
fn t069_all_keys_used_in_code_exist_in_both_dictionaries() {
    let en = load_dict("en");
    let ru = load_dict("ru");

    // Known dictionary prefixes (first segment of every en key). A string
    // literal is only checked when its first segment is one of these, which
    // filters out unrelated literals like "en.json" or "v1.2.3".
    let prefixes: BTreeSet<String> = en
        .iter()
        .filter_map(|k| k.split('.').next().map(str::to_string))
        .collect();

    let mut src_files = Vec::new();
    collect_rs_files(&manifest_dir().join("src"), &mut src_files);
    assert!(
        src_files.len() > 10,
        "expected a real source tree, found {} .rs files",
        src_files.len()
    );

    let mut missing_en: Vec<(String, String)> = Vec::new();
    let mut missing_ru: Vec<(String, String)> = Vec::new();
    let mut checked = 0usize;

    for file in &src_files {
        let source = std::fs::read_to_string(file).unwrap();
        for literal in string_literals(&source) {
            if !is_key_like(&literal) {
                continue;
            }
            let prefix = literal.split('.').next().unwrap_or("");
            if !prefixes.contains(prefix) {
                continue;
            }
            checked += 1;
            if !en.contains(&literal) {
                missing_en.push((
                    file.file_name().unwrap().to_string_lossy().into(),
                    literal.clone(),
                ));
            }
            if !ru.contains(&literal) {
                missing_ru.push((file.file_name().unwrap().to_string_lossy().into(), literal));
            }
        }
    }

    assert!(
        checked > 200,
        "expected to scan a meaningful number of i18n key literals, found {checked}"
    );
    assert!(
        missing_en.is_empty(),
        "keys used in code but missing from en.json: {missing_en:?}"
    );
    assert!(
        missing_ru.is_empty(),
        "keys used in code but missing from ru.json: {missing_ru:?}"
    );
}

#[test]
fn t069_en_ru_key_parity() {
    let en = load_dict("en");
    let ru = load_dict("ru");
    assert_eq!(
        en, ru,
        "en.json and ru.json must contain exactly the same key set"
    );
    // The dictionary was purged of 249 unused keys (P2 audit pass); 464 remain.
    assert!(
        en.len() >= 440,
        "expected 440+ keys per language, en has {}",
        en.len()
    );
}

// ── T070: hot language switch changes text in all views ─────────────

/// One representative key per view family (Apps/Updates/WinGet/History/
/// Settings/PackageTools/About/Catalog/Tracked/Onboarding/AppDetails + nav).
const VIEW_FAMILY_KEYS: &[(&str, &str)] = &[
    ("nav.apps", "Apps"),
    ("nav.updates", "Updates"),
    ("nav.settings", "Settings"),
    ("tracked.title", "Tracked Apps"),
    ("updates.title", "Updates"),
    ("winget.title", "WinGet Packages"),
    ("history.title", "History"),
    ("settings.language", "Language"),
    ("package_tools.title", "Package Tools"),
    ("about.title", "About"),
    ("catalog.title", "Catalog"),
    ("onboarding.title", "Welcome to AppWatch"),
    ("app_details.title", "App Details"),
];

#[test]
fn t070_hot_language_switch_changes_text_for_all_view_families() {
    let mut s = AppState::new();

    // Default config language is "ru".
    assert_eq!(s.language, Language::Russian);

    // Capture the Russian rendering of every view-family key.
    let mut ru_values: Vec<(&str, String)> = Vec::new();
    for (key, _) in VIEW_FAMILY_KEYS {
        ru_values.push((*key, s.t(key)));
    }

    // Switch to English (hot, no restart) — also persists to config.
    let result = s.dispatch(HostCommand::SetLanguage {
        lang: Language::English,
    });
    assert!(
        matches!(result, CommandResult::Updated),
        "SetLanguage failed: {result:?}"
    );
    assert_eq!(s.language, Language::English);
    assert_eq!(s.localization.language(), Language::English);

    // Every view family now renders its English value, and it differs from
    // the Russian one (proves the dictionary is actually consulted).
    for ((key, en_expected), (_, ru_value)) in VIEW_FAMILY_KEYS.iter().zip(ru_values.iter()) {
        assert_eq!(
            &s.t(key),
            en_expected,
            "key {key} did not switch to English after SetLanguage"
        );
        assert_ne!(
            &s.t(key),
            ru_value,
            "key {key} renders identically in en and ru — translation missing?"
        );
    }

    // The language choice was persisted to the (isolated) config file.
    let persisted: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&s.paths.config_file).unwrap()).unwrap();
    assert_eq!(persisted["language"], serde_json::json!("en"));

    // Switch back to Russian — text reverts without a restart.
    let result = s.dispatch(HostCommand::SetLanguage {
        lang: Language::Russian,
    });
    assert!(matches!(result, CommandResult::Updated));
    for ((key, _), (_, ru_value)) in VIEW_FAMILY_KEYS.iter().zip(ru_values.iter()) {
        assert_eq!(&s.t(key), ru_value, "key {key} did not revert to Russian");
    }
    let persisted: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&s.paths.config_file).unwrap()).unwrap();
    assert_eq!(persisted["language"], serde_json::json!("ru"));
}

#[test]
fn t070_state_starts_in_configured_language() {
    // Regression: AppState must sync the localization service with the
    // persisted config language at construction (previously the service was
    // hard-coded to Russian, so an "en" config never took effect).
    let s = AppState::new();
    assert_eq!(s.language, Language::Russian);
    assert_eq!(s.t("nav.apps"), s.localization.t("nav.apps"));

    // The embedded dictionaries differ for this key, so the assertion above
    // is only meaningful if the service actually resolved a real value.
    assert_ne!(
        s.t("nav.apps"),
        "nav.apps",
        "key must resolve, not fall back"
    );
}

// ── T071: plural selection in ts() substitution ─────────────────────

#[test]
fn t071_ts_plural_forms_render_per_language() {
    let mut s = AppState::new();

    // Default config language is "ru": Slavic 1 / 2-4 / 5+ rules.
    // Regression: the sidebar footer used to render "1 ошибок" — a fixed
    // plural regardless of the count.
    assert_eq!(
        s.ts(
            "status.check_complete",
            &[("updates", "1"), ("errors", "1")]
        ),
        "Проверено: 1 обновление, 1 ошибка"
    );
    assert_eq!(
        s.ts(
            "status.check_complete",
            &[("updates", "2"), ("errors", "3")]
        ),
        "Проверено: 2 обновления, 3 ошибки"
    );
    assert_eq!(
        s.ts(
            "status.check_complete",
            &[("updates", "5"), ("errors", "11")]
        ),
        "Проверено: 5 обновлений, 11 ошибок"
    );
    assert_eq!(
        s.ts(
            "status.check_complete",
            &[("updates", "21"), ("errors", "0")]
        ),
        "Проверено: 21 обновление, 0 ошибок"
    );
    assert_eq!(
        s.ts(
            "status.check_complete",
            &[("updates", "0"), ("errors", "0")]
        ),
        "Проверено: 0 обновлений, 0 ошибок"
    );

    // English: two forms (one/many).
    s.dispatch(HostCommand::SetLanguage {
        lang: Language::English,
    });
    assert_eq!(
        s.ts(
            "status.check_complete",
            &[("updates", "1"), ("errors", "1")]
        ),
        "Checked: 1 update, 1 error"
    );
    assert_eq!(
        s.ts(
            "status.check_complete",
            &[("updates", "5"), ("errors", "5")]
        ),
        "Checked: 5 updates, 5 errors"
    );

    // Plain (non-plural) substitution still works alongside plural tokens.
    assert_eq!(
        s.ts("status.winget_upgrading", &[("n", "3")]),
        "Upgrading 3 package(s)..."
    );
    // Unknown placeholders are left verbatim (old String::replace behaviour).
    assert_eq!(
        s.ts("status.checking", &[("other", "x")]),
        "Checking {app}..."
    );

    // Back to the default language.
    s.dispatch(HostCommand::SetLanguage {
        lang: Language::Russian,
    });
}
