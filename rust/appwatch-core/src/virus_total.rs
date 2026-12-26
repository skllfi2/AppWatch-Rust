//! VirusTotal integration — file hash reputation lookup.
//! Ported from C# AppWatch.Core.Domain.VirusTotalClient.
//!
//! Pure domain types and response parsing. The HTTP client lives in
//! `appwatch-infra`; this module contains no OS or network dependencies.

use serde::Deserialize;

/// Report from VirusTotal API v3 file hash lookup.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VirusTotalReport {
    /// Whether the hash is known to VirusTotal.
    pub is_known: bool,
    /// Number of engines reporting malicious.
    pub malicious_count: u32,
    /// Number of engines reporting suspicious.
    pub suspicious_count: u32,
    /// Number of engines reporting harmless.
    pub harmless_count: u32,
    /// Number of engines reporting undetected.
    pub undetected_count: u32,
    /// Permalink to the VirusTotal GUI page for this file.
    pub permalink: Option<String>,
}

impl VirusTotalReport {
    /// Whether the file is considered safe (no malicious or suspicious detections).
    pub fn is_safe(&self) -> bool {
        self.malicious_count == 0 && self.suspicious_count == 0
    }
}

/// Raw VirusTotal API v3 response (file hash lookup).
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct VtResponse {
    data: Option<VtData>,
}

/// Inner data object.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct VtData {
    attributes: Option<VtAttributes>,
}

/// Attributes containing last analysis stats.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct VtAttributes {
    last_analysis_stats: Option<VtStats>,
}

/// Last analysis statistics from VirusTotal.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct VtStats {
    malicious: Option<u32>,
    suspicious: Option<u32>,
    harmless: Option<u32>,
    undetected: Option<u32>,
}

/// Parse a VirusTotal API v3 JSON response into a [`VirusTotalReport`].
///
/// Returns `None` when the response body cannot be parsed or lacks
/// analysis stats (e.g. unknown hash → VT returns 404 with no stats).
pub fn parse_vt_response(json: &str, sha256_hex: &str) -> Option<VirusTotalReport> {
    let response: VtResponse = serde_json::from_str(json).ok()?;
    let stats = response
        .data?
        .attributes?
        .last_analysis_stats?;

    Some(VirusTotalReport {
        is_known: true,
        malicious_count: stats.malicious.unwrap_or(0),
        suspicious_count: stats.suspicious.unwrap_or(0),
        harmless_count: stats.harmless.unwrap_or(0),
        undetected_count: stats.undetected.unwrap_or(0),
        permalink: Some(format!(
            "https://www.virustotal.com/gui/file/{}",
            sha256_hex.to_lowercase()
        )),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_vt_response_with_stats() {
        let json = r#"{
            "data": {
                "attributes": {
                    "last_analysis_stats": {
                        "malicious": 0,
                        "suspicious": 1,
                        "harmless": 60,
                        "undetected": 5
                    }
                }
            }
        }"#;
        let report = parse_vt_response(json, "ABC123").unwrap();
        assert!(report.is_known);
        assert_eq!(report.malicious_count, 0);
        assert_eq!(report.suspicious_count, 1);
        assert_eq!(report.harmless_count, 60);
        assert_eq!(report.undetected_count, 5);
        assert!(report.permalink.as_deref().unwrap().contains("abc123"));
        assert!(!report.is_safe()); // suspicious > 0
    }

    #[test]
    fn parse_vt_response_safe() {
        let json = r#"{
            "data": {
                "attributes": {
                    "last_analysis_stats": {
                        "malicious": 0,
                        "suspicious": 0,
                        "harmless": 66,
                        "undetected": 0
                    }
                }
            }
        }"#;
        let report = parse_vt_response(json, "DEF456").unwrap();
        assert!(report.is_safe());
    }

    #[test]
    fn parse_vt_response_malicious_unsafe() {
        let json = r#"{
            "data": {
                "attributes": {
                    "last_analysis_stats": {
                        "malicious": 5,
                        "suspicious": 0,
                        "harmless": 60,
                        "undetected": 1
                    }
                }
            }
        }"#;
        let report = parse_vt_response(json, "MAL1").unwrap();
        assert!(report.is_known);
        assert!(!report.is_safe());
        assert_eq!(report.malicious_count, 5);
    }

    #[test]
    fn parse_vt_response_null_stats_fields() {
        let json = r#"{
            "data": {
                "attributes": {
                    "last_analysis_stats": {
                        "malicious": null,
                        "suspicious": null,
                        "harmless": null,
                        "undetected": null
                    }
                }
            }
        }"#;
        let report = parse_vt_response(json, "NULL").unwrap();
        assert_eq!(report.malicious_count, 0);
        assert_eq!(report.suspicious_count, 0);
        assert_eq!(report.harmless_count, 0);
        assert_eq!(report.undetected_count, 0);
        assert!(report.is_safe());
    }

    #[test]
    fn parse_vt_response_missing_data_returns_none() {
        let json = r#"{}"#;
        assert!(parse_vt_response(json, "ABC").is_none());
    }

    #[test]
    fn parse_vt_response_missing_attributes_returns_none() {
        let json = r#"{"data": {}}"#;
        assert!(parse_vt_response(json, "ABC").is_none());
    }

    #[test]
    fn parse_vt_response_empty_returns_none() {
        assert!(parse_vt_response("", "ABC").is_none());
    }

    #[test]
    fn virus_total_report_default_is_safe() {
        let report = VirusTotalReport::default();
        assert!(report.is_safe());
        assert!(!report.is_known);
    }

    #[test]
    fn permalink_uses_lowercase_hash() {
        let json = r#"{
            "data": {
                "attributes": {
                    "last_analysis_stats": {
                        "malicious": 0,
                        "suspicious": 0,
                        "harmless": 1,
                        "undetected": 0
                    }
                }
            }
        }"#;
        let report = parse_vt_response(json, "ABCDEF").unwrap();
        assert!(report.permalink.as_deref().unwrap().contains("abcdef"));
        assert!(!report.permalink.as_deref().unwrap().contains("ABCDEF"));
    }
}
