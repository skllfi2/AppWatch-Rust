//! Dialog service - Windows common dialogs (file open, folder select).
//! Ported from C# AppWatch.Infrastructure.DialogService.
//! Wave 5: real implementation via `IFileOpenDialog` (Common Item Dialog COM).
//!
//! Must be called from a UI thread: the dialog is modal to the calling
//! thread's message loop.

use crate::com::ComGuard;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST,
    FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileOpenDialog, IFileSaveDialog,
    SIGDN_FILESYSPATH,
};
use windows::core::PCWSTR;

/// Dialog service - shows file and folder selection dialogs.
pub struct DialogService;

impl DialogService {
    pub fn new() -> Self {
        Self
    }

    /// Show an open-file dialog.
    ///
    /// * `title` — dialog caption.
    /// * `default_extension` — extension without a leading dot (e.g. `"json"`).
    /// * `filter` — `"Description|*.json;*.jsonc|All files|*.*"` pairs separated
    ///   by `|`; an empty string shows all files.
    ///
    /// Returns the selected file path, or `None` when cancelled.
    pub fn open_file_dialog(
        &self,
        title: &str,
        default_extension: &str,
        filter: &str,
    ) -> Option<String> {
        let dialog = show_dialog(title, filter, default_extension, false)?;
        Some(dialog)
    }

    /// Show a folder-selection dialog. Returns the selected folder path, or
    /// `None` when cancelled.
    pub fn select_folder_dialog(&self, title: &str) -> Option<String> {
        show_dialog(title, "", "", true)
    }

    /// Show a save-file dialog. `filter` uses the same `"Desc|*.ext|..."
    /// format as `open_file_dialog`. Returns the chosen path, or `None` when
    /// cancelled.
    pub fn save_file_dialog(
        &self,
        title: &str,
        default_name: &str,
        default_extension: &str,
        filter: &str,
    ) -> Option<String> {
        let _com = ComGuard::new();
        let dialog: IFileSaveDialog =
            unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()? };

        let title_w = wide(title);
        let name_w = wide(default_name);
        let ext_w = wide(default_extension.trim_start_matches('.'));
        let mut filter_storage = FilterStorage::parse(filter);
        let all_files = wide("All files");
        let all_spec = wide("*.*");
        let all_files_spec = COMDLG_FILTERSPEC {
            pszName: PCWSTR(all_files.as_ptr()),
            pszSpec: PCWSTR(all_spec.as_ptr()),
        };

        unsafe {
            if !title.is_empty() {
                let _ = dialog.SetTitle(PCWSTR(title_w.as_ptr()));
            }
            let _ =
                dialog.SetOptions(FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_OVERWRITEPROMPT);
            if !default_name.is_empty() {
                let _ = dialog.SetFileName(PCWSTR(name_w.as_ptr()));
            }
            if !default_extension.is_empty() {
                let _ = dialog.SetDefaultExtension(PCWSTR(ext_w.as_ptr()));
            }
            let mut specs = filter_storage.specs();
            if specs.is_empty() {
                specs.push(all_files_spec);
                filter_storage.fallback = Some(specs);
                let _ = dialog.SetFileTypes(filter_storage.fallback.as_ref().unwrap());
            } else {
                let _ = dialog.SetFileTypes(&specs);
            }

            if dialog.Show(None).is_err() {
                return None;
            }
            let item = dialog.GetResult().ok()?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            if name.is_null() {
                return None;
            }
            let text = name.to_string().ok();
            CoTaskMemFree(Some(name.0.cast()));
            text.filter(|s| !s.is_empty())
        }
    }
}

