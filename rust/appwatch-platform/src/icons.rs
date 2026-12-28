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

    /// Extract the icon at `index` (usually 0) from `path` as straight-alpha
    /// RGBA8 pixels (top row first), longest side capped at `max_side` via an
    /// alpha-weighted box filter. Returns `(width, height, rgba)` with
    /// `rgba.len() == width * height * 4`.
    ///
    /// The `HICON` itself stays owned by the extractor's cache; the temporary
    /// `GetIconInfo` bitmaps are deleted before returning. `None` when the file
    /// has no icon, exposes no 32-bit colour bitmap, or the DIB read fails —
    /// callers fall back to their placeholder art (letter monogram).
    ///
    /// GDI calls run on whichever thread invokes this; AppWatch calls it from
    /// the UI thread only.
    #[cfg(windows)]
    pub fn extract_icon_rgba(&self, path: &str, max_side: u32) -> Option<(u32, u32, Vec<u8>)> {
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC,
            GetDIBits, GetObjectW, HGDIOBJ, ReleaseDC,
        };
        use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, HICON, ICONINFO};

        let handle = self.extract_icon(path)?;
        let mut info = ICONINFO::default();
        let got_info = unsafe { GetIconInfo(HICON(handle as *mut core::ffi::c_void), &mut info) };
        if got_info.is_err() {
            return None;
        }
        let color = info.hbmColor;
        if color.is_invalid() {
            // Monochrome-only icon: no 32-bit colour bitmap to read.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
            }
            return None;
        }

        // Bitmap dimensions.
        let mut bm = BITMAP::default();
        let got_obj = unsafe {
            GetObjectW(
                HGDIOBJ(color.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut BITMAP as *mut core::ffi::c_void),
            )
        };
        if got_obj == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(color.0));
                let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
            }
            return None;
        }
        let w = bm.bmWidth as u32;
        let h = bm.bmHeight as u32;

        // 32bpp BGRA, top-down (negative height), via a screen DC.
        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // `None` = the screen DC; only used as a palette context for a 32bpp DIB.
        let hdc = unsafe { GetDC(None) };
        let lines = unsafe {
            GetDIBits(
                hdc,
                color,
                0,
                h,
                Some(bgra.as_mut_ptr() as *mut core::ffi::c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        unsafe {
            let _ = ReleaseDC(None, hdc);
            let _ = DeleteObject(HGDIOBJ(color.0));
            let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        }
        if lines == 0 {
            return None;
        }

        // BGRA -> straight-alpha RGBA.
        let mut rgba = vec![0u8; bgra.len()];
        let (dst, _) = rgba.as_chunks_mut::<4>();
        let (src, _) = bgra.as_chunks::<4>();
        for (d, s) in dst.iter_mut().zip(src.iter()) {
            let [b, g, r, a] = *s;
            d[0] = r;
            d[1] = g;
            d[2] = b;
            d[3] = a;
        }
        Some(box_downscale(w, h, &rgba, max_side))
    }
}

/// Alpha-weighted box filter: shrink `rgba` (`w`×`h`, straight alpha) so its
/// longest side is at most `max_side`, preserving aspect. Each channel is
/// averaged as `Σ(c·a) / Σa` (colour weighted by alpha), so transparent
/// borders do not bleed dark halos into edge pixels; the output alpha is the
/// plain mean `Σa / n`. Returns `(w, h, rgba)`.
fn box_downscale(w: u32, h: u32, rgba: &[u8], max_side: u32) -> (u32, u32, Vec<u8>) {
    if w <= max_side && h <= max_side {
        return (w, h, rgba.to_vec());
    }
    let scale = f64::from(max_side) / f64::from(w.max(h));
    let tw = (f64::from(w) * scale).round().max(1.0) as u32;
    let th = (f64::from(h) * scale).round().max(1.0) as u32;
    let mut out = vec![0u8; (tw as usize) * (th as usize) * 4];
    for ty in 0..th {
        let y0 = (f64::from(ty) * f64::from(h) / f64::from(th)) as u32;
        let y1 =
            (((f64::from(ty + 1)) * f64::from(h) / f64::from(th)).ceil() as u32).clamp(y0 + 1, h);
        for tx in 0..tw {
            let x0 = (f64::from(tx) * f64::from(w) / f64::from(tw)) as u32;
            let x1 = (((f64::from(tx + 1)) * f64::from(w) / f64::from(tw)).ceil() as u32)
                .clamp(x0 + 1, w);
            let mut r_sum = 0u64;
            let mut g_sum = 0u64;
            let mut b_sum = 0u64;
            let mut a_sum = 0u64;
            let mut count = 0u64;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let idx = ((sy as usize) * (w as usize) + (sx as usize)) * 4;
                    let a = u64::from(rgba[idx + 3]);
                    r_sum += u64::from(rgba[idx]) * a;
                    g_sum += u64::from(rgba[idx + 1]) * a;
                    b_sum += u64::from(rgba[idx + 2]) * a;
                    a_sum += a;
                    count += 1;
                }
            }
            let oidx = ((ty as usize) * (tw as usize) + (tx as usize)) * 4;
            // checked_div: a fully transparent box (a_sum == 0) averages to
            // transparent black instead of panicking.
            let avg =
                |num: u64, den: u64| -> u8 { num.checked_div(den).map_or(0, |v| v.min(255)) as u8 };
            out[oidx] = avg(r_sum, a_sum);
            out[oidx + 1] = avg(g_sum, a_sum);
            out[oidx + 2] = avg(b_sum, a_sum);
            out[oidx + 3] = avg(a_sum, count);
        }
    }
    (tw, th, out)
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

    #[test]
    #[cfg(windows)]
    fn extracts_notepad_icon_as_rgba() {
        let path = r"C:\Windows\System32\notepad.exe";
        if !std::path::Path::new(path).exists() {
            return;
        }
        let svc = IconExtractor::new();
        let (w, h, rgba) = svc
            .extract_icon_rgba(path, 40)
            .expect("notepad has an extractable icon");
        assert!(w > 0 && h > 0);
        assert!(w <= 40 && h <= 40, "downscaled to max_side");
        assert_eq!(rgba.len(), (w as usize) * (h as usize) * 4);
        // Some pixel must carry alpha (icons are not fully transparent).
        assert!(rgba.iter().step_by(4).any(|&a| a > 0));
    }

    #[test]
    fn downscale_preserves_size_when_under_limit() {
        let src = vec![128u8; 4 * 4 * 4];
        let (w, h, out) = box_downscale(4, 4, &src, 40);
        assert_eq!((w, h), (4, 4));
        assert_eq!(out, src);
    }

    #[test]
    fn downscale_caps_longest_side_and_keeps_aspect() {
        // 80x40 solid red, opaque -> 40x20.
        let mut src = vec![0u8; 80 * 40 * 4];
        let (chunks, _) = src.as_chunks_mut::<4>();
        for px in chunks.iter_mut() {
            px[0] = 255; // R
            px[3] = 255; // A
        }
        let (w, h, out) = box_downscale(80, 40, &src, 40);
        assert_eq!((w, h), (40, 20));
        assert_eq!(out.len(), 40 * 20 * 4);
        assert_eq!(out[0], 255); // R preserved
        assert_eq!(out[3], 255); // A preserved
    }

    #[test]
    fn downscale_alpha_weighted_average() {
        // 2x1: half-opaque red + fully transparent green -> averaged alpha,
        // colour un-premultiplied back toward red.
        let src = vec![
            255, 0, 0, 128, // red, a=128
            0, 255, 0, 0, // green, a=0
        ];
        // max_side=1 forces a 1x1 box over both pixels.
        let (w, h, out) = box_downscale(2, 1, &src, 1);
        assert_eq!((w, h), (1, 1));
        assert_eq!(out[3], 64); // (128+0)/2
        // r_sum = 255*128, a_sum = 128 -> r = 255.
        assert_eq!(out[0], 255);
        assert_eq!(out[1], 0);
        assert_eq!(out[2], 0);
    }
}
