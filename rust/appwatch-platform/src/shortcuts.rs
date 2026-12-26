//! Shortcut service - create desktop and start menu shortcuts.
//! Ported from C# AppWatch.Infrastructure.ShortcutService.
//! Wave 5: real implementation via `IShellLinkW` + `IPersistFile` (COM).
//!
//! `.lnk` files are written to the user's Desktop or Start Menu Programs
//! folder (`SHGetKnownFolderPath(FOLDERID_Desktop / FOLDERID_Programs)`),
//! falling back to the environment-based locations when the known folder
//! lookup fails.

use std::path::{Path, PathBuf};

use crate::com::ComGuard;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink,
};
use windows::core::{Interface, PCWSTR, PWSTR};

/// Shortcut service - creates shortcuts (.lnk files).
pub struct ShortcutService {
    /// Override for the desktop folder (tests).
    desktop_dir: Option<PathBuf>,
    /// Override for the start menu programs folder (tests).
    programs_dir: Option<PathBuf>,
}

impl ShortcutService {
    pub fn new() -> Self {
        Self {
            desktop_dir: None,
            programs_dir: None,
        }
    }

    /// Create a service that writes shortcuts into explicit folders instead of
    /// the user's real Desktop / Start Menu (used by tests).
    pub fn with_dirs(desktop_dir: PathBuf, programs_dir: PathBuf) -> Self {
        Self {
            desktop_dir: Some(desktop_dir),
            programs_dir: Some(programs_dir),
        }
    }

    /// Create a desktop shortcut.
    pub fn create_desktop_shortcut(
        &self,
        name: &str,
        target: &str,
        arguments: &str,
        working_dir: &str,
    ) -> bool {
        let dir = self
            .desktop_dir
            .clone()
            .or_else(|| known_folder(&FOLDERID_Desktop))
            .or_else(|| env_folder("USERPROFILE", "Desktop"));
        match dir {
            Some(dir) => create_shortcut(&dir, name, target, arguments, working_dir).is_ok(),
            None => false,
        }
    }

    /// Create a start menu shortcut.
    pub fn create_start_menu_shortcut(
        &self,
        name: &str,
        target: &str,
        arguments: &str,
        working_dir: &str,
    ) -> bool {
        let dir = self
            .programs_dir
            .clone()
            .or_else(|| known_folder(&FOLDERID_Programs))
            .or_else(|| env_folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs"));
        match dir {
            Some(dir) => create_shortcut(&dir, name, target, arguments, working_dir).is_ok(),
            None => false,
        }
    }
}

/// Build the `.lnk` path for a shortcut name inside `dir`, sanitizing characters
/// that are not allowed in Windows file names.
fn shortcut_path(dir: &Path, name: &str) -> PathBuf {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let mut clean = clean.trim().trim_end_matches('.').to_string();
    if clean.is_empty() {
        clean = "AppWatch Shortcut".to_string();
    }
    let file_name = if clean.to_ascii_lowercase().ends_with(".lnk") {
        clean
    } else {
        format!("{clean}.lnk")
    };
    dir.join(file_name)
}

/// Write one `.lnk` file using the Shell Link COM object.
fn create_shortcut(
    dir: &Path,
    name: &str,
    target: &str,
    arguments: &str,
    working_dir: &str,
) -> Result<(), String> {
    if target.trim().is_empty() {
        return Err("shortcut target is empty".to_string());
    }
    if !Path::new(target).exists() {
        return Err(format!("shortcut target does not exist: {target}"));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("create shortcut dir: {e}"))?;
    let lnk_path = shortcut_path(dir, name);

    let _com = ComGuard::new();
    let link: IShellLinkW = unsafe {
        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("create ShellLink: {e}"))?
    };

    let target_w = wide(target);
    let args_w = wide(arguments);
    let work_w = wide(working_dir);
    let desc_w = wide(name);
    let lnk_w = wide(&lnk_path.to_string_lossy());

