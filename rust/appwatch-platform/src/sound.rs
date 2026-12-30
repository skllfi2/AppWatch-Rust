//! Sound service - system sounds for AppWatch events.
//! Ported from C# AppWatch.Infrastructure.SoundService.
//! Wave 5: real implementation via Win32 `PlaySoundW` (winmm).
//! Plus the WinUI3 `ElementSoundPlayer` UI sounds: the same .raw assets
//! Windows ships in `%SystemRoot%\Media` (Invoke/Show/Hide/Move*/GoBack —
//! 16-bit signed LE PCM, mono, 48 kHz), played through waveOut.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
use windows::core::PCWSTR;

/// WinUI3 `ElementSoundKind` equivalents — the UI sounds Windows already
/// ships for XAML/Xbox apps (`%SystemRoot%\Media\<Name>_48000Hz.raw`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiSound {
    /// Control activation: button click, toggle, menu/shortcut invoke.
    Invoke,
    /// Flyout/dialog opening.
    Show,
    /// Flyout/dialog closing.
    Hide,
    /// Navigation to the next view.
    MoveNext,
    /// Navigation to the previous view.
    MovePrevious,
    /// Back navigation.
    GoBack,
}

impl UiSound {
    /// The asset base name (`<Name>_48000Hz.raw`).
    fn file_stem(self) -> &'static str {
        match self {
            UiSound::Invoke => "Invoke",
            UiSound::Show => "Show",
            UiSound::Hide => "Hide",
            UiSound::MoveNext => "MoveNext",
            UiSound::MovePrevious => "MovePrevious",
            UiSound::GoBack => "GoBack",
        }
    }
}

/// Resolve a WinUI3 UI-sound asset path, or `None` when the OS copy is
/// missing (non-standard/N editions).
fn ui_sound_path(stem: &str) -> Option<std::path::PathBuf> {
    let root = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    let path = root.join("Media").join(format!("{stem}_48000Hz.raw"));
    path.is_file().then_some(path)
}

/// Play raw 16-bit PCM on a worker thread through waveOut — no size limit
/// (the Show asset is ~79 KB, beyond any PlaySound memory comfort), fully
/// asynchronous: the caller never blocks on the audio device.
fn play_pcm_async(samples: &[u8], channels: u16, rate: u32) -> bool {
    use windows::Win32::Media::Audio::{
        waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutUnprepareHeader, waveOutWrite,
        HWAVEOUT, WAVEFORMATEX, WAVEHDR,
    };

    use windows::Win32::Media::Audio::MIDI_WAVE_OPEN_TYPE;

    /// MMSYSERR_NOERROR — winmm returns the raw error code, 0 = success.
    const MM_NOERROR: u32 = 0;
    /// CALLBACK_NULL — the completion flag polling below replaces a callback.
    const CALLBACK_NULL: MIDI_WAVE_OPEN_TYPE = MIDI_WAVE_OPEN_TYPE(0);
    const WHDR_DONE: u32 = 0x40;
    const WAVE_MAPPER_ID: u32 = u32::MAX;

    let data = samples.to_vec();
    std::thread::Builder::new()
        .name("appwatch ui-sound".to_string())
        .spawn(move || {
            // SAFETY: the device/header live entirely inside this thread;
            // the sample buffer is owned by the closure and outlives every
            // call that references it.
            unsafe {
                let mut fmt = WAVEFORMATEX {
                    wFormatTag: 1, // WAVE_FORMAT_PCM
                    nChannels: channels,
                    nSamplesPerSec: rate,
                    nAvgBytesPerSec: rate * u32::from(channels) * 2,
                    nBlockAlign: channels.saturating_mul(2),
                    wBitsPerSample: 16,
                    cbSize: 0,
                };
                let mut out = HWAVEOUT::default();
                if waveOutOpen(
                    Some(&mut out),
                    WAVE_MAPPER_ID,
                    &mut fmt,
                    None,
                    None,
                    CALLBACK_NULL,
                ) != MM_NOERROR
                {
                    return;
                }
                let mut header = WAVEHDR {
                    // The 0.101 metadata types lpData as PSTR (a legacy
                    // metadata quirk — it is really the PCM byte buffer).
                    lpData: windows::core::PSTR(data.as_ptr() as *mut _),
                    dwBufferLength: data.len() as u32,
                    dwBytesRecorded: 0,
                    dwUser: 0,
                    dwFlags: 0,
                    dwLoops: 0,
                    lpNext: std::ptr::null_mut(),
                    reserved: 0,
                };
                let hdr_size = std::mem::size_of::<WAVEHDR>() as u32;
                if waveOutPrepareHeader(out, &mut header, hdr_size) == MM_NOERROR {
                    if waveOutWrite(out, &mut header, hdr_size) == MM_NOERROR {
                        // Wait out the playback (bounded), then release.
                        let deadline =
                            std::time::Instant::now() + std::time::Duration::from_secs(3);
                        while std::time::Instant::now() < deadline {
                            if header.dwFlags & WHDR_DONE != 0 {
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(10));
                        }
                    }
                    let _ = waveOutUnprepareHeader(out, &mut header, hdr_size);
                }
                let _ = waveOutClose(out);
            }
        })
        .is_ok()
}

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

    /// Play one of the WinUI3 `ElementSoundPlayer` UI sounds — the .raw
    /// assets from `%SystemRoot%\Media` (16-bit PCM mono 48 kHz, the exact
    /// sounds XAML apps play). Best-effort: returns `false` when the asset
    /// is missing or no audio device is available; callers ignore the
    /// result (UI sounds must never break an action).
    pub fn play_ui_sound(&self, sound: UiSound) -> bool {
        let Some(path) = ui_sound_path(sound.file_stem()) else {
            return false;
        };
        let Ok(data) = std::fs::read(&path) else {
            return false;
        };
        play_pcm_async(&data, 1, 48000)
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

    #[test]
    fn ui_sound_stems_match_windows_assets() {
        // The asset names must match the %SystemRoot%\Media files exactly
        // (the WinUI3/ElementSoundPlayer set).
        assert_eq!(UiSound::Invoke.file_stem(), "Invoke");
        assert_eq!(UiSound::Show.file_stem(), "Show");
        assert_eq!(UiSound::Hide.file_stem(), "Hide");
        assert_eq!(UiSound::MoveNext.file_stem(), "MoveNext");
        assert_eq!(UiSound::MovePrevious.file_stem(), "MovePrevious");
        assert_eq!(UiSound::GoBack.file_stem(), "GoBack");
    }

    #[test]
    fn ui_sound_path_resolves_on_standard_install() {
        // Every asset of the WinUI3 set ships with Windows — on a standard
        // install all six must resolve.
        for sound in [
            UiSound::Invoke,
            UiSound::Show,
            UiSound::Hide,
            UiSound::MoveNext,
            UiSound::MovePrevious,
            UiSound::GoBack,
        ] {
            assert!(
                ui_sound_path(sound.file_stem()).is_some(),
                "{:?} asset missing",
                sound
            );
        }
    }

    #[test]
    fn ui_sound_play_never_panics() {
        let svc = SoundService::new();
        let _ = svc.play_ui_sound(UiSound::Invoke);
    }
}
