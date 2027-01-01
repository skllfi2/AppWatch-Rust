//! Install-path safety — validation for user-configured install directories.
//!
//! The update engine removes and rewrites install directories (portable
//! replace, rollback, uninstall). A misconfigured or malicious
//! `install_directory` pointing at a system root would turn an update into
//! a destructive operation, so every candidate is validated before the
//! engine touches it.

use std::path::{Component, Path, PathBuf};

/// Why a candidate install directory was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathSafetyError {
    /// Not an absolute path.
    NotAbsolute,
    /// A drive root (`C:\`) — never a valid install target.
    DriveRoot,
    /// Equal to or inside the Windows system directory.
    SystemDirectory,
    /// A protected program root itself (Program Files, Program Files (x86),
    /// ProgramData, the Users root, a user-profile root). Subdirectories of
    /// those are legitimate install targets.
    ProtectedRoot,
    /// Coincides with, lies inside, or is an ancestor of an AppWatch-
    /// protected path (data root, config directory).
    AppWatchData,
}

impl std::fmt::Display for PathSafetyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAbsolute => write!(f, "install path must be absolute"),
            Self::DriveRoot => write!(f, "install path cannot be a drive root"),
            Self::SystemDirectory => {
                write!(f, "install path cannot be inside the Windows directory")
            }
            Self::ProtectedRoot => {
                write!(f, "install path cannot be a protected system root itself")
            }
            Self::AppWatchData => {
                write!(f, "install path would overlap AppWatch's own data")
            }
        }
    }
}

impl std::error::Error for PathSafetyError {}

