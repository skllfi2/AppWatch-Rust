//! FeedWebReleaseClient — fetches latest releases from RSS/Atom feeds or web pages.
//! Ported from C# AppWatch.Core.Domain.FeedWebReleaseClient.
//!
//! Supports:
//! - RSS 2.0 feeds (`<rss><channel><item>`)
//! - Atom feeds (`<feed><entry>`)
//! - HTML web page scraping with regex version extraction

use crate::models::{ReleaseAsset, ReleaseInfo};
use anyhow::{Context, Result};
use regex::Regex;

/// Default version matcher: matches v1.2.3, 2026.1, 4.5.6-beta, etc.
const DEFAULT_VERSION_REGEX: &str = r"(?:v|ver|version)?\s*(\d+(?:\.\d+)+(?:-[a-zA-Z0-9\.]+)?)";

/// Feed/web release client — fetches latest release info from feeds or web pages.
pub struct FeedWebReleaseClient {
    client: reqwest::Client,
}

impl FeedWebReleaseClient {
    /// Create a new feed/web release client.
    ///
    /// S6: every redirect hop is re-checked by [`crate::url_policy::is_safe_url`],
    /// so a feed that starts https cannot bounce the fetch to cleartext http or
    /// an internal address. S5: bounded timeouts so a slow/malicious feed cannot
    /// hang the background monitor.
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            // C5: real package version in the UA (was a stale hardcoded 2.0).
            .user_agent(format!(
                "AppWatch/{} (Windows NT 10.0; Win64; x64)",
                env!("CARGO_PKG_VERSION")
            ))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() > 10 {
                    attempt.error("too many redirects")
                } else if crate::url_policy::is_safe_url(attempt.url().as_str()) {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .connect_timeout(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .expect("failed to build HTTP client");

        Self { client }
    }

    /// Check a website URL or RSS/Atom feed URL to extract the latest release info.
    pub async fn get_latest_release(
        &self,
        url: &str,
        custom_regex: Option<&str>,
        download_url_template: Option<&str>,
    ) -> Result<Option<ReleaseInfo>> {
        if url.trim().is_empty() {
            return Ok(None);
        }
        // S6: gate the initial URL too (the redirect policy covers the hops).
        if !crate::url_policy::is_safe_url(url) {
            anyhow::bail!("feed URL must be https (plain http only on loopback): {url}");
        }

        let response = self
            .client
            .get(url)
            .send()
            .await
            .context("failed to fetch URL")?;

        // Extract headers before consuming response with error_for_status
        let media_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();

        let response = response.error_for_status()?;
        let content = response.text().await.context("failed to read response")?;

        // Try parsing as RSS/Atom feed first
        if content.trim_start().starts_with('<')
            && (media_type.to_lowercase().contains("xml")
                || media_type.to_lowercase().contains("atom")
                || content.to_lowercase().contains("<feed")
                || content.to_lowercase().contains("<rss"))
            && let Some(release) =
                Self::try_parse_feed(&content, custom_regex, download_url_template)?
        {
            return Ok(Some(release));
        }

        // Web scraping fallback
        Self::parse_html_page(&content, custom_regex, download_url_template, url)
    }

    /// Try to parse RSS/Atom feed content.
    fn try_parse_feed(
        xml: &str,
        custom_regex: Option<&str>,
        download_url_template: Option<&str>,
    ) -> Result<Option<ReleaseInfo>> {
        // Use simple XML parsing since we don't want to add heavy XML dependency
        // Look for Atom entries first
        if let Some(release) = Self::parse_atom_feed(xml, custom_regex, download_url_template)? {
            return Ok(Some(release));
        }

        // Then try RSS items
        if let Some(release) = Self::parse_rss_feed(xml, custom_regex, download_url_template)? {
            return Ok(Some(release));
        }

        Ok(None)
    }

    /// Parse Atom feed entries.
    fn parse_atom_feed(
        xml: &str,
        custom_regex: Option<&str>,
        download_url_template: Option<&str>,
    ) -> Result<Option<ReleaseInfo>> {
        let version_regex = Self::build_version_regex(custom_regex)?;

        // Simple regex-based Atom parsing
        let entry_pattern = Regex::new(r#"(?s)<entry[^>]*>(.*?)</entry>"#)?;

        for entry in entry_pattern.captures_iter(xml) {
            let entry_content = &entry[1];

            // Extract title
            let title = Self::extract_xml_tag(entry_content, "title").unwrap_or_default();
            let version = version_regex
                .captures(&title)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().to_string());

            if let Some(ver) = version {
                // Extract link
                let link =
                    Self::extract_xml_attribute(entry_content, "link", "href").unwrap_or_default();

                // Extract published/updated date
                let published = Self::extract_xml_tag(entry_content, "published")
                    .or_else(|| Self::extract_xml_tag(entry_content, "updated"))
                    .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());

                let published_at = chrono::DateTime::parse_from_rfc3339(&published)
                    .unwrap_or_else(|_| chrono::Utc::now().into())
                    .with_timezone(&chrono::Utc);

                // Extract content
                let body = Self::extract_xml_tag(entry_content, "content")
                    .unwrap_or_else(|| title.clone());

                let download_url = if let Some(template) = download_url_template {
                    template.replace("{version}", &ver)
                } else {
                    link
                };

                let tag_name = ver.clone();
                return Ok(Some(ReleaseInfo {
                    tag_name,
                    published_at,
                    is_prerelease: false,
                    body: Some(body),
                    assets: vec![ReleaseAsset {
                        name: std::path::Path::new(&download_url)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("download")
                            .to_string(),
                        download_url,
                        size: 0,
                        digest_sha256: None,
                    }],
                }));
            }
        }

        Ok(None)
    }

