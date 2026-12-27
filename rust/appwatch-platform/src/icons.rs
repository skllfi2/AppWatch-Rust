//! Icon extractor - extract icons from .exe/.dll files.
//! Ported from C# AppWatch.Infrastructure.IconExtractor / IconGenerator.
//! Wave 5: real implementation via Win32 `ExtractIconExW` with an HICON cache.
//!
//! Handles returned by `extract_icon` are owned by the extractor and stay
//! valid until `destroy_icon`, `clear_cache`, or drop.

use std::collections::HashMap;
use std::sync::Mutex;

use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
use windows::core::PCWSTR;

/// Icon extractor - extracts and caches icons from executable files.
pub struct IconExtractor {
    /// `(path, icon_index)` -> raw `HICON` value.
    cache: Mutex<HashMap<(String, i32), isize>>,
}

impl IconExtractor {
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Extract the icon at `index` (usually 0) from `path`.
    ///
    /// Returns the raw `HICON` value as `isize`, or `None` when the file has
    /// no icon at that index. Results are cached per `(path, index)`.
    pub fn extract_icon(&self, path: &str) -> Option<isize> {
        self.extract_icon_at(path, 0)
    }

    /// Extract the icon at a specific index (negative indices follow
    /// `ExtractIconExW` semantics: `-1` returns the number of icons).
    pub fn extract_icon_at(&self, path: &str, index: i32) -> Option<isize> {
        if path.trim().is_empty() || index < 0 {
            return None;
        }
        let key = (path.to_string(), index);
        if let Ok(cache) = self.cache.lock()
            && let Some(handle) = cache.get(&key)
        {
            return Some(*handle);
        }

        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut large = HICON::default();
        let count = unsafe {
            ExtractIconExW(
                PCWSTR(wide.as_ptr()),
                index,
                Some(&mut large as *mut HICON),
                None,
                1,
            )
        };
        if count == 0 || large.is_invalid() {
            return None;
        }
        let raw = large.0 as isize;
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(key, raw);
        }
        Some(raw)
    }

    /// Number of icons embedded in `path` (0 when unreadable).
    pub fn icon_count(&self, path: &str) -> u32 {
        if path.trim().is_empty() {
            return 0;
        }
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { ExtractIconExW(PCWSTR(wide.as_ptr()), -1, None, None, 0) }
    }

    /// Destroy an icon previously returned by `extract_icon` and drop it from
    /// the cache. Returns `true` when the handle was tracked.
    pub fn destroy_icon(&self, icon: isize) -> bool {
        let removed = self
            .cache
            .lock()
            .ok()
            .and_then(|mut cache| {
                let key = cache
                    .iter()
                    .find(|(_, v)| **v == icon)
                    .map(|(k, _)| k.clone())?;
                cache.remove(&key)
            })
            .is_some();
        if removed {
            unsafe {
                let _ = DestroyIcon(HICON(icon as *mut core::ffi::c_void));
            }
        }
        removed
    }

    /// Destroy every cached icon handle.
    pub fn clear_cache(&self) {
        let handles: Vec<isize> = match self.cache.lock() {
            Ok(mut cache) => cache.drain().map(|(_, v)| v).collect(),
            Err(_) => Vec::new(),
        };
        for icon in handles {
            unsafe {
                let _ = DestroyIcon(HICON(icon as *mut core::ffi::c_void));
            }
        }
    }

    /// Whether `path` currently has a cached icon at `index`.
    pub fn is_cached(&self, path: &str, index: i32) -> bool {
        self.cache
            .lock()
            .map(|c| c.contains_key(&(path.to_string(), index)))
            .unwrap_or(false)
    }
}

impl Drop for IconExtractor {
    fn drop(&mut self) {
        self.clear_cache();
    }
}

impl Default for IconExtractor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_service() {
        let _svc = IconExtractor::new();
    }

    #[test]
    fn empty_path_has_no_icon() {
        let svc = IconExtractor::new();
        assert_eq!(svc.extract_icon(""), None);
        assert_eq!(svc.icon_count(""), 0);
        assert!(!svc.destroy_icon(0));
    }

    #[test]
    fn extracts_and_caches_notepad_icon() {
        let path = r"C:\Windows\System32\notepad.exe";
        if !std::path::Path::new(path).exists() {
            return;
        }
        let svc = IconExtractor::new();
        assert!(svc.icon_count(path) >= 1);
        let icon = svc.extract_icon(path).expect("notepad has an icon");
        assert!(svc.is_cached(path, 0));
        // Second call returns the cached handle without a new allocation.
        assert_eq!(svc.extract_icon(path), Some(icon));
        svc.clear_cache();
        assert!(!svc.is_cached(path, 0));
    }

    #[test]
    fn missing_file_returns_none() {
        let svc = IconExtractor::new();
        assert!(
            svc.extract_icon(r"C:\definitely\missing\file.exe")
                .is_none()
        );
        assert_eq!(svc.icon_count(r"C:\definitely\missing\file.exe"), 0);
    }
}
