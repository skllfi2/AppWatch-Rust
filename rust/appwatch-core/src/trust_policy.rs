//! InstallerTrustPolicy — pure gating policy for launching downloaded installers.
//! Ported from C# AppWatch.Core.Domain.InstallerTrustPolicy.
//!
//! B7 — a broken signature or certificate mismatch never runs; an unsigned one
//! runs only with explicit per-app consent (`allow_unsigned_installer`).

/// Result of verifying a downloaded installer's Authenticode signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerTrustLevel {
    /// Signed and the certificate chain validates (WinVerifyTrust S_OK).
    TrustedSignature,
    /// File carries no signature at all (TRUST_E_NOSIGNATURE).
    Unsigned,
    /// Signed but the chain/signature is broken, revoked or untrusted.
    InvalidSignature,
    /// Signature is valid but differs from the pinned certificate thumbprint or subject.
    CertificateMismatch,
    /// Not an .exe/.msi — nothing to verify (treated as unsigned for gating).
    UnsupportedFile,
}

impl InstallerTrustLevel {
    /// Human-readable reason for refusing to run the installer.
    pub fn refusal_reason(self) -> &'static str {
        match self {
            InstallerTrustLevel::CertificateMismatch => {
                "CRITICAL: Certificate changed or thumbprint does not match the pinned author!"
            }
            InstallerTrustLevel::InvalidSignature => "installer signature is invalid or untrusted",
            InstallerTrustLevel::Unsigned => {
                "installer is not signed (enable unsigned installers in app settings)"
            }
            InstallerTrustLevel::UnsupportedFile => "unsupported installer type",
            _ => "unknown trust level",
        }
    }
}

/// Pure gating policy: can the installer be launched?
pub fn can_run(level: InstallerTrustLevel, allow_unsigned: bool) -> bool {
    match level {
        InstallerTrustLevel::TrustedSignature => true,
        InstallerTrustLevel::Unsigned | InstallerTrustLevel::UnsupportedFile => allow_unsigned,
        _ => false, // InvalidSignature, CertificateMismatch never run
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_run_gates_by_level_and_consent() {
        // TrustedSignature always runs
        assert!(can_run(InstallerTrustLevel::TrustedSignature, false));
        assert!(can_run(InstallerTrustLevel::TrustedSignature, true));
        // Unsigned runs only with consent
        assert!(!can_run(InstallerTrustLevel::Unsigned, false));
        assert!(can_run(InstallerTrustLevel::Unsigned, true));
        // InvalidSignature NEVER runs (broken signature)
        assert!(!can_run(InstallerTrustLevel::InvalidSignature, false));
        assert!(!can_run(InstallerTrustLevel::InvalidSignature, true));
        // UnsupportedFile runs only with consent
        assert!(!can_run(InstallerTrustLevel::UnsupportedFile, false));
        assert!(can_run(InstallerTrustLevel::UnsupportedFile, true));
        // CertificateMismatch never runs
        assert!(!can_run(InstallerTrustLevel::CertificateMismatch, false));
        assert!(!can_run(InstallerTrustLevel::CertificateMismatch, true));
    }

    #[test]
    fn refusal_reason_mentions_signature_or_consent() {
        assert!(
            InstallerTrustLevel::Unsigned
                .refusal_reason()
                .contains("not signed")
        );
        assert!(
            InstallerTrustLevel::InvalidSignature
                .refusal_reason()
                .contains("invalid")
        );
    }

    #[test]
    fn refusal_reason_for_certificate_mismatch() {
        let reason = InstallerTrustLevel::CertificateMismatch.refusal_reason();
        assert!(reason.contains("CRITICAL"));
        assert!(reason.contains("pinned"));
    }

    #[test]
    fn refusal_reason_for_unsupported_file() {
        let reason = InstallerTrustLevel::UnsupportedFile.refusal_reason();
        assert!(reason.contains("unsupported"));
    }

    #[test]
    fn refusal_reason_for_trusted_signature() {
        let reason = InstallerTrustLevel::TrustedSignature.refusal_reason();
        assert!(reason.contains("unknown"));
    }

    #[test]
    fn can_run_unsupported_file_with_consent() {
        assert!(!can_run(InstallerTrustLevel::UnsupportedFile, false));
        assert!(can_run(InstallerTrustLevel::UnsupportedFile, true));
    }
}
