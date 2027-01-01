//! Data models ported from C# AppWatch.Core.Domain.Models.

use serde::{Deserialize, Serialize};

/// Kind of update source for a tracked application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UpdateKind {
    #[default]
    PortableZip,
    /// Single self-contained .exe release.
    PortableExe,
    Installer,
    WingetPackage,
    /// App managed by its own updater (Battle.net, Steam, Epic).
    External,
    /// App versions parsed from RSS/Atom feeds or website release HTML.
    FeedOrWeb,
}

/// Strategy for applying an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UpdateStrategy {
    #[default]
    Auto,
    BuiltInUpdater,
    SilentInstaller,
    PortableReplace,
    Winget,
    ExternalLauncher,
    Manual,
}

/// Status of an update check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateStatus {
    UpToDate,
    UpdateAvailable,
    Pinned,
    NoMatchingAsset,
    Disabled,
    Error,
}

/// Source origin of the tracked app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppSourceOrigin {
    #[default]
    GitHubRelease,
    GitVerse,
    GitLab,
    LocalInPlace,
}

/// Application category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppCategory {
    #[default]
    Uncategorized,
    DevToolsAndCli,
    AiAndLlm,
    SystemUtilities,
    Media,
    Network,
    Productivity,
}

/// System architecture detected on the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SystemArchitecture {
    Unknown,
    X86,
    X86_64,
    Aarch64,
    Arm,
}

/// A single release asset from GitHub.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
    pub digest_sha256: Option<String>,
}

/// Information about a GitHub release.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub is_prerelease: bool,
    pub published_at: chrono::DateTime<chrono::Utc>,
    pub assets: Vec<ReleaseAsset>,
    pub body: Option<String>,
}

/// Result of an update check.
#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub app: TrackedApp,
    pub status: UpdateStatus,
    pub new_release: Option<ReleaseInfo>,
    pub chosen_asset: Option<ReleaseAsset>,
    pub detail: Option<String>,
    pub strategy: UpdateStrategy,
}

/// A tracked application — user configures which apps to watch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackedApp {
    pub name: String,
    pub repo_owner: String,
    pub repo_name: String,
    pub description: Option<String>,
    pub install_directory: Option<String>,
    pub executable_name: Option<String>,
    #[serde(default)]
    pub update_kind: UpdateKind,
    pub winget_package_id: Option<String>,
    pub process_name: Option<String>,
    #[serde(default)]
    pub launch_after_update: bool,
    /// Explicit per-app consent for UNATTENDED updates.
    #[serde(default)]
    pub auto_apply_consent: bool,
    /// Explicit per-app consent to run unsigned installers.
    #[serde(default)]
    pub allow_unsigned_installer: bool,
    pub last_check_status: Option<UpdateStatus>,
    pub last_check_utc: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub consecutive_error_count: i32,
    pub asset_extension_priority: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub ignore_prereleases: bool,
    pub pinned_version: Option<String>,
    /// User explicitly skipped this version.
    pub skipped_version: Option<String>,
    pub current_version: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub auto_detect_version: bool,
    pub registry_key_name: Option<String>,
    pub version_exe_name: Option<String>,
    pub version_file_path: Option<String>,
    pub version_file_regex: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub strategy: UpdateStrategy,
    #[serde(default)]
    pub category: AppCategory,
    #[serde(default)]
    pub source_origin: AppSourceOrigin,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Indicates whether this app was adopted in-place.
    #[serde(default)]
    pub is_in_place_install: bool,
    pub package_tool_manager: Option<String>,
    pub feed_or_web_url: Option<String>,
    pub web_version_regex: Option<String>,
    pub download_url_template: Option<String>,
    pub pinned_certificate_thumbprint: Option<String>,
    pub pinned_certificate_subject: Option<String>,
}

impl TrackedApp {
    pub fn new(name: String, repo_owner: String, repo_name: String) -> Self {
        Self {
            name,
            repo_owner,
            repo_name,
            description: None,
            install_directory: None,
            executable_name: None,
            update_kind: UpdateKind::PortableZip,
            winget_package_id: None,
            process_name: None,
            launch_after_update: false,
            auto_apply_consent: false,
            allow_unsigned_installer: false,
            last_check_status: None,
            last_check_utc: None,
            consecutive_error_count: 0,
            asset_extension_priority: None,
            ignore_prereleases: true,
            pinned_version: None,
            skipped_version: None,
            current_version: None,
            enabled: true,
            auto_detect_version: true,
            registry_key_name: None,
            version_exe_name: None,
            version_file_path: None,
            version_file_regex: None,
            avatar_url: None,
            strategy: UpdateStrategy::Auto,
            category: AppCategory::Uncategorized,
            source_origin: AppSourceOrigin::GitHubRelease,
            tags: Vec::new(),
            is_in_place_install: false,
            package_tool_manager: None,
            feed_or_web_url: None,
            web_version_regex: None,
            download_url_template: None,
            pinned_certificate_thumbprint: None,
            pinned_certificate_subject: None,
        }
    }
}

