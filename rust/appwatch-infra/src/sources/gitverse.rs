//! GitVerse release source provider.
//! GitVerse (gitee.com) API for releases: /api/v5/repos/{owner}/{repo}/releases.

use appwatch_core::models::{AppConfig, ReleaseInfo, TrackedApp};
use appwatch_core::update_sources::{SourceCheckResult, UpdateSourceProvider, UpdateSourceType};
use reqwest::header::{HeaderMap, USER_AGENT};
use serde::Deserialize;
use std::future::Future;
use std::pin::Pin;
use thiserror::Error;

/// Errors from GitVerse API client operations.
#[derive(Debug, Error)]
pub enum GitVerseClientError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// A GitVerse release (tag) from the API.
#[derive(Debug, Deserialize)]
struct GitVerseRelease {
    tag_name: String,
    #[allow(dead_code)]
    name: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
    assets: Option<Vec<GitVerseAsset>>,
}

/// A GitVerse asset.
#[derive(Debug, Deserialize)]
struct GitVerseAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// GitVerse API client for releases.
pub struct GitVerseClient {
    client: reqwest::Client,
    base_url: String,
}

impl GitVerseClient {
    /// Create a new GitVerse client.
    pub fn new() -> Self {
        let mut headers = HeaderMap::new();
        // C5/L3: real package version; graceful header build (no unwrap).
        let user_agent = format!("AppWatch-Rust/{}", env!("CARGO_PKG_VERSION"));
        if let Ok(ua) = reqwest::header::HeaderValue::from_str(&user_agent) {
            headers.insert(USER_AGENT, ua);
        }

        Self {
            client: reqwest::Client::builder()
                .default_headers(headers)
                .build()
                .expect("reqwest client build failed"),
            base_url: "https://gitee.com/api/v5".to_string(),
        }
    }

    /// Fetch releases for a GitVerse repo.
    pub async fn get_releases(
        &self,
        owner: &str,
        repo: &str,
    ) -> Result<Vec<ReleaseInfo>, GitVerseClientError> {
        // L8: percent-encode owner/repo (user-supplied) so a stray `/`, `..`
        // or space cannot alter the API path — same rule as the GitHub client.
        let url = format!(
            "{}/repos/{}/{}/releases",
            self.base_url,
            urlencoding::encode(owner),
            urlencoding::encode(repo)
        );

        let releases: Vec<GitVerseRelease> = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(GitVerseClientError::Http)?
            .json()
            .await
            .map_err(GitVerseClientError::Http)?;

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
                .map(|a| appwatch_core::models::ReleaseAsset {
                    name: a.name,
                    download_url: a.browser_download_url,
                    size: a.size,
                    digest_sha256: None,
                })
                .collect();

            result.push(ReleaseInfo {
                tag_name: r.tag_name,
                is_prerelease: false,
                published_at,
                assets,
                body: r.body,
            });
        }

        Ok(result)
    }
}

/// GitVerse source provider — implements `UpdateSourceProvider`.
pub struct GitVerseSourceProvider;

impl GitVerseSourceProvider {
    pub fn new() -> Self {
        Self
    }
}

impl UpdateSourceProvider for GitVerseSourceProvider {
    fn source_type(&self) -> UpdateSourceType {
        UpdateSourceType::GitVerse
    }

    fn check<'b>(
        &self,
        app: &'b TrackedApp,
        _config: Option<&'b AppConfig>,
    ) -> Pin<Box<dyn Future<Output = SourceCheckResult> + Send + 'b>> {
        Box::pin(async move {
            let client = GitVerseClient::new();

            let releases = match client.get_releases(&app.repo_owner, &app.repo_name).await {
                Ok(r) => r,
                Err(e) => {
                    return SourceCheckResult {
                        releases: Vec::new(),
                        strategy: app.strategy,
                        source_type: UpdateSourceType::GitVerse,
                        error: Some(e.to_string()),
                    };
                }
            };

            SourceCheckResult {
                releases,
                strategy: app.strategy,
                source_type: UpdateSourceType::GitVerse,
                error: None,
            }
        })
    }
}

impl Default for GitVerseClient {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for GitVerseSourceProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_source_type_is_gitverse() {
        let provider = GitVerseSourceProvider;
        assert_eq!(provider.source_type(), UpdateSourceType::GitVerse);
    }

    #[test]
    fn new_creates_provider() {
        let _provider = GitVerseSourceProvider::new();
    }
}