    unsafe {
        link.SetPath(PCWSTR(target_w.as_ptr()))
            .map_err(|e| format!("SetPath: {e}"))?;
        link.SetArguments(PCWSTR(args_w.as_ptr()))
            .map_err(|e| format!("SetArguments: {e}"))?;
        if !working_dir.is_empty() {
            link.SetWorkingDirectory(PCWSTR(work_w.as_ptr()))
                .map_err(|e| format!("SetWorkingDirectory: {e}"))?;
        }
        link.SetDescription(PCWSTR(desc_w.as_ptr()))
            .map_err(|e| format!("SetDescription: {e}"))?;
        let persist: IPersistFile = link.cast().map_err(|e| format!("IPersistFile: {e}"))?;
        persist
            .Save(PCWSTR(lnk_w.as_ptr()), true)
            .map_err(|e| format!("IPersistFile::Save: {e}"))?;
    }

    if lnk_path.exists() {
        Ok(())
    } else {
        Err("shortcut file was not created".to_string())
    }
}

/// Resolve a Windows known folder via `SHGetKnownFolderPath`.
fn known_folder(folder_id: &windows::core::GUID) -> Option<PathBuf> {
    let _com = ComGuard::new();
    let raw: PWSTR = unsafe { SHGetKnownFolderPath(folder_id, Default::default(), None).ok()? };
    let path = pwstr_to_path(raw);
    unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(raw.0.cast())) };
    path
}

fn pwstr_to_path(raw: PWSTR) -> Option<PathBuf> {
    if raw.is_null() {
        return None;
    }
    let text = unsafe { raw.to_string().ok()? };
    if text.is_empty() {
        None
    } else {
        Some(PathBuf::from(text))
    }
}

fn env_folder(var: &str, suffix: &str) -> Option<PathBuf> {
    let base = std::env::var_os(var)?;
    if base.is_empty() {
        None
    } else {
        Some(PathBuf::from(base).join(suffix))
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Default for ShortcutService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_service() {
        let _svc = ShortcutService::new();
    }

    #[test]
    fn shortcut_path_sanitizes_and_appends_extension() {
        let p = shortcut_path(Path::new(r"C:\tmp"), r#"Tool: <A/B>"#);
        assert_eq!(p, PathBuf::from(r"C:\tmp\Tool_ _A_B_.lnk"));
        let p = shortcut_path(Path::new(r"C:\tmp"), "Already.lnk");
        assert_eq!(p, PathBuf::from(r"C:\tmp\Already.lnk"));
        let p = shortcut_path(Path::new(r"C:\tmp"), "   ");
        assert_eq!(p, PathBuf::from(r"C:\tmp\AppWatch Shortcut.lnk"));
    }

    #[test]
    fn create_shortcut_rejects_missing_target() {
        let dir = std::env::temp_dir().join("appwatch_shortcut_test_missing");
        let _ = std::fs::remove_dir_all(&dir);
        let err = create_shortcut(&dir, "Missing", r"C:\no\such\target.exe", "", "").unwrap_err();
        assert!(err.contains("does not exist"));
    }

    #[test]
    fn create_shortcut_writes_lnk_file() {
        let root = std::env::temp_dir().join("appwatch_shortcut_test");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let target = root.join("target.exe");
        std::fs::write(&target, b"MZ").unwrap();
        let svc = ShortcutService::with_dirs(root.join("desktop"), root.join("programs"));
        let work = root.to_string_lossy().to_string();
        let target_str = target.to_string_lossy().to_string();

        assert!(svc.create_desktop_shortcut("My App", &target_str, "--flag", &work));
        assert!(svc.create_start_menu_shortcut("My App", &target_str, "", &work));
        assert!(root.join("desktop").join("My App.lnk").exists());
        assert!(root.join("programs").join("My App.lnk").exists());

        // Sanitized name is used on disk.
        assert!(svc.create_desktop_shortcut("Bad:Name?", &target_str, "", &work));
        assert!(root.join("desktop").join("Bad_Name_.lnk").exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