/// A remote catalog source persisted in the configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogSourceConfig {
    pub name: String,
    pub url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

/// A catalog entry representing an application available for installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub name: String,
    pub repo_owner: String,
    pub repo_name: String,
    pub description: Option<String>,
    pub category: Option<String>,
    pub source: String,
    pub update_kind: UpdateKind,
    pub strategy: UpdateStrategy,
    pub winget_package_id: Option<String>,
    pub executable_name: Option<String>,
}

/// Application configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: i32,
    pub github_token: Option<String>,
    #[serde(default = "default_ru")]
    pub language: String,
    pub theme: AppTheme,
    #[serde(default = "default_true")]
    pub auto_check_enabled: bool,
    #[serde(default)]
    pub auto_apply_updates: bool,
    #[serde(default = "default_6")]
    pub check_interval_hours: i32,
    #[serde(default)]
    pub health_check_seconds: i32,
    #[serde(default)]
    pub default_update_strategy: UpdateStrategy,
    pub install_root: Option<String>,
    #[serde(default)]
    pub tracked_apps: Vec<TrackedApp>,
    pub background_check_next_run_utc: Option<chrono::DateTime<chrono::Utc>>,
    pub catalog_check_next_run_utc: Option<chrono::DateTime<chrono::Utc>>,
    pub last_check_utc: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default = "default_download_mirrors")]
    pub download_mirrors: Vec<String>,
    #[serde(default = "default_3")]
    pub version_cache_count: i32,
    #[serde(default = "default_true")]
    pub show_onboarding: bool,
    #[serde(default = "default_true")]
    pub toast_notifications_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_refresh_icons: bool,
    #[serde(default = "default_true")]
    pub sound_effects_enabled: bool,
    #[serde(default = "default_2")]
    pub release_quarantine_hours: i32,
    /// Launch AppWatch when the current user signs in (HKCU\Run).
    #[serde(default)]
    pub autostart_enabled: bool,
    /// Install a staged self-update when the app quits (install-on-quit).
    #[serde(default = "default_true")]
    pub self_update_install_on_quit: bool,
    /// User-added remote catalog sources.
    #[serde(default)]
    pub catalog_sources: Vec<CatalogSourceConfig>,
    /// Reject downloads whose integrity cannot be verified (no API digest
    /// and no companion `.sha256` asset). Hardening switch: with it on, an
    /// unverifiable release fails the update instead of being applied.
    #[serde(default)]
    pub strict_verification: bool,
    /// VirusTotal API key (optional). Used only when `vt_check_enabled`.
    #[serde(default)]
    pub vt_api_key: String,
    /// Look up downloaded release payloads on VirusTotal by hash (never
    /// uploads the file) before applying; blocks on a multi-engine malicious
    /// consensus.
    #[serde(default)]
    pub vt_check_enabled: bool,
    /// Windows 11 style (Fluent / Mica): the translucent «layer on Mica»
    /// appearance with the system window backdrop. `#[serde(default)]` keeps
    /// config files written before the field existed loading as `false` (the
    /// standard opaque theme). Windows-only in effect — the backdrop never
    /// activates below Windows 11 22H2 — and the UI keeps the standard theme
    /// on its own when the OS refuses the material.
    #[serde(default)]
    pub win11_style: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: 2,
            github_token: None,
            language: "ru".to_string(),
            theme: AppTheme::System,
            auto_check_enabled: true,
            auto_apply_updates: false,
            check_interval_hours: 6,
            health_check_seconds: 6,
            default_update_strategy: UpdateStrategy::Auto,
            install_root: None,
            tracked_apps: Vec::new(),
            background_check_next_run_utc: None,
            catalog_check_next_run_utc: None,
            last_check_utc: None,
            download_mirrors: vec![
                "https://ghfast.top/".to_string(),
                "https://ghproxy.net/".to_string(),
            ],
            version_cache_count: 3,
            show_onboarding: true,
            toast_notifications_enabled: true,
            auto_refresh_icons: true,
            sound_effects_enabled: true,
            release_quarantine_hours: 2,
            autostart_enabled: false,
            self_update_install_on_quit: true,
            catalog_sources: Vec::new(),
            strict_verification: false,
            vt_api_key: String::new(),
            vt_check_enabled: false,
            // The standard opaque theme; «Windows 11 Style» is opt-in.
            win11_style: false,
        }
    }
}