/// Normalized comparison key: resolved path, trimmed trailing separators,
/// lowercased on Windows (case-insensitive filesystem), verbatim elsewhere.
fn norm(p: &Path) -> String {
    let s = normalize_for_check(p)
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_string();
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// Resolve a path for comparison against the protected roots.
///
/// The string checks alone are NOT enough: `C:\Temp\..\..\Windows` does not
/// start with `C:\Windows` as a string, yet the OS resolves it to exactly
/// that — an uninstall/replace against it would delete the Windows directory.
/// Three layers, in order of strength:
/// 1. the path exists → `canonicalize` (resolves `..`, `.`, symlinks and
///    junctions to the real on-disk location);
/// 2. it does not exist yet (a fresh install target) → resolve `.`/`..`
///    components lexically;
/// 3. the lexically resolved path still does not exist → canonicalize its
///    deepest EXISTING ancestor and re-append the remaining components, so a
///    symlinked/junction parent cannot smuggle the target somewhere else
///    (`C:\Tools\link\newapp` with `link -> C:\Windows` resolves to
///    `C:\Windows\newapp` and is caught).
fn normalize_for_check(p: &Path) -> PathBuf {
    if let Ok(c) = p.canonicalize() {
        return c;
    }
    let lexed = lexical_normalize(p);
    // Walk up to the deepest existing ancestor, canonicalize it, re-append.
    let mut ancestor = lexed.clone();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    while !ancestor.as_os_str().is_empty() && !ancestor.exists() {
        let Some(parent) = ancestor.parent() else {
            break;
        };
        if let Some(name) = ancestor.file_name() {
            rest.push(name.to_os_string());
        }
        ancestor = parent.to_path_buf();
    }
    if let Ok(canon) = ancestor.canonicalize() {
        let mut out = canon;
        for name in rest.iter().rev() {
            out.push(name);
        }
        return out;
    }
    lexed
}

/// Lexically resolve `.` and `..` components without touching the filesystem.
/// `..` pops the last normal component and never ascends past a root or drive
/// prefix (`C:\..\Tools` stays `C:\Tools`).
fn lexical_normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                let can_pop = matches!(out.components().next_back(), Some(Component::Normal(_)));
                if can_pop {
                    out.pop();
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// True when `child` equals `parent` or lies strictly under it (string-wise,
/// separator-aware, on normalized keys).
fn under(child: &str, parent: &str) -> bool {
    if parent.is_empty() {
        return false;
    }
    child == parent
        || (child.starts_with(parent) && child.as_bytes().get(parent.len()) == Some(&b'\\'))
}

/// Whether a tracked-app name is safe to use inside a filesystem path.
/// Names reach `apps_root.join(name)` and the version-store layout, so a name
/// with separators, `..`, a drive prefix or control characters is rejected at
/// the intake points (add/edit/import/restore) — the consumption side stays
/// gated by [`validate_install_dir`] regardless.
pub fn is_safe_app_name(name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    if name.chars().any(|c| c.is_control()) {
        return false;
    }
    // A single path component: no separators, no drive prefix, no root.
    let path = Path::new(name);
    matches!(
        path.components().collect::<Vec<_>>().as_slice(),
        [Component::Normal(_)]
    )
}

/// Validate a user-configured install directory.
///
/// Hard rules (case-insensitive on Windows):
/// - must be absolute;
/// - never a drive root (also after `..` resolution: `C:\..` is `C:\`);
/// - never equal to or inside the Windows directory;
/// - never equal to a protected root itself: Program Files,
///   Program Files (x86), ProgramData, the Users root, the current user's
///   profile root (all from the environment when present) — subdirectories
///   of those are allowed;
/// - never equal to, inside, or an ancestor of any path in `protected`
///   (callers pass AppWatch's data root and config directory).
///
/// Every comparison runs on RESOLVED paths (see [`normalize_for_check`]):
/// `..` components, symlinks and junctions are resolved before the checks,
/// so a path cannot smuggle itself past a protected root.
pub fn validate_install_dir(
    candidate: &Path,
    protected: &[PathBuf],
) -> Result<(), PathSafetyError> {
    if !candidate.is_absolute() {
        return Err(PathSafetyError::NotAbsolute);
    }
    let resolved = normalize_for_check(candidate);

    // Drive roots reject AFTER resolution — "C:\.." is "C:\".
    let comps: Vec<Component> = resolved.components().collect();
    if matches!(
        comps.as_slice(),
        [Component::Prefix(_)] | [Component::Prefix(_), Component::RootDir]
    ) {
        return Err(PathSafetyError::DriveRoot);
    }

    let cand = norm(&resolved);

    let win_dir = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let win = norm(&win_dir);
    if under(&cand, &win) {
        return Err(PathSafetyError::SystemDirectory);
    }

    // Protected program roots (env-provided; absent on non-Windows).
    for var in [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "USERPROFILE",
    ] {
        if let Ok(v) = std::env::var(var) {
            let root = norm(Path::new(v.trim_end_matches(['\\', '/'])));
            if cand == root {
                return Err(PathSafetyError::ProtectedRoot);
            }
        }
    }
    // The Users root itself.
    if let Ok(drive) = std::env::var("SystemDrive") {
        let users = norm(Path::new(&format!(
            "{}\\Users",
            drive.trim_end_matches('\\')
        )));
        if cand == users {
            return Err(PathSafetyError::ProtectedRoot);
        }
    }

    // AppWatch-protected paths: the candidate must neither live inside them
    // nor contain them (an ancestor would take the data root down with it).
    for p in protected {
        if p.as_os_str().is_empty() {
            continue;
        }
        let pp = norm(p);
        if under(&cand, &pp) || under(&pp, &cand) {
            return Err(PathSafetyError::AppWatchData);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_relative_paths() {
        assert_eq!(
            validate_install_dir(Path::new("tools/app"), &[]),
            Err(PathSafetyError::NotAbsolute)
        );
        assert_eq!(
            validate_install_dir(Path::new("./app"), &[]),
            Err(PathSafetyError::NotAbsolute)
        );
    }

    #[cfg(windows)]
    mod win {
        use super::*;

        #[test]
        fn rejects_drive_roots() {
            assert_eq!(
                validate_install_dir(Path::new(r"C:\"), &[]),
                Err(PathSafetyError::DriveRoot)
            );
            assert_eq!(
                validate_install_dir(Path::new("D:/"), &[]),
                Err(PathSafetyError::DriveRoot)
            );
        }

        #[test]
        fn rejects_windows_directory_case_insensitively() {
            assert_eq!(
                validate_install_dir(Path::new(r"C:\Windows"), &[]),
                Err(PathSafetyError::SystemDirectory)
            );
            assert_eq!(
                validate_install_dir(Path::new(r"c:\WINDOWS\System32\drivers\etc"), &[]),
                Err(PathSafetyError::SystemDirectory)
            );
            // "WindowsApps" merely starts with the same string — not under
            // the Windows directory.
            assert!(validate_install_dir(Path::new(r"C:\WindowsApps\MyApp"), &[]).is_ok());
        }

        #[test]
        fn rejects_protected_roots_but_allows_subdirs() {
            for var in [
                "ProgramFiles",
                "ProgramFiles(x86)",
                "ProgramData",
                "USERPROFILE",
            ] {
                if let Ok(v) = std::env::var(var) {
                    assert_eq!(
                        validate_install_dir(Path::new(&v), &[]),
                        Err(PathSafetyError::ProtectedRoot),
                        "{var} root must be rejected"
                    );
                }
            }
            if let Ok(drive) = std::env::var("SystemDrive") {
                assert_eq!(
                    validate_install_dir(Path::new(&format!("{drive}\\Users")), &[]),
                    Err(PathSafetyError::ProtectedRoot)
                );
            }
            // Subdirectories of protected roots are legitimate targets.
            assert!(validate_install_dir(Path::new(r"C:\Program Files\SomeApp"), &[]).is_ok());
        }

        #[test]
        fn rejects_appwatch_data_overlap_both_directions() {
            let data_root = PathBuf::from(r"C:\Users\test\AppData\Local\AppWatchData");
            let config_dir = PathBuf::from(r"C:\Users\test\AppData\Roaming\AppWatch");

            // Equal to a protected path.
            assert_eq!(
                validate_install_dir(&data_root, &[data_root.clone()]),
                Err(PathSafetyError::AppWatchData)
            );
            // Inside it.
            assert_eq!(
                validate_install_dir(&data_root.join("apps").join("foo"), &[data_root.clone()]),
                Err(PathSafetyError::AppWatchData)
            );
            // Ancestors below the Users root: AppWatchData overlap.
            for ancestor in [
                PathBuf::from(r"C:\Users\test\AppData\Local"),
                PathBuf::from(r"C:\Users\test\AppData"),
                PathBuf::from(r"C:\Users\test"),
            ] {
                assert_eq!(
                    validate_install_dir(&ancestor, &[data_root.clone()]),
                    Err(PathSafetyError::AppWatchData),
                    "ancestor {ancestor:?} must be rejected"
                );
            }
            // The Users root itself hits the env-derived protected-roots
            // check first (ProtectedRoot fires before the overlap check).
            if let Ok(drive) = std::env::var("SystemDrive") {
                assert_eq!(
                    validate_install_dir(
                        Path::new(&format!("{drive}\\Users")),
                        &[data_root.clone()]
                    ),
                    Err(PathSafetyError::ProtectedRoot)
                );
            }
            // The config directory is protected too.
            assert_eq!(
                validate_install_dir(&config_dir, &[config_dir.clone()]),
                Err(PathSafetyError::AppWatchData)
            );
            // An unrelated path passes.
            assert!(validate_install_dir(Path::new(r"C:\Tools\App"), &[data_root]).is_ok());
        }

        #[test]
        fn empty_protected_entries_are_ignored() {
            assert!(validate_install_dir(Path::new(r"C:\Tools\App"), &[PathBuf::new()]).is_ok());
        }

        /// Regression: `..` components must be resolved BEFORE the protected
        /// checks. The string-wise comparison missed every one of these — the
        /// OS resolves them into (or out of) the protected roots.
        #[test]
        fn resolves_dotdot_before_the_protected_checks() {
            // Lexical escape INTO the Windows directory: "C:\Temp\..\..\Windows"
            // does not start with "C:\Windows" as a string, but resolves to it.
            assert_eq!(
                validate_install_dir(Path::new(r"C:\__no_such_dir__\..\..\Windows"), &[]),
                Err(PathSafetyError::SystemDirectory)
            );
            // Escape out of a protected root and back into Windows.
            assert_eq!(
                validate_install_dir(Path::new(r"C:\Program Files\..\..\Windows"), &[]),
                Err(PathSafetyError::SystemDirectory)
            );
            // "C:\.." is the drive root after resolution.
            assert_eq!(
                validate_install_dir(Path::new(r"C:\.."), &[]),
                Err(PathSafetyError::DriveRoot)
            );
            // Into the user profile root via dot-dot.
            if let Ok(profile) = std::env::var("USERPROFILE") {
                let escaped = format!("{profile}\\sub\\..");
                assert_eq!(
                    validate_install_dir(Path::new(&escaped), &[]),
                    Err(PathSafetyError::ProtectedRoot)
                );
            }
        }

        /// A path that RESOLVES into the AppWatch data root (or an ancestor of
        /// it) is rejected even when its literal prefix is elsewhere.
        #[test]
        fn resolves_dotdot_into_appwatch_data() {
            let data_root = PathBuf::from(r"C:\Users\test\AppData\Local\AppWatchData");
            let protected = std::slice::from_ref(&data_root);
            // "<somewhere>\..\AppWatchData\evil" resolves to data_root\evil.
            assert_eq!(
                validate_install_dir(
                    Path::new(r"C:\Users\test\AppData\Local\Other\..\AppWatchData\evil"),
                    protected
                ),
                Err(PathSafetyError::AppWatchData)
            );
            // An ancestor reached via dot-dot: "<Local>\AppWatchData\..\.." is
            // C:\Users\test — an ancestor of the data root.
            assert_eq!(
                validate_install_dir(
                    Path::new(r"C:\Users\test\AppData\Local\AppWatchData\..\.."),
                    protected
                ),
                Err(PathSafetyError::AppWatchData)
            );
            // Resolving OUT of the data root is legitimate (the result touches
            // nothing protected).
            assert!(
                validate_install_dir(
                    Path::new(r"C:\Users\test\AppData\Local\AppWatchData\..\Tools"),
                    protected
                )
                .is_ok()
            );
        }

        #[test]
        fn dot_components_are_harmless() {
            assert!(validate_install_dir(Path::new(r"C:\Tools\.\App\.\sub"), &[]).is_ok());
        }
    }

    #[test]
    fn app_name_safety() {
        assert!(is_safe_app_name("App"));
        assert!(is_safe_app_name("My App"));
        assert!(is_safe_app_name("App-1.0_beta"));
        assert!(!is_safe_app_name(""));
        assert!(!is_safe_app_name("   "));
        assert!(!is_safe_app_name("."));
        assert!(!is_safe_app_name(".."));
        assert!(!is_safe_app_name(r"sub\app"));
        assert!(!is_safe_app_name("sub/app"));
        assert!(!is_safe_app_name(r"C:\app"));
        assert!(!is_safe_app_name("..\\..\\Windows"));
        assert!(!is_safe_app_name("app\0evil"));
    }
}