    /// Parse RSS 2.0 feed items.
    fn parse_rss_feed(
        xml: &str,
        custom_regex: Option<&str>,
        download_url_template: Option<&str>,
    ) -> Result<Option<ReleaseInfo>> {
        let version_regex = Self::build_version_regex(custom_regex)?;

        // Simple regex-based RSS parsing
        let item_pattern = Regex::new(r#"(?s)<item[^>]*>(.*?)</item>"#)?;

        for item in item_pattern.captures_iter(xml) {
            let item_content = &item[1];

            // Extract title
            let title = Self::extract_xml_tag(item_content, "title").unwrap_or_default();
            let version = version_regex
                .captures(&title)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().to_string());

            if let Some(ver) = version {
                // Extract link
                let link = Self::extract_xml_tag(item_content, "link").unwrap_or_default();

                // Extract pubDate
                let pub_date = Self::extract_xml_tag(item_content, "pubDate")
                    .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());

                let published_at = chrono::DateTime::parse_from_rfc3339(&pub_date)
                    .unwrap_or_else(|_| chrono::Utc::now().into())
                    .with_timezone(&chrono::Utc);

                // Extract description
                let body = Self::extract_xml_tag(item_content, "description")
                    .unwrap_or_else(|| title.clone());

                let download_url = if let Some(template) = download_url_template {
                    template.replace("{version}", &ver)
                } else {
                    link
                };

                let tag_name = ver.clone();
                return Ok(Some(ReleaseInfo {
                    tag_name,
                    published_at,
                    is_prerelease: false,
                    body: Some(body),
                    assets: vec![ReleaseAsset {
                        name: std::path::Path::new(&download_url)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("download")
                            .to_string(),
                        download_url,
                        size: 0,
                        digest_sha256: None,
                    }],
                }));
            }
        }

        Ok(None)
    }

    /// Parse HTML page for version pattern.
    fn parse_html_page(
        html: &str,
        custom_regex: Option<&str>,
        download_url_template: Option<&str>,
        page_url: &str,
    ) -> Result<Option<ReleaseInfo>> {
        let version_regex = Self::build_version_regex(custom_regex)?;

        if let Some(caps) = version_regex.captures(html) {
            let ver = caps
                .get(1)
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();

            let download_url = if let Some(template) = download_url_template {
                template.replace("{version}", &ver)
            } else {
                page_url.to_string()
            };

            let body_text = format!("Web page parsed version {}", ver);
            return Ok(Some(ReleaseInfo {
                tag_name: ver,
                published_at: chrono::Utc::now(),
                is_prerelease: false,
                body: Some(body_text),
                assets: vec![ReleaseAsset {
                    name: std::path::Path::new(&download_url)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("download")
                        .to_string(),
                    download_url,
                    size: 0,
                    digest_sha256: None,
                }],
            }));
        }

        Ok(None)
    }

    /// Build version regex from custom pattern or use default.
    fn build_version_regex(custom: Option<&str>) -> Result<Regex> {
        let pattern = custom.unwrap_or(DEFAULT_VERSION_REGEX);
        Regex::new(pattern).context("invalid regex pattern")
    }

    /// Extract simple XML tag content (e.g., `<title>value</title>` → `value`).
    fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
        let pattern = Regex::new(&format!(r"(?s)<{}[^>]*>(.*?)</{}>", tag, tag)).ok()?;
        pattern.captures(xml).map(|c| c[1].trim().to_string())
    }

    /// Extract XML attribute from tag (e.g., `<link href="value"/>` → `value`).
    fn extract_xml_attribute(xml: &str, tag: &str, attr: &str) -> Option<String> {
        let pattern = Regex::new(&format!(r#"<{}\s+[^>]*{}="([^"]*)"[^>]*/?>"#, tag, attr)).ok()?;
        pattern.captures(xml).map(|c| c[1].to_string())
    }
}

impl Default for FeedWebReleaseClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_xml_tag() {
        let xml = r#"<title>Version 1.2.3</title>"#;
        assert_eq!(
            FeedWebReleaseClient::extract_xml_tag(xml, "title"),
            Some("Version 1.2.3".to_string())
        );
    }

    #[test]
    fn test_extract_xml_attribute() {
        let xml = r#"<link href="https://example.com/download"/>"#;
        assert_eq!(
            FeedWebReleaseClient::extract_xml_attribute(xml, "link", "href"),
            Some("https://example.com/download".to_string())
        );
    }

    #[test]
    fn test_build_version_regex_default() {
        let regex = FeedWebReleaseClient::build_version_regex(None).unwrap();
        assert!(regex.is_match("v1.2.3"));
        assert!(regex.is_match("version 2026.1"));
        assert!(regex.is_match("4.5.6-beta"));
    }

    #[test]
    fn test_build_version_regex_custom() {
        let regex = FeedWebReleaseClient::build_version_regex(Some(r"rel-(\d+\.\d+)")).unwrap();
        assert!(regex.is_match("rel-1.2"));
        assert!(!regex.is_match("v1.2.3"));
    }

    #[tokio::test]
    async fn test_get_latest_release_empty_url() {
        let client = FeedWebReleaseClient::new();
        let result = client.get_latest_release("", None, None).await.unwrap();
        assert!(result.is_none());
    }
}
