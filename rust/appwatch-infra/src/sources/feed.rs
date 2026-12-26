//! Feed/Web release source provider.
//! Fetches release info from a generic web/feed URL and parses a JSON array
//! of releases, or a simple version text response.

use appwatch_core::models::{AppConfig, ReleaseAsset, ReleaseInfo, TrackedApp};
use appwatch_core::update_sources::{SourceCheckResult, UpdateSourceProvider, UpdateSourceType};
use reqwest::header::{HeaderMap, USER_AGENT};
use serde::Deserialize;
use std::future::Future;
use std::pin::Pin;
use thiserror::Error;

/// Errors from Feed/Web client operations.
#[derive(Debug, Error)]
pub enum FeedClientError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// A release entry from a feed.
#[derive(Debug, Deserialize)]
struct FeedRelease {
    tag_name: String,
    is_prerelease: Option<bool>,
    published_at: Option<String>,
    assets: Option<Vec<FeedAsset>>,
    body: Option<String>,
}

/// An asset from a feed.
#[derive(Debug, Deserialize)]
struct FeedAsset {
    name: String,
    download_url: String,
    size: Option<u64>,
    digest_sha256: Option<String>,
}

/// Feed/Web API client for releases.
pub struct FeedClient {
    client: reqwest::Client,
}

impl FeedClient {
    /// Create a new Feed client.
    pub fn new() -> Self {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, "AppWatch-Rust/0.1".parse().unwrap());

        Self {
            client: reqwest::Client::builder()
                .default_headers(headers)
                .build()
                .expect("reqwest client build failed"),
        }
    }

    /// Fetch releases from a feed URL.
    pub async fn get_releases(&self, url: &str) -> Result<Vec<ReleaseInfo>, FeedClientError> {
        let releases: Vec<FeedRelease> = self
            .client
            .get(url)
            .send()
            .await
            .map_err(FeedClientError::Http)?
            .json()
            .await
            .map_err(FeedClientError::Http)?;

        let mut result = Vec::new();
        for r in releases {
            let published_at = r
                .published_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .unwrap_or_else(chrono::Utc::now);

            let assets = r
                .assets
                .unwrap_or_default()
                .into_iter()
                .map(|a| ReleaseAsset {
                    name: a.name,
                    download_url: a.download_url,
                    size: a.size.unwrap_or(0),
                    digest_sha256: a.digest_sha256,
                })
                .collect();

            result.push(ReleaseInfo {
                tag_name: r.tag_name,
                is_prerelease: r.is_prerelease.unwrap_or(false),
                published_at,
                assets,
                body: r.body,
            });
        }

        Ok(result)
    }
}

/// Feed/Web source provider — implements `UpdateSourceProvider`.
pub struct FeedSourceProvider;

impl FeedSourceProvider {
    pub fn new() -> Self {
        Self
    }
}

impl UpdateSourceProvider for FeedSourceProvider {
    fn source_type(&self) -> UpdateSourceType {
        UpdateSourceType::FeedOrWeb
    }

    fn check<'b>(
        &self,
        app: &'b TrackedApp,
        _config: Option<&'b AppConfig>,
    ) -> Pin<Box<dyn Future<Output = SourceCheckResult> + Send + 'b>> {
        Box::pin(async move {
            let feed_url = match &app.feed_or_web_url {
                Some(u) => u.clone(),
                None => {
                    return SourceCheckResult {
                        releases: Vec::new(),
                        strategy: app.strategy,
                        source_type: UpdateSourceType::FeedOrWeb,
                        error: Some("no feed_or_web_url configured".to_string()),
                    };
                }
            };

            let client = FeedClient::new();

            let releases = match client.get_releases(&feed_url).await {
                Ok(r) => r,
                Err(e) => {
                    return SourceCheckResult {
                        releases: Vec::new(),
                        strategy: app.strategy,
                        source_type: UpdateSourceType::FeedOrWeb,
                        error: Some(e.to_string()),
                    };
                }
            };

            SourceCheckResult {
                releases,
                strategy: app.strategy,
                source_type: UpdateSourceType::FeedOrWeb,
                error: None,
            }
        })
    }
}

impl Default for FeedClient {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for FeedSourceProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_source_type_is_feed() {
        let provider = FeedSourceProvider;
        assert_eq!(provider.source_type(), UpdateSourceType::FeedOrWeb);
    }

    #[test]
    fn new_creates_provider() {
        let _provider = FeedSourceProvider::new();
    }
}