impl AppConfig {
    /// Encrypt a GitHub PAT using Windows DPAPI (Data Protection API).
    /// The encrypted string is bound to the current user and machine.
    ///
    /// Returns `Ok(base64_encoded_ciphertext)` on success, or `Err` if encryption fails
    /// (e.g., on non-Windows platforms).
    pub fn encrypt_github_token(plaintext: &str) -> Result<String, Box<dyn std::error::Error>> {
        #[cfg(windows)]
        {
            use base64::Engine as _;
            use windows::Win32::Foundation::{HLOCAL, LocalFree};
            use windows::Win32::Security::Cryptography::{
                CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
            };

            // DPAPI operates on raw bytes; store the token as UTF-8 so that
            // decrypt_github_token can round-trip it losslessly.
            let plaintext_bytes = plaintext.as_bytes();

            let plaintext_blob = CRYPT_INTEGER_BLOB {
                cbData: plaintext_bytes.len() as u32,
                pbData: plaintext_bytes.as_ptr() as *mut u8,
            };

            let mut ciphertext_blob = CRYPT_INTEGER_BLOB {
                cbData: 0,
                pbData: std::ptr::null_mut(),
            };

            let result = unsafe {
                CryptProtectData(
                    &plaintext_blob,
                    None,
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut ciphertext_blob,
                )
            };

            if result.is_err() {
                return Err("DPAPI encrypt failed".into());
            }

            let ciphertext_bytes = unsafe {
                std::slice::from_raw_parts(ciphertext_blob.pbData, ciphertext_blob.cbData as usize)
            };
            let encoded = base64::engine::general_purpose::STANDARD.encode(ciphertext_bytes);

            // CryptProtectData allocates the output blob with LocalAlloc;
            // free it here to avoid leaking on every encryption.
            unsafe {
                LocalFree(Some(HLOCAL(ciphertext_blob.pbData as *mut _)));
            }

            Ok(encoded)
        }

        #[cfg(not(windows))]
        {
            let _ = plaintext;
            Err("DPAPI is Windows-only".into())
        }
    }

    /// Decrypt a GitHub PAT that was previously encrypted with `encrypt_github_token`.
    ///
    /// Returns `Ok(plaintext)` on success, or `Err` if decryption fails
    /// (e.g., wrong machine/user, corrupted token).
    pub fn decrypt_github_token(ciphertext: &str) -> Result<String, Box<dyn std::error::Error>> {
        #[cfg(windows)]
        {
            use base64::Engine as _;
            use windows::Win32::Foundation::{HLOCAL, LocalFree};
            use windows::Win32::Security::Cryptography::{
                CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
            };

            let ciphertext_bytes = base64::engine::general_purpose::STANDARD
                .decode(ciphertext)
                .map_err(|e| format!("Base64 decode failed: {e}"))?;

            let ciphertext_blob = CRYPT_INTEGER_BLOB {
                cbData: ciphertext_bytes.len() as u32,
                pbData: ciphertext_bytes.as_ptr() as *mut u8,
            };

            let mut plaintext_blob = CRYPT_INTEGER_BLOB {
                cbData: 0,
                pbData: std::ptr::null_mut(),
            };

            let result = unsafe {
                CryptUnprotectData(
                    &ciphertext_blob,
                    None,
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut plaintext_blob,
                )
            };

            if result.is_err() {
                return Err("DPAPI decrypt failed".into());
            }

            let plaintext_bytes = unsafe {
                std::slice::from_raw_parts(plaintext_blob.pbData, plaintext_blob.cbData as usize)
            };
            // Strict UTF-8: encrypt_github_token stores raw UTF-8 bytes, so a
            // successful decrypt must always be valid UTF-8. Lossy conversion
            // would silently corrupt a token instead of surfacing the error.
            let plaintext = String::from_utf8(plaintext_bytes.to_vec())
                .map_err(|e| format!("DPAPI plaintext is not valid UTF-8: {e}"))?;

            // CryptUnprotectData allocates the output blob with LocalAlloc;
            // free it here to avoid leaking on every decryption.
            unsafe {
                LocalFree(Some(HLOCAL(plaintext_blob.pbData as *mut _)));
            }

            Ok(plaintext)
        }

        #[cfg(not(windows))]
        {
            let _ = ciphertext;
            Err("DPAPI is Windows-only".into())
        }
    }

