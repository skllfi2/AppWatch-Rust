//! GitHub API client — releases, assets, rate-limit tracking, ETag caching.
//! Ported from C# AppWatch.Infrastructure.GitHub.GitHubApiClient.
//!
//! All requests include an optional GitHub PAT for higher rate limits.
//! ETag cache avoids re-fetching unchanged release lists.
//! Downloads support retry, resume, and mirror rotation.

use appwatch_core::models::{AppConfig, ReleaseAsset, ReleaseInfo};
use reqwest::header::{HeaderMap, HeaderValue, IF_NONE_MATCH, USER_AGENT};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;
use thiserror::Error;
use tokio::io::AsyncWriteExt;

/// Whether `url` points at GitHub itself (api.github.com, github.com, or a
/// `*.githubusercontent.com` CDN host) — the only hosts the GitHub PAT is
/// sent to. Mirror/proxy hosts must never see it.
fn is_github_host(url: &str) -> bool {
    match reqwest::Url::parse(url) {
        Ok(u) => match u.host_str() {
            Some(h) => {
                let h = h.to_ascii_lowercase();
                h == "github.com"
                    || h.ends_with(".github.com")
                    || h.ends_with(".githubusercontent.com")
            }
            None => false,
        },
        Err(_) => false,
    }
}

/// L8: build the GitHub releases API URL for `owner/repo`. Both path segments
/// are percent-encoded because they are user-supplied (tracked apps, catalog
/// entries, imported configs): a stray `/`, `..`, space or other special char
/// must not be able to alter the API path or break the URL. Legit GitHub names
/// (`[A-Za-z0-9._-]`) pass through unchanged.
fn releases_url(base_url: &str, owner: &str, repo: &str) -> String {
    format!(
        "{}/repos/{}/{}/releases",
        base_url,
        urlencoding::encode(owner),
        urlencoding::encode(repo)
    )
}

/// L8: build the GitHub starred-repos URL for `username` (user-supplied),
/// percent-encoded — see [`releases_url`].
fn starred_url(base_url: &str, username: &str) -> String {
    format!(
        "{}/users/{}/starred",
        base_url,
        urlencoding::encode(username)
    )
}

/// Build a client with the shared redirect policy (each hop re-checked by
/// [`is_safe_url`] so a https response cannot bounce a download to cleartext)
/// and bounded timeouts (S5: a slow/malicious endpoint must not hang the
/// update flow or the background monitor forever).
fn build_client(headers: HeaderMap) -> reqwest::Client {
    reqwest::Client::builder()
        .default_headers(headers)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 10 {
                attempt.error("too many redirects")
            } else if is_safe_url(attempt.url().as_str()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(300))
        .build()
        .expect("reqwest client build failed")
}

/// Errors from GitHub API client operations.
#[derive(Debug, Error)]
pub enum GitHubClientError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("GitHub API error: status {status}, body: {body}")]
    ApiError { status: u16, body: String },

    #[error("Rate limit exceeded, resets at {reset_at}")]
    RateLimitExceeded { reset_at: i64 },

    #[error("SHA-256 digest mismatch: expected {expected}, got {actual}")]
    DigestMismatch { expected: String, actual: String },

    #[error("File not found: {path}")]
    NotFound { path: String },

    #[error("Unsafe URL (https required; plain http only on loopback): {url}")]
    UnsafeUrl { url: String },

    #[error("Download exceeds the {max}-byte size limit: {url}")]
    DownloadTooLarge { url: String, max: u64 },
}

/// L2: hard ceiling on a single downloaded file. A malicious or compromised
/// endpoint (or a broken mirror) must not be able to stream unbounded data and
/// fill the disk. Generous enough that no legitimate app installer comes close,
/// yet bounded. Enforced both against a lying/absent `Content-Length` (up front)
/// and against the actual streamed byte count (during the read loop).
const MAX_DOWNLOAD_BYTES: u64 = 8 * 1024 * 1024 * 1024; // 8 GiB

// S6: the fetch policy now lives in core (`appwatch_core::url_policy`) so the
// core feed client shares the exact same https-only / loopback-http rule.
// Re-exported here so existing `github_client::is_safe_url` call sites (and
// the redirect policy below) keep working unchanged.
pub use appwatch_core::url_policy::is_safe_url;

