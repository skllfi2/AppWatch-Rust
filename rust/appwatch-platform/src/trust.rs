//! Installer trust service — Authenticode signature verification via WinVerifyTrust.
//! Ported from C# AppWatch.Infrastructure.System.InstallerTrustService.
//! Wave 3: Real implementation.
//!
//! Uses WinVerifyTrust API directly (wintrust.dll) to verify the Authenticode
//! signature of downloaded installers before they are launched. No PowerShell.

use std::ffi::OsStr;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows::Win32::Foundation::HWND;
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_FILE_INFO, WinVerifyTrust,
};
use windows::core::PCWSTR;

use appwatch_core::trust_policy;

/// Installer trust service — verifies Authenticode signatures of installers.
pub struct InstallerTrustService;

impl InstallerTrustService {
    pub fn new() -> Self {
        Self
    }

    /// Verify the Authenticode signature of a downloaded installer.
    ///
    /// Returns:
    /// - `TrustedSignature` — signed and certificate chain validates
    /// - `Unsigned` — file carries no signature
    /// - `InvalidSignature` — signed but chain/signature broken, revoked, or untrusted
    /// - `UnsupportedFile` — not an .exe/.msi/.dll (nothing to verify)
    pub fn verify(&self, file_path: &str) -> trust_policy::InstallerTrustLevel {
        let path = Path::new(file_path);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        // Only verify executable/installer file types
        if !matches!(ext.as_str(), "exe" | "msi" | "dll") {
            return trust_policy::InstallerTrustLevel::UnsupportedFile;
        }

        // Guard: WinVerifyTrust on a nonexistent path can block indefinitely on
        // some systems — CryptoAPI chain/revocation fetches without timeouts;
        // a GitHub windows runner hung 39+ minutes on exactly this call. A
        // missing file carries no signature; report that instead of entering
        // wintrust. (Downloaded installers always exist by verify time; this
        // only short-circuits the deleted/quarantined/racy case.)
        if !path.is_file() {
            return trust_policy::InstallerTrustLevel::Unsigned;
        }

        // Guard: only genuine signature containers can carry an Authenticode
        // signature — PE/COFF (`MZ`) for exe/dll, OLE Compound File
        // (`D0 CF 11 E0 A1 B1 1A E1`) for msi (MSIs are NOT MZ-prefixed!).
        // Anything else short-circuits without entering wintrust:
        // WinVerifyTrust on unexpected inputs triggers CryptoAPI's
        // network-dependent chain/revocation path, observed blocking 39+ min
        // on a CI runner and minutes locally. Real installers (valid
        // containers) still go through full verification.
        //
        // L5: the file is opened ONCE and the same handle is handed to
        // WinVerifyTrust (instead of hFile=NULL, which makes wintrust re-open
        // by path) — this removes the double-open and the swap window between
        // the magic check and verification.
        let mut file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(_) => return trust_policy::InstallerTrustLevel::Unsigned,
        };
        {
            let mut buf = [0u8; 8];
            let n = file.read(&mut buf).unwrap_or(0);
            let container_magic_ok = match ext.as_str() {
                "msi" => n == 8 && buf == [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1],
                _ => n == 2 && buf[..2] == *b"MZ",
            };
            if !container_magic_ok {
                // L5: the bytes are not the expected signature container for
                // this extension — it is not a verifiable executable at all,
                // so report UnsupportedFile (honest), not Unsigned. Gating is
                // unchanged (can_run treats both as consent-gated); only the
                // refusal message becomes accurate.
                return trust_policy::InstallerTrustLevel::UnsupportedFile;
            }
        }
        // The magic read advanced the file position; wintrust reads the image
        // from the start, so rewind before handing the handle over.
        let _ = file.seek(SeekFrom::Start(0));