    /// The usable GitHub token for a stored value.
    ///
    /// DPAPI ciphertext is decrypted; a legacy plaintext PAT (stored before
    /// the DPAPI migration, or copied from an older config) is passed
    /// through unchanged — `decrypt_github_token` failing on a non-DPAPI
    /// blob is the discriminator. `None` when absent or empty.
    pub fn effective_github_token(stored: Option<&str>) -> Option<String> {
        let stored = stored?.trim();
        if stored.is_empty() {
            return None;
        }
        match Self::decrypt_github_token(stored) {
            Ok(plain) if !plain.is_empty() => Some(plain),
            _ => Some(stored.to_string()),
        }
    }

    /// The usable VirusTotal API key for a stored value (S7).
    ///
    /// Same DPAPI treatment as the GitHub PAT: the stored value is DPAPI
    /// ciphertext (written by `save_config`); a legacy plaintext key (stored
    /// before the encryption migration, or hand-edited) is passed through
    /// unchanged — a decrypt failure on a non-DPAPI blob is the discriminator.
    /// The DPAPI wrappers are content-agnostic (they encrypt/decrypt any
    /// string), so the PAT's `encrypt_github_token`/`decrypt_github_token` are
    /// reused here. `""` when absent or empty.
    pub fn effective_vt_api_key(stored: &str) -> String {
        let stored = stored.trim();
        if stored.is_empty() {
            return String::new();
        }
        match Self::decrypt_github_token(stored) {
            Ok(plain) if !plain.is_empty() => plain,
            _ => stored.to_string(),
        }
    }
}

/// Application theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppTheme {
    #[default]
    System,
    Dark,
    Light,
}