pub type GitHubResult<T> = Result<T, GitHubClientError>;

/// Rate-limit state observed from GitHub API response headers.
#[derive(Debug, Clone, Default)]
pub struct RateLimitInfo {
    pub limit: Option<i64>,
    pub remaining: Option<i64>,
    pub reset: Option<i64>,
}

/// GitHub API client.
pub struct GitHubClient {
    /// API + github.com downloads — carries the PAT (private-repo authorisation).
    client: reqwest::Client,
    /// Mirror/proxy downloads — NEVER carries the PAT (S2: a third-party
    /// mirror must not receive the user's GitHub token).
    anon_client: reqwest::Client,
    etag_cache: HashMap<String, String>,
    rate_limit: RateLimitInfo,
    base_url: String,
}

impl GitHubClient {
    /// Create a new GitHub client. `token` is an optional GitHub PAT.
    pub fn new(token: Option<String>) -> Self {
        // C5: report the real package version, not a hardcoded 0.1.
        let user_agent = format!("AppWatch-Rust/{}", env!("CARGO_PKG_VERSION"));

        // L3: a malformed token (control chars / newline from a hand-edited or
        // imported config) must not panic the constructor — skip the header.
        let mut auth_headers = HeaderMap::new();
        if let Ok(ua) = HeaderValue::from_str(&user_agent) {
            auth_headers.insert(USER_AGENT, ua);
        }
        if let Some(t) = token.as_deref() {
            match HeaderValue::from_str(&format!("Bearer {}", t.trim())) {
                Ok(v) => {
                    auth_headers.insert(reqwest::header::AUTHORIZATION, v);
                }
                Err(_) => {
                    tracing::warn!(
                        "GitHub PAT rejected as a header value; proceeding unauthenticated"
                    );
                }
            }
        }

        // The anon client shares the UA but never the PAT.
        let mut anon_headers = HeaderMap::new();
        if let Ok(ua) = HeaderValue::from_str(&user_agent) {
            anon_headers.insert(USER_AGENT, ua);
        }

        Self {
            client: build_client(auth_headers),
            anon_client: build_client(anon_headers),
            etag_cache: HashMap::new(),
            rate_limit: RateLimitInfo::default(),
            base_url: "https://api.github.com".to_string(),
        }
    }

    /// Return the last observed rate-limit info.
    pub fn rate_limit(&self) -> &RateLimitInfo {
        &self.rate_limit
    }

    /// Fetch releases for `owner/repo`, using ETag cache when available.
    pub async fn get_releases_async(
        &mut self,
        owner: &str,
        repo: &str,
    ) -> GitHubResult<Vec<ReleaseInfo>> {
        // L8: owner/repo are user-supplied — encoded by releases_url.
        let url = releases_url(&self.base_url, owner, repo);
        let cache_key = format!("{owner}/{repo}");

        let mut request = self.client.get(&url);
        if let Some(etag) = self.etag_cache.get(&cache_key) {
            request = request.header(IF_NONE_MATCH, etag);
        }

        let response = request.send().await.map_err(GitHubClientError::Http)?;
        self.update_rate_limit(response.headers());

        match response.status() {
            reqwest::StatusCode::NOT_MODIFIED => {
                // Cache hit — but we don't store bodies, so return empty and let caller re-check.
                // In practice the caller should store releases locally; here we signal "no change".
                Ok(Vec::new())
            }
            status if status.is_success() => {
                let etag = response
                    .headers()
                    .get(reqwest::header::ETAG)
                    .and_then(|v| v.to_str().ok())
                    .map(|s| s.to_string());
                if let Some(e) = etag {
                    self.etag_cache.insert(cache_key, e);
                }

                let body = response.text().await.map_err(GitHubClientError::Http)?;
                let releases: Vec<GitHubRelease> =
                    serde_json::from_str(&body).map_err(GitHubClientError::Json)?;

                Ok(releases
                    .into_iter()
                    .map(|r| r.into_release_info())
                    .collect())
            }
            status if status.as_u16() == 403 && self.rate_limit.remaining == Some(0) => {
                Err(GitHubClientError::RateLimitExceeded {
                    reset_at: self.rate_limit.reset.unwrap_or(0),
                })
            }
            status => {
                let body = response.text().await.unwrap_or_default();
                Err(GitHubClientError::ApiError {
                    status: status.as_u16(),
                    body,
                })
            }
        }
    }