/// Run the common item dialog; returns the selected filesystem path.
fn show_dialog(title: &str, filter: &str, default_ext: &str, pick_folders: bool) -> Option<String> {
    let _com = ComGuard::new();
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()? };

    let title_w = wide(title);
    // Keep wide buffers alive for the duration of the call.
    let mut filter_storage = FilterStorage::parse(filter);
    let ext_w = wide(default_ext.trim_start_matches('.'));
    let all_files = wide("All files");
    let all_spec = wide("*.*");
    let all_files_spec = COMDLG_FILTERSPEC {
        pszName: PCWSTR(all_files.as_ptr()),
        pszSpec: PCWSTR(all_spec.as_ptr()),
    };

    let mut result: Option<String> = None;
    unsafe {
        if !title.is_empty() {
            let _ = dialog.SetTitle(PCWSTR(title_w.as_ptr()));
        }

        let mut options = FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        if pick_folders {
            options |= FOS_PICKFOLDERS;
        } else {
            options |= FOS_FILEMUSTEXIST;
        }
        let _ = dialog.SetOptions(options);

        if !pick_folders {
            let mut specs = filter_storage.specs();
            if specs.is_empty() {
                specs.push(all_files_spec);
                filter_storage.fallback = Some(specs);
                // SAFETY: `all_files` / `all_spec` live until the end of this
                // function; the COMDLG_FILTERSPEC points at those buffers.
                let fallback = filter_storage.fallback.as_ref().unwrap();
                let _ = dialog.SetFileTypes(fallback);
            } else {
                let _ = dialog.SetFileTypes(&specs);
            }
            if !default_ext.is_empty() {
                let _ = dialog.SetDefaultExtension(PCWSTR(ext_w.as_ptr()));
            }
        }

        if dialog.Show(None).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        if !name.is_null() {
            let text = name.to_string().ok();
            CoTaskMemFree(Some(name.0.cast()));
            result = text.filter(|s| !s.is_empty());
        }
    }
    result
}

/// Owns the wide buffers backing a list of `COMDLG_FILTERSPEC`.
struct FilterStorage {
    /// `(description, pattern)` wide strings.
    entries: Vec<(Vec<u16>, Vec<u16>)>,
    /// Optional one-entry fallback list, kept alive after construction.
    fallback: Option<Vec<COMDLG_FILTERSPEC>>,
}

impl FilterStorage {
    /// Parse `"Desc|spec|Desc2|spec2"` into wide string pairs.
    fn parse(filter: &str) -> Self {
        let parts: Vec<&str> = filter.split('|').collect();
        let mut entries = Vec::new();
        for pair in parts.chunks(2) {
            if pair.len() == 2 && !pair[0].trim().is_empty() && !pair[1].trim().is_empty() {
                entries.push((wide(pair[0].trim()), wide(pair[1].trim())));
            }
        }
        Self {
            entries,
            fallback: None,
        }
    }

    fn specs(&self) -> Vec<COMDLG_FILTERSPEC> {
        self.entries
            .iter()
            .map(|(name, spec)| COMDLG_FILTERSPEC {
                pszName: PCWSTR(name.as_ptr()),
                pszSpec: PCWSTR(spec.as_ptr()),
            })
            .collect()
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Default for DialogService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_service() {
        let _svc = DialogService::new();
    }

    #[test]
    fn filter_storage_parses_pairs() {
        let storage = FilterStorage::parse("JSON files|*.json;*.jsonc|All files|*.*|ignored");
        assert_eq!(storage.entries.len(), 2);
        assert_eq!(storage.specs().len(), 2);
        let empty = FilterStorage::parse("");
        assert!(empty.specs().is_empty());
    }

    #[test]
    fn wide_is_nul_terminated() {
        let w = wide("json");
        assert_eq!(w.last(), Some(&0));
        assert_eq!(
            &w[..4],
            &[b'j' as u16, b's' as u16, b'o' as u16, b'n' as u16]
        );
    }

    #[test]
    fn filter_storage_empty_input() {
        let storage = FilterStorage::parse("");
        assert!(storage.entries.is_empty());
        assert!(storage.specs().is_empty());
    }

    #[test]
    fn filter_storage_single_entry() {
        let storage = FilterStorage::parse("JSON|*.json");
        assert_eq!(storage.entries.len(), 1);
        assert_eq!(storage.specs().len(), 1);
    }

    #[test]
    fn wide_empty_string_is_null_terminator_only() {
        let w = wide("");
        assert_eq!(w.len(), 1);
        assert_eq!(w[0], 0);
    }

    #[test]
    fn wide_unicode_string() {
        let w = wide("тест");
        // "тест" is 4 Cyrillic chars, each is 1 u16 in UTF-16, plus null terminator
        assert_eq!(w.len(), 5);
        assert_eq!(w.last(), Some(&0));
    }

    #[test]
    fn filter_storage_multiple_entries() {
        let storage = FilterStorage::parse("A|*.a|B|*.b|C|*.c");
        assert_eq!(storage.entries.len(), 3);
        assert_eq!(storage.specs().len(), 3);
    }
}
