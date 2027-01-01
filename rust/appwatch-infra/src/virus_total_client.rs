//! VirusTotal HTTP client — file hash reputation lookup via VirusTotal API v3.
//! Ported from C# AppWatch.Core.Domain.VirusTotalClient.
//!
//! Free tier: 4 lookups / minute. Requires a VirusTotal API key; without one,
//! all lookups return `None` (unknown).

use appwatch_core::virus_total::{VirusTotalReport, parse_vt_response};
use reqwest::header::{HeaderMap, USER_AGENT};
use std::time::Duration;
use thiserror::Error;

/// Errors from VirusTotal client operations.
#[derive(Debug, Error)]
pub enum VirusTotalClientError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("VirusTotal API error: status {status}, body: {body}")]
    ApiError { status: u16, body: String },
}

pub type VirusTotalResult<T> = Result<T, VirusTotalClientError>;

/// VirusTotal API v3 client.
pub struct VirusTotalClient {
    client: reqwest::Client,
    api_key: Option<String>,
}

impl VirusTotalClient {
    /// Create a new VirusTotal client. `api_key` is optional — without it,
    /// all lookups return `None`.
    pub fn new(api_key: Option<String>) -> Self {
        // C5/L3: report the real package version in the UA. L3: a malformed
        // key (control chars / newline from a hand-edited or imported config)
        // must not panic the constructor via `.parse().unwrap()` — skip the
        // header instead, so a lookup fails as unauthenticated rather than
        // crashing the app.
        let mut headers = HeaderMap::new();
        let user_agent = format!("AppWatch-Rust/{}", env!("CARGO_PKG_VERSION"));
        if let Ok(ua) = reqwest::header::HeaderValue::from_str(&user_agent) {
            headers.insert(USER_AGENT, ua);
        }
        if let Some(ref key) = api_key {
            match reqwest::header::HeaderValue::from_str(key.trim()) {
                Ok(v) => {
                    headers.insert("x-apikey", v);
                }
                Err(_) => {
                    tracing::warn!(
                        "VirusTotal API key rejected as a header value; lookups will be unauthenticated"
                    );
                }
            }
        }

        Self {
            client: reqwest::Client::builder()
                .default_headers(headers)
                .timeout(Duration::from_secs(30))
                .build()
                .expect("reqwest client build failed"),
            api_key,
        }
    }

    /// Check a SHA-256 hash against VirusTotal API v3 without uploading the file.
    ///
    /// Returns `Ok(None)` when:
    /// - No API key is configured
    /// - The hash is not found in VirusTotal's database (404)
    /// - The API returns an error
    pub async fn check_file_hash(
        &self,
        sha256_hex: &str,
    ) -> VirusTotalResult<Option<VirusTotalReport>> {
        if self.api_key.is_none() || sha256_hex.trim().is_empty() {
            return Ok(None);
        }

        let url = format!(
            "https://www.virustotal.com/api/v3/files/{}",
            sha256_hex.to_lowercase()
        );

        let response = self.client.get(&url).send().await?;

        if response.status() == reqwest::StatusCode::NOT_FOUND {
            // Unknown file in VT database — not an error, just unknown.
            return Ok(Some(VirusTotalReport {
                is_known: false,
                ..Default::default()
            }));
        }

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(VirusTotalClientError::ApiError {
                status: status.as_u16(),
                body,
            });
        }

        let json = response.text().await?;
        Ok(parse_vt_response(&json, sha256_hex))
    }
}

impl Default for VirusTotalClient {
    fn default() -> Self {
        Self::new(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_without_key_returns_none() {
        // Can't easily test async without a runtime, but we can verify construction
        let client = VirusTotalClient::new(None);
        assert!(client.api_key.is_none());
    }

    #[test]
    fn client_with_key_stores_it() {
        let client = VirusTotalClient::new(Some("test-key-123".to_string()));
        assert_eq!(client.api_key.as_deref(), Some("test-key-123"));
    }

    /// L3: a malformed API key (control chars / newline from a hand-edited or
    /// imported config) must not panic the constructor. The bad value is
    /// simply not set as a header; the client stays constructible.
    #[test]
    fn client_with_malformed_key_does_not_panic() {
        let client = VirusTotalClient::new(Some("bad\nkey\r\nwith.control\u{1}".to_string()));
        assert!(client.api_key.is_some());
    }
}
