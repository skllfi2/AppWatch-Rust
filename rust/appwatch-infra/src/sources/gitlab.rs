//! GitLab release source provider.
//! Fetches releases from GitLab API: /api/v4/projects/{encoded_project}/releases.

use appwatch_core::models::{AppConfig, ReleaseInfo, TrackedApp};
use appwatch_core::update_sources::{SourceCheckResult, UpdateSourceProvider, UpdateSourceType};
use reqwest::header::{HeaderMap, USER_AGENT};
use serde::Deserialize;
use std::future::Future;
use std::pin::Pin;
use thiserror::Error;

/// Errors from GitLab API client operations.
#[derive(Debug, Error)]
pub enum GitLabClientError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// A GitLab release (tag) from the API.
#[derive(Debug, Deserialize)]
struct GitLabRelease {
    tag_name: String,
    #[allow(dead_code)]
    name: Option<String>,
    description: Option<String>,
    released_at: Option<String>,
    assets: Option<Vec<GitLabAssetLink>>,
}

/// A GitLab asset link.
#[derive(Debug, Deserialize)]
struct GitLabAssetLink {
    name: String,
    url: String,
}

/// GitLab API client for releases.
pub struct GitLabClient {
    client: reqwest::Client,
    base_url: String,
}

impl GitLabClient {
    /// Create a new GitLab client.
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
            base_url: "https://gitlab.com/api/v4".to_string(),
        }
    }

    /// Fetch releases for a GitLab project.
    pub async fn get_releases(
        &self,
        owner: &str,
        repo: &str,
    ) -> Result<Vec<ReleaseInfo>, GitLabClientError> {
        // URL-encode the project path (owner/repo -> owner%2Frepo)
        let project = format!("{owner}/{repo}");
        let encoded_project = urlencoding::encode(&project);
        let url = format!("{}/projects/{}/releases", self.base_url, encoded_project);

        let releases: Vec<GitLabRelease> = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(GitLabClientError::Http)?
            .json()
            .await
            .map_err(GitLabClientError::Http)?;

        let mut result = Vec::new();
        for r in releases {
            let published_at = r
                .released_at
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
                    download_url: a.url,
                    size: 0,
                    digest_sha256: None,
                })
                .collect();

            result.push(ReleaseInfo {
                tag_name: r.tag_name,
                is_prerelease: false, // GitLab API doesn't always expose this
                published_at,
                assets,
                body: r.description,
            });
        }

        Ok(result)
    }
}

/// GitLab source provider — implements `UpdateSourceProvider`.
pub struct GitLabSourceProvider;

impl GitLabSourceProvider {
    pub fn new() -> Self {
        Self
    }
}

impl UpdateSourceProvider for GitLabSourceProvider {
    fn source_type(&self) -> UpdateSourceType {
        UpdateSourceType::GitLab
    }

    fn check<'b>(
        &self,
        app: &'b TrackedApp,
        _config: Option<&'b AppConfig>,
    ) -> Pin<Box<dyn Future<Output = SourceCheckResult> + Send + 'b>> {
        Box::pin(async move {
            let client = GitLabClient::new();

            let releases = match client.get_releases(&app.repo_owner, &app.repo_name).await {
                Ok(r) => r,
                Err(e) => {
                    return SourceCheckResult {
                        releases: Vec::new(),
                        strategy: app.strategy,
                        source_type: UpdateSourceType::GitLab,
                        error: Some(e.to_string()),
                    };
                }
            };

            SourceCheckResult {
                releases,
                strategy: app.strategy,
                source_type: UpdateSourceType::GitLab,
                error: None,
            }
        })
    }
}

impl Default for GitLabClient {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for GitLabSourceProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_source_type_is_gitlab() {
        let provider = GitLabSourceProvider;
        assert_eq!(provider.source_type(), UpdateSourceType::GitLab);
    }

    #[test]
    fn new_creates_provider() {
        let _provider = GitLabSourceProvider::new();
    }
}
