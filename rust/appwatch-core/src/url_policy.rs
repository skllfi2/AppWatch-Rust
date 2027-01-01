//! URL fetch policy — the single source of truth for "is this URL safe to
//! fetch" shared by every network client (GitHub API/downloads, RSS/Atom/web
//! feeds, remote catalog documents).
//!
//! Lives in core so both the infra clients and the core feed client can use
//! it without an infra dependency.

/// True when `url` is safe to fetch: **https only**, plus plain http on
/// loopback hosts (explicit local mirrors and test fixtures). Applied to the
/// initial URL of every fetch AND to each redirect hop, so a malicious or
/// compromised feed cannot downgrade a payload fetch to cleartext or bounce
/// through an internal address.
pub fn is_safe_url(url: &str) -> bool {
    match reqwest::Url::parse(url) {
        Ok(u) => match u.scheme() {
            "https" => true,
            "http" => matches!(
                u.host_str(),
                Some("localhost") | Some("127.0.0.1") | Some("::1") | Some("[::1]")
            ),
            _ => false,
        },
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_anywhere_is_safe() {
        assert!(is_safe_url(
            "https://github.com/o/r/releases/download/v1/app.zip"
        ));
        assert!(is_safe_url("https://objects.githubusercontent.com/x"));
        assert!(is_safe_url("https://example.com/feed"));
    }

    #[test]
    fn plain_http_only_on_loopback() {
        assert!(is_safe_url("http://localhost:8080/app.zip"));
        assert!(is_safe_url("http://127.0.0.1:8080/app.zip"));
        assert!(is_safe_url("http://[::1]:8080/app.zip"));
        assert!(!is_safe_url("http://example.com/app.zip"));
        assert!(!is_safe_url("http://169.254.169.254/latest/meta-data"));
    }

    #[test]
    fn other_schemes_and_garbage_refused() {
        assert!(!is_safe_url("ftp://example.com/app.zip"));
        assert!(!is_safe_url("file:///C:/Windows/app.zip"));
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url("not a url"));
        assert!(!is_safe_url(""));
    }
}
