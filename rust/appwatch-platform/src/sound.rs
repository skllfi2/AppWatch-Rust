//! Sound service - system sounds for AppWatch events.
//! Ported from C# AppWatch.Infrastructure.SoundService.
//! Wave 5: real implementation via Win32 `PlaySoundW` (winmm).

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
use windows::core::PCWSTR;

/// Sound service - plays system notification sounds.
pub struct SoundService;

impl SoundService {
    pub fn new() -> Self {
        Self
    }

    /// Play a sound file by path (asynchronous, non-blocking). Returns `true`
    /// when Windows accepted the request.
    pub fn play_file(&self, path: &str) -> bool {
        if path.is_empty() || !std::path::Path::new(path).is_file() {
            return false;
        }
        let wide = to_wide(OsStr::new(path));
        let flags = SND_FILENAME | SND_ASYNC | SND_NODEFAULT;
        unsafe { PlaySoundW(PCWSTR(wide.as_ptr()), None, flags).as_bool() }
    }

    /// Play the system "notification" sound (asynchronous).
    pub fn play_notification(&self) -> bool {
        // "SystemNotification" is the registry alias used for notification
        // sounds on modern Windows; fall back to the asterisk sound when the
        // scheme does not define it.
        play_alias("SystemNotification") || play_alias("SystemAsterisk")
    }

    /// Play the system "exclamation" sound (asynchronous).
    pub fn play_exclamation(&self) -> bool {
        play_alias("SystemExclamation")
    }

    /// Play the system "asterisk" sound (asynchronous).
    pub fn play_asterisk(&self) -> bool {
        play_alias("SystemAsterisk")
    }

    /// Play the system "question" sound (asynchronous).
    pub fn play_question(&self) -> bool {
        play_alias("SystemQuestion")
    }
}

fn play_alias(alias: &str) -> bool {
    let wide = to_wide(OsStr::new(alias));
    let flags = SND_ALIAS | SND_ASYNC | SND_NODEFAULT;
    unsafe { PlaySoundW(PCWSTR(wide.as_ptr()), None, flags).as_bool() }
}

fn to_wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

impl Default for SoundService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_service() {
        let _svc = SoundService::new();
    }

    #[test]
    fn empty_or_missing_file_returns_false() {
        let svc = SoundService::new();
        assert!(!svc.play_file(""));
        assert!(!svc.play_file(r"C:\definitely\missing\appwatch_sound.wav"));
    }

    #[test]
    fn play_notification_does_not_panic() {
        let svc = SoundService::new();
        // play_notification may fail on systems without sound, but shouldn't panic.
        let _ = svc.play_notification();
    }

    #[test]
    fn play_exclamation_does_not_panic() {
        let svc = SoundService::new();
        let _ = svc.play_exclamation();
    }

    #[test]
    fn play_asterisk_does_not_panic() {
        let svc = SoundService::new();
        let _ = svc.play_asterisk();
    }

    #[test]
    fn play_question_does_not_panic() {
        let svc = SoundService::new();
        let _ = svc.play_question();
    }
}
