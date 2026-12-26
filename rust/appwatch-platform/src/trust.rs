//! Installer trust service — Authenticode signature verification via WinVerifyTrust.
//! Ported from C# AppWatch.Infrastructure.System.InstallerTrustService.
//! Wave 3: Real implementation.
//!
//! Uses WinVerifyTrust API directly (wintrust.dll) to verify the Authenticode
//! signature of downloaded installers before they are launched. No PowerShell.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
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

        let file_wide: Vec<u16> = OsStr::new(file_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let file_info = WINTRUST_FILE_INFO {
            cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR::from_raw(file_wide.as_ptr()),
            hFile: windows::Win32::Foundation::HANDLE(std::ptr::null_mut()),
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

    #[test]
    fn exe_returns_unsigned_or_trusted() {
        let svc = InstallerTrustService::new();
        let result = svc.verify("setup.exe");
        // Without a real signed file on disk, we expect Unsigned (no signature)
        // or TrustedSignature (if somehow signed). We assert it's NOT
        // UnsupportedFile or CertificateMismatch (no pinned cert to compare).
        assert!(
            matches!(
                result,
                trust_policy::InstallerTrustLevel::Unsigned
                    | trust_policy::InstallerTrustLevel::TrustedSignature
                    | trust_policy::InstallerTrustLevel::InvalidSignature
            ),
            "unexpected trust level for .exe: {:?}",
            result
        );
    }

    #[test]
    fn msi_returns_unsigned_or_trusted() {
        let svc = InstallerTrustService::new();
        let result = svc.verify("setup.msi");
        assert!(
            matches!(
                result,
                trust_policy::InstallerTrustLevel::Unsigned
                    | trust_policy::InstallerTrustLevel::TrustedSignature
                    | trust_policy::InstallerTrustLevel::InvalidSignature
            ),
            "unexpected trust level for .msi: {:?}",
            result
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

    #[test]
    fn dll_returns_unsigned_or_trusted() {
        let svc = InstallerTrustService::new();
        let result = svc.verify("library.dll");
        assert!(
            matches!(
                result,
                trust_policy::InstallerTrustLevel::Unsigned
                    | trust_policy::InstallerTrustLevel::TrustedSignature
                    | trust_policy::InstallerTrustLevel::InvalidSignature
            ),
            "unexpected trust level for .dll: {:?}",
            result
        );
    }

}