        let file_wide: Vec<u16> = OsStr::new(file_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let file_info = WINTRUST_FILE_INFO {
            cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR::from_raw(file_wide.as_ptr()),
            hFile: windows::Win32::Foundation::HANDLE(file.as_raw_handle()),
            pgKnownSubject: std::ptr::null_mut(),
        };

        let result = unsafe {
            WinVerifyTrust(
                HWND::default(),
                &WINTRUST_ACTION_GENERIC_VERIFY_V2 as *const _ as *mut _,
                &file_info as *const _ as *mut _,
            )
        };

        match result {
            0 => trust_policy::InstallerTrustLevel::TrustedSignature,
            -2146762496i32 => trust_policy::InstallerTrustLevel::Unsigned, // TRUST_E_NOSIGNATURE = 0x800b0100
            _ => trust_policy::InstallerTrustLevel::InvalidSignature,
        }
    }
}

impl Default for InstallerTrustService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_service() {
        let _svc = InstallerTrustService::new();
    }

    /// A temporary file with the given extension that is NOT a signature
    /// container (no `MZ` / OLE magic) — carries no Authenticode signature by
    /// definition, so `verify()` short-circuits to `Unsigned` without
    /// entering WinVerifyTrust. The returned `TempDir` guard deletes it on
    /// drop.
    ///
    /// The old versions of these tests verified *nonexistent ambient paths*
    /// ("setup.exe" & co.); WinVerifyTrust on unexpected inputs blocks
    /// indefinitely (39+ minute hang on a GitHub windows runner, minutes
    /// locally — network-dependent CryptoAPI chain/revocation fetches with no
    /// timeouts). Hermetic non-container fixtures make the assertion
    /// deterministic AND fast on every machine.
    fn unsigned_temp_file(ext: &str) -> (std::path::PathBuf, tempfile::TempDir) {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join(format!("sample.{ext}"));
        std::fs::write(path.clone(), b"appwatch-unsigned-test-fixture").unwrap();
        (path, dir)
    }

    /// L5: a `.exe` whose bytes are not a PE container is not a verifiable
    /// executable — it short-circuits to UnsupportedFile (gating unchanged:
    /// still consent-gated, but the refusal message is now accurate) without
    /// entering WinVerifyTrust.
    #[test]
    fn exe_non_container_returns_unsupported() {
        let (path, _dir) = unsigned_temp_file("exe");
        let svc = InstallerTrustService::new();
        assert_eq!(
            svc.verify(path.to_str().unwrap()),
            trust_policy::InstallerTrustLevel::UnsupportedFile
        );
    }

    /// L5: a `.msi` without the OLE Compound File magic is not a verifiable
    /// container — UnsupportedFile, no WinVerifyTrust.
    #[test]
    fn msi_non_container_returns_unsupported() {
        let (path, _dir) = unsigned_temp_file("msi");
        let svc = InstallerTrustService::new();
        assert_eq!(
            svc.verify(path.to_str().unwrap()),
            trust_policy::InstallerTrustLevel::UnsupportedFile
        );
    }

    #[test]
    fn missing_file_is_unsigned_without_calling_wintrust() {
        // Regression guard for the CI hang: verify() must short-circuit a
        // missing path (no WinVerifyTrust call) instead of blocking.
        let svc = InstallerTrustService::new();
        assert_eq!(
            svc.verify("definitely-missing-file.exe"),
            trust_policy::InstallerTrustLevel::Unsigned
        );
    }

    #[test]
    fn unsupported_file_type_returns_unsupported() {
        let svc = InstallerTrustService::new();
        assert_eq!(
            svc.verify("document.txt"),
            trust_policy::InstallerTrustLevel::UnsupportedFile
        );
    }

    #[test]
    fn unsupported_txt_returns_unsupported() {
        let svc = InstallerTrustService::new();
        assert_eq!(
            svc.verify("readme.txt"),
            trust_policy::InstallerTrustLevel::UnsupportedFile
        );
    }

    /// L5: a `.dll` without the `MZ` magic is not a verifiable PE — UnsupportedFile.
    #[test]
    fn dll_non_container_returns_unsupported() {
        let (path, _dir) = unsigned_temp_file("dll");
        let svc = InstallerTrustService::new();
        assert_eq!(
            svc.verify(path.to_str().unwrap()),
            trust_policy::InstallerTrustLevel::UnsupportedFile
        );
    }
}