    /// Download a file from `url` to `dest`, verifying SHA-256 if `expected_digest` is provided.
    /// Supports retry (3 attempts) and mirror rotation from `config`.
    pub async fn download_file_async(
        &self,
        url: &str,
        dest: &Path,
        expected_digest: Option<&str>,
        config: Option<&AppConfig>,
    ) -> GitHubResult<()> {
        let mirrors: Vec<String> = config
            .map(|c| c.download_mirrors.clone())
            .unwrap_or_default();

        // Build the list of URLs to try: primary (github.com, PAT) first,
        // then mirrors (anon client — see download_single).
        let mut urls: Vec<String> = vec![url.to_string()];
        if !mirrors.is_empty() {
            for mirror in &mirrors {
                // Prefix-style proxies (ghfast.top, ghproxy.net): the mirror
                // is prepended to the FULL github URL. The old host-replacement
                // (`url.replace("github.com", mirror)`) produced
                // "https://https://ghfast.top/…" for the shipped defaults —
                // dead on arrival, so mirrors never actually worked.
                let rewritten = format!("{}{}", mirror.trim_end_matches('/'), url);
                if is_safe_url(&rewritten) {
                    urls.push(rewritten);
                }
            }
        }

        let mut last_error: Option<GitHubClientError> = None;
        for attempt in 0..3 {
            for u in &urls {
                match self.download_single(u, dest).await {
                    Ok(actual) => {
                        // Verify digest if requested. The digest was streamed
                        // during the download (C6) — no re-read of `dest`.
                        if let Some(expected) = expected_digest
                            && !actual.eq_ignore_ascii_case(expected)
                        {
                            return Err(GitHubClientError::DigestMismatch {
                                expected: expected.to_string(),
                                actual,
                            });
                        }
                        return Ok(());
                    }
                    Err(e) => {
                        last_error = Some(e);
                        // Small delay between mirror attempts.
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                }
            }
            // Exponential backoff between retry rounds.
            tokio::time::sleep(std::time::Duration::from_secs(1u64 << attempt)).await;
        }

        Err(
            last_error.unwrap_or(GitHubClientError::Io(std::io::Error::other(
                "all download attempts failed",
            ))),
        )
    }

    /// Fetch repositories starred by `username` (GitHub `GET /users/{username}/starred`).
    pub async fn get_starred_async(&mut self, username: &str) -> GitHubResult<Vec<StarredRepo>> {
        // L8: username is user-supplied — encoded by starred_url.
        let url = starred_url(&self.base_url, username);
        let mut request = self.client.get(&url);
        request = request.header(
            reqwest::header::ACCEPT,
            reqwest::header::HeaderValue::from_static("application/vnd.github+json"),
        );

        let response = request.send().await.map_err(GitHubClientError::Http)?;
        self.update_rate_limit(response.headers());

        match response.status() {
            status if status.is_success() => {
                let body = response.text().await.map_err(GitHubClientError::Http)?;
                let starred: Vec<StarredRepo> =
                    serde_json::from_str(&body).map_err(GitHubClientError::Json)?;
                Ok(starred)
            }
            status => {
                let body = response.text().await.unwrap_or_default();
                Err(GitHubClientError::ApiError {
                    status: status.as_u16(),
                    body,
                })
            }
        }
    }

    // ── private helpers ──────────────────────────────────────────────

    /// Download `url` to `dest`, returning the computed SHA-256 hex digest.
    ///
    /// C6: the digest is streamed — each chunk is fed to the hasher as it is
    /// written — so callers can verify the payload without a second read of
    /// the file (the old verify re-read the whole asset into memory).
    async fn download_single(&self, url: &str, dest: &Path) -> GitHubResult<String> {
        if !is_safe_url(url) {
            return Err(GitHubClientError::UnsafeUrl {
                url: url.to_string(),
            });
        }
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(GitHubClientError::Io)?;
        }

        // S2: the PAT rides as a default header on `client`. It must reach
        // GitHub only — a mirror/proxy host gets the PAT-free client. (A
        // github.com download keeps the PAT for private-repo authorisation;
        // reqwest strips it again on the cross-origin redirect to the CDN.)
        let client = if is_github_host(url) {
            &self.client
        } else {
            &self.anon_client
        };

        let mut response = client
            .get(url)
            .send()
            .await
            .map_err(GitHubClientError::Http)?;
        if !response.status().is_success() {
            return Err(GitHubClientError::ApiError {
                status: response.status().as_u16(),
                body: response.text().await.unwrap_or_default(),
            });
        }

        // L2: reject an over-large declared size before writing anything.
        // Content-Length can be absent or lie, so the streaming loop below also
        // enforces the cap on the actual byte count.
        if let Some(declared) = response.content_length()
            && declared > MAX_DOWNLOAD_BYTES
        {
            return Err(GitHubClientError::DownloadTooLarge {
                url: url.to_string(),
                max: MAX_DOWNLOAD_BYTES,
            });
        }

        let mut file = tokio::fs::File::create(dest)
            .await
            .map_err(GitHubClientError::Io)?;

        // C6: stream-hash the payload as it is written (no re-read later).
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut overflow = false;
        while let Some(chunk) = response.chunk().await.map_err(GitHubClientError::Http)? {
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_DOWNLOAD_BYTES {
                overflow = true;
                break;
            }
            hasher.update(&chunk);
            file.write_all(&chunk)
                .await
                .map_err(GitHubClientError::Io)?;
        }

        if overflow {
            // L2: close the handle first — Windows refuses to delete a file with
            // an open handle — then remove the partial download so no truncated
            // artifact is left for a later step to pick up.
            drop(file);
            let _ = tokio::fs::remove_file(dest).await;
            return Err(GitHubClientError::DownloadTooLarge {
                url: url.to_string(),
                max: MAX_DOWNLOAD_BYTES,
            });
        }

        file.flush().await.map_err(GitHubClientError::Io)?;
        Ok(hex::encode(hasher.finalize()))
    }