/// Result of applying an update.
#[derive(Debug, Clone)]
pub struct UpdateHistoryEntry {
    pub app_name: String,
    pub from_version: String,
    pub to_version: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub success: bool,
    pub detail: Option<String>,
    pub release_notes: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_ru() -> String {
    "ru".to_string()
}

fn default_6() -> i32 {
    6
}

fn default_3() -> i32 {
    3
}

fn default_2() -> i32 {
    2
}

fn default_schema_version() -> i32 {
    2
}

/// Return the current UTC time.
pub fn now_utc() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

fn default_download_mirrors() -> Vec<String> {
    vec![
        "https://ghfast.top/".to_string(),
        "https://ghproxy.net/".to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracked_app_defaults_are_safe() {
        let app = TrackedApp::new("Test".to_string(), "owner".to_string(), "repo".to_string());
        assert!(!app.auto_apply_consent);
        assert!(!app.allow_unsigned_installer);
        assert!(app.enabled);
        assert!(app.ignore_prereleases);
    }

    #[test]
    fn app_config_defaults_are_safe() {
        let config = AppConfig::default();
        assert!(!config.auto_apply_updates);
        assert_eq!(config.schema_version, 2);
        assert_eq!(config.release_quarantine_hours, 2);
        // The standard opaque theme; «Windows 11 Style» is opt-in.
        assert!(!config.win11_style);
    }

    /// A config file written before `win11_style` existed must load as the
    /// standard opaque theme — the field defaults to `false` instead of
    /// failing to parse (migration path for existing installs).
    #[test]
    fn win11_style_defaults_for_old_files() {
        let legacy = r#"{
  "schema_version": 2,
  "github_token": null,
  "language": "ru",
  "theme": "System",
  "auto_check_enabled": true,
  "auto_apply_updates": false,
  "check_interval_hours": 6,
  "install_root": null,
  "tracked_apps": [],
  "download_mirrors": [],
  "version_cache_count": 3,
  "show_onboarding": true,
  "toast_notifications_enabled": true,
  "auto_refresh_icons": true,
  "sound_effects_enabled": true,
  "release_quarantine_hours": 2,
  "autostart_enabled": false,
  "self_update_install_on_quit": true,
  "catalog_sources": [],
  "strict_verification": false,
  "vt_api_key": "",
  "vt_check_enabled": false
}"#;
        let config: AppConfig = serde_json::from_str(legacy).unwrap();
        assert!(!config.win11_style);
        // And the default construct carries it too.
        assert!(!AppConfig::default().win11_style);
    }

    /// Roundtrip: the flag survives serialization both ways.
    #[test]
    fn win11_style_roundtrips() {
        let config = AppConfig {
            win11_style: true,
            ..AppConfig::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("\"win11_style\":true"));
        let loaded: AppConfig = serde_json::from_str(&json).unwrap();
        assert!(loaded.win11_style);
    }

    #[test]
    fn tracked_app_new_sets_fields() {
        let app = TrackedApp::new("Test".to_string(), "owner".to_string(), "repo".to_string());
        assert_eq!(app.name, "Test");
        assert_eq!(app.repo_owner, "owner");
        assert_eq!(app.repo_name, "repo");
        assert!(app.enabled);
        assert!(app.auto_detect_version);
        assert_eq!(app.update_kind, UpdateKind::PortableZip);
        assert_eq!(app.strategy, UpdateStrategy::Auto);
    }

    #[test]
    fn update_kind_default_is_portable_zip() {
        let kind = UpdateKind::default();
        assert_eq!(kind, UpdateKind::PortableZip);
    }

    #[test]
    fn update_strategy_default_is_auto() {
        let strategy = UpdateStrategy::default();
        assert_eq!(strategy, UpdateStrategy::Auto);
    }

    #[test]
    fn app_source_origin_default_is_github() {
        let origin = AppSourceOrigin::default();
        assert_eq!(origin, AppSourceOrigin::GitHubRelease);
    }

    #[test]
    fn app_category_default_is_uncategorized() {
        let category = AppCategory::default();
        assert_eq!(category, AppCategory::Uncategorized);
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_token_roundtrip_ascii() {
        let token = "ghp_1234567890abcdefABCDEF";
        let encrypted = AppConfig::encrypt_github_token(token).expect("encrypt");
        assert_ne!(encrypted, token);
        let decrypted = AppConfig::decrypt_github_token(&encrypted).expect("decrypt");
        assert_eq!(decrypted, token);
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_token_roundtrip_unicode() {
        // GitHub PATs are ASCII, but the round-trip must be lossless for any
        // UTF-8 input (previously UTF-16-in / UTF-8-out corrupted this).
        let token = "токен_секрет_🔒";
        let encrypted = AppConfig::encrypt_github_token(token).expect("encrypt");
        let decrypted = AppConfig::decrypt_github_token(&encrypted).expect("decrypt");
        assert_eq!(decrypted, token);
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_decrypt_garbage_fails() {
        let result = AppConfig::decrypt_github_token("not-valid-base64!!!");
        assert!(result.is_err());
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_encrypt_produces_distinct_ciphertexts() {
        let a = AppConfig::encrypt_github_token("same-token").expect("encrypt a");
        let b = AppConfig::encrypt_github_token("same-token").expect("encrypt b");
        // DPAPI adds randomness (entropy/salt), so ciphertexts differ.
        assert_ne!(a, b);
        assert_eq!(
            AppConfig::decrypt_github_token(&a).expect("decrypt a"),
            AppConfig::decrypt_github_token(&b).expect("decrypt b")
        );
    }

    // ── S7: effective_vt_api_key ──────────────────────────────────────

    #[test]
    fn effective_vt_api_key_empty_values() {
        assert_eq!(AppConfig::effective_vt_api_key(""), "");
        assert_eq!(AppConfig::effective_vt_api_key("   "), "");
    }

    /// A legacy plaintext VT key must pass through unchanged. A real VT key is
    /// 64 hex chars — valid base64 — so this also proves the DPAPI blob
    /// validation (not base64) is the decrypt discriminator.
    #[cfg(windows)]
    #[test]
    fn effective_vt_api_key_passes_through_plaintext() {
        let plaintext = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
        assert_eq!(plaintext.len(), 64);
        // Sanity: a plaintext hex key is NOT decryptable as DPAPI ciphertext.
        assert!(AppConfig::decrypt_github_token(plaintext).is_err());
        assert_eq!(AppConfig::effective_vt_api_key(plaintext), plaintext);
    }

    /// An encrypted key round-trips back to the original plaintext.
    #[cfg(windows)]
    #[test]
    fn effective_vt_api_key_roundtrips_ciphertext() {
        let key = "vt-secret-key-0123456789";
        let ciphertext = AppConfig::encrypt_github_token(key).expect("encrypt");
        assert_eq!(AppConfig::effective_vt_api_key(&ciphertext), key);
    }
}
