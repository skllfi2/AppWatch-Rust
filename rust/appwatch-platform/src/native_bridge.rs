//! Native system bridge — PE analysis and system information.
//! Ported from C# AppWatch.Infrastructure.NativeSystemBridge.
//!
//! Stub implementation — PE analysis requires complex Windows API calls.
//! Returns None in the stub.

/// PE version info — version information extracted from an executable.
#[derive(Debug, Clone)]
pub struct PeVersionInfo {
    pub file_version: String,
    pub product_version: String,
}

/// PE analyzer — extracts version info from PE files (stub).
pub struct PeAnalyzer;

impl PeAnalyzer {
    pub fn new() -> Self {
        Self
    }

    /// Extract version info from a PE executable file (stub — not implemented).
    pub fn get_version_info(&self, _file_path: &str) -> Option<PeVersionInfo> {
        None
    }
}

impl Default for PeAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_analyzer() {
        let _analyzer = PeAnalyzer::new();
    }

    #[test]
    fn get_version_info_returns_none_for_stub() {
        let analyzer = PeAnalyzer::new();
        assert!(analyzer.get_version_info("nonexistent.exe").is_none());
    }

    #[test]
    fn pe_version_info_struct_has_required_fields() {
        let info = PeVersionInfo {
            file_version: "1.0.0.0".to_string(),
            product_version: "1.0.0.0".to_string(),
        };
        assert_eq!(info.file_version, "1.0.0.0");
        assert_eq!(info.product_version, "1.0.0.0");
    }

    #[test]
    fn get_version_info_with_empty_path() {
        let analyzer = PeAnalyzer::new();
        assert!(analyzer.get_version_info("").is_none());
    }
}