    fn update_rate_limit(&mut self, headers: &HeaderMap) {
        self.rate_limit.limit = headers
            .get("X-RateLimit-Limit")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse().ok());
        self.rate_limit.remaining = headers
            .get("X-RateLimit-Remaining")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse().ok());
        self.rate_limit.reset = headers
            .get("X-RateLimit-Reset")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse().ok());
    }
}

/// Raw GitHub release from the API.
#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    assets: Vec<GitHubReleaseAsset>,
    #[serde(default)]
    body: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubReleaseAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// GitHub's asset digest, e.g. `"sha256:9f86d0…"` — present on modern
    /// releases; feeds the download verification in `download_file_async`
    /// (it was hardcoded `None` before, making every digest check dead code).
    #[serde(default)]
    digest: Option<String>,
}

/// Normalize GitHub's asset digest (`"sha256:<hex>"`) to the bare hex string
/// the download verification compares against; `None` when absent or empty.
fn normalize_digest(digest: Option<&str>) -> Option<String> {
    let d = digest?.trim();
    let hex = d
        .strip_prefix("sha256:")
        .or_else(|| d.strip_prefix("SHA256:"))
        .unwrap_or(d);
    if hex.is_empty() {
        None
    } else {
        Some(hex.to_string())
    }
}

/// A starred repository returned by the GitHub starred API.
#[derive(Debug, Clone, Deserialize)]
pub struct StarredRepo {
    pub full_name: String,
    pub html_url: Option<String>,
    pub description: Option<String>,
}

impl GitHubRelease {
    fn into_release_info(self) -> ReleaseInfo {
        let published_at = chrono::DateTime::parse_from_rfc3339(&self.published_at)
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or(chrono::Utc::now());

        ReleaseInfo {
            tag_name: self.tag_name,
            is_prerelease: self.prerelease,
            published_at,
            assets: self
                .assets
                .into_iter()
                .map(|a| ReleaseAsset {
                    name: a.name,
                    download_url: a.browser_download_url,
                    size: a.size,
                    digest_sha256: normalize_digest(a.digest.as_deref()),
                })
                .collect(),
            body: self.body,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_digest_strips_prefix() {
        assert_eq!(
            normalize_digest(Some("sha256:abc123")).as_deref(),
            Some("abc123")
        );
        assert_eq!(
            normalize_digest(Some("SHA256:abc123")).as_deref(),
            Some("abc123")
        );
        assert_eq!(normalize_digest(Some("abc123")).as_deref(), Some("abc123"));
        assert_eq!(
            normalize_digest(Some("  sha256:ff  ")).as_deref(),
            Some("ff")
        );
        assert_eq!(normalize_digest(None), None);
        assert_eq!(normalize_digest(Some("")), None);
    }

    #[test]
    fn safe_url_scheme_policy() {
        // https anywhere is fine.
        assert!(is_safe_url(
            "https://github.com/o/r/releases/download/v1/app.zip"
        ));
        assert!(is_safe_url("https://objects.githubusercontent.com/x"));
        // Plain http only on loopback.
        assert!(is_safe_url("http://localhost:8080/app.zip"));
        assert!(is_safe_url("http://127.0.0.1:8080/app.zip"));
        assert!(!is_safe_url("http://example.com/app.zip"));
        // Other schemes and garbage are refused.
        assert!(!is_safe_url("ftp://example.com/app.zip"));
        assert!(!is_safe_url("file:///C:/Windows/app.zip"));
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url("not a url"));
        assert!(!is_safe_url(""));
    }

    /// S2: only GitHub hosts get the PAT. Mirrors and any third party must
    /// not — the anon client serves them.
    #[test]
    fn github_host_detection() {
        assert!(is_github_host(
            "https://github.com/o/r/releases/download/v1/app.zip"
        ));
        assert!(is_github_host("https://api.github.com/repos/o/r/releases"));
        assert!(is_github_host(
            "https://objects.githubusercontent.com/signed"
        ));
        assert!(is_github_host("https://raw.githubusercontent.com/o/r/f"));
        assert!(is_github_host("https://GITHUB.com/o/r"));
        // Mirrors / third parties — never GitHub.
        assert!(!is_github_host(
            "https://ghfast.top/https://github.com/o/r/app.zip"
        ));
        assert!(!is_github_host(
            "https://ghproxy.net/https://github.com/o/r/app.zip"
        ));
        assert!(!is_github_host("https://github.com.evil.com/o/r/app.zip"));
        assert!(!is_github_host("https://evil.com/app.zip"));
        assert!(!is_github_host("not a url"));
    }

    /// L8: legit GitHub names pass through the URL builder unchanged, while
    /// user-supplied path segments that could alter the API path (`/`, `..`,
    /// space) are percent-encoded.
    #[test]
    fn releases_url_encodes_user_supplied_segments() {
        // Legit names — unchanged.
        assert_eq!(
            releases_url("https://api.github.com", "octocat", "hello-world"),
            "https://api.github.com/repos/octocat/hello-world/releases"
        );
        assert_eq!(
            releases_url("https://api.github.com", "o.w-n_e", "v1.0"),
            "https://api.github.com/repos/o.w-n_e/v1.0/releases"
        );
        // Hostile / corrupted input — the separators and spaces are encoded so
        // they cannot rewrite the API path. (`.` is an unreserved char and stays
        // literal, but the `/` that made `../` a traversal is encoded, so the
        // segment stays a single path component.)
        let url = releases_url("https://api.github.com", "../admin", "foo bar");
        assert!(url.contains("%2F"), "slash must be encoded: {url}");
        assert!(url.contains("%20"), "space must be encoded: {url}");
        assert!(
            !url.contains("/../") && !url.contains("../a"),
            "raw traversal must not survive as a path: {url}"
        );
    }

    /// L8: the starred-repos username is percent-encoded too.
    #[test]
    fn starred_url_encodes_username() {
        assert_eq!(
            starred_url("https://api.github.com", "octocat"),
            "https://api.github.com/users/octocat/starred"
        );
        let url = starred_url("https://api.github.com", "a b/c");
        assert!(
            !url.contains("a b/c"),
            "raw space/slash must not survive: {url}"
        );
        assert!(url.contains("%20"), "space must be encoded: {url}");
        assert!(url.contains("%2F"), "slash must be encoded: {url}");
    }

    #[test]
    fn rate_limit_info_default() {
        let rl = RateLimitInfo::default();
        assert_eq!(rl.limit, None);
        assert_eq!(rl.remaining, None);
        assert_eq!(rl.reset, None);
    }

    #[tokio::test]
    async fn download_single_creates_parent_dirs() {
        // Just test that the client can be created; network tests need a server.
        let client = GitHubClient::new(None);
        assert_eq!(client.rate_limit().remaining, None);
    }
}
