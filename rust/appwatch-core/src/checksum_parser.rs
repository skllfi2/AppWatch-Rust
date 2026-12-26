//! ChecksumParser — parses SHA-256 checksums from companion assets or release notes.
//! Ported from C# AppWatch.Core.Domain.ChecksumParser.

use std::collections::HashMap;

/// Parse checksum file content and extract mapping from fileName -> sha256.
pub fn parse_checksum_file(content: &str) -> HashMap<String, String> {
    let mut result: HashMap<String, String> = HashMap::new();
    if content.trim().is_empty() {
        return result;
    }

    let _sha256_regex = regex_sha256();

    let lines: Vec<&str> = content
        .split(['\r', '\n'])
        .filter(|l| !l.is_empty())
        .collect();

    // If entire content is just a single 64-char hash
    if lines.len() == 1 {
        let single = lines[0].trim();
        if single.len() == 64 && is_hex_hash(single) {
            result.insert("*".to_string(), single.to_lowercase());
            return result;
        }
    }

    for raw_line in &lines {
        let line = raw_line.trim();
        if line.len() < 64 || line.starts_with('#') {
            continue;
        }

        // 1. BSD style: SHA256 (filename) = hash
        if line.to_lowercase().starts_with("sha256")
            && let Some(eq_idx) = line.find('=')
            && eq_idx > 0
        {
            let left = line[..eq_idx].trim();
            let hash_part = line[eq_idx + 1..].trim();
            if let Some(hash_match) = find_sha256_in_string(hash_part) {
                let open_paren = left.find('(');
                let close_paren = left.rfind(')');
                if let (Some(op), Some(cp)) = (open_paren, close_paren)
                    && cp > op
                {
                    let fn_part = &left[op + 1..cp].trim();
                    let file_name = std::path::Path::new(fn_part)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    result.insert(file_name, hash_match.to_lowercase());
                    continue;
                }
            }
        }

        // 2. Standard GNU: <hash> [* ]<filename>
        if let Some(hash_match) = find_sha256_in_string(line) {
            let hash = hash_match.to_lowercase();
            let hash_start = line.find(hash_match).unwrap_or(0);

            // Check if hash is at start of line (possibly with whitespace)
            if hash_start == 0 || line[..hash_start].trim().is_empty() {
                let rest = line[hash_start + hash_match.len()..].trim_start();
                let rest = rest.strip_prefix('*').unwrap_or(rest);
                let rest = rest.trim();
                let file_name = std::path::Path::new(rest)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                if !file_name.is_empty() {
                    result.insert(file_name, hash);
                    continue;
                }
            }

            // 3. Reverse: <filename>[: ] <hash>
            let hash_end = hash_start + hash_match.len();
            if hash_end == line.len() || line[hash_end..].trim().is_empty() {
                let left = line[..hash_start].trim().trim_end_matches(':').trim();
                let file_name = std::path::Path::new(left)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                if !file_name.is_empty() {
                    result.insert(file_name, hash);
                    continue;
                }
            }
        }
    }

    result
}

/// Search the release body for a SHA-256 hash associated with the target asset name.
pub fn find_checksum_in_release_body(body: Option<&str>, asset_name: &str) -> Option<String> {
    let body = body?;
    if body.trim().is_empty() || asset_name.trim().is_empty() {
        return None;
    }

    let clean_target = {
        let lossy = std::path::Path::new(asset_name)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        lossy.trim().to_string()
    };

    for line in body.lines() {
        let line = line.trim();
        if line
            .to_lowercase()
            .contains(clean_target.to_lowercase().as_str())
            && let Some(hash) = find_sha256_in_string(line)
        {
            return Some(hash.to_lowercase());
        }
    }

    None
}

/// Check if an asset name is a checksum asset.
pub fn is_checksum_asset(asset_name: &str) -> bool {
    let fn_lower = std::path::Path::new(asset_name)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();

    fn_lower.ends_with(".sha256")
        || fn_lower.ends_with(".sha256sum")
        || fn_lower.ends_with(".sha256.txt")
        || fn_lower == "checksums.txt"
        || fn_lower == "sha256sums"
        || fn_lower == "sha256sums.txt"
        || fn_lower == "shasums256.txt"
        || fn_lower == "hashes.txt"
}

/// Find the best companion checksum asset for target_asset_name.
pub fn find_companion_checksum_asset<'a>(
    assets: &'a [crate::models::ReleaseAsset],
    target_asset_name: &str,
) -> Option<&'a crate::models::ReleaseAsset> {
    if assets.is_empty() || target_asset_name.trim().is_empty() {
        return None;
    }

    let clean_target = std::path::Path::new(target_asset_name)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();

    // 1. Direct companion: {asset}.sha256, {asset}.sha256sum, {asset}.sha256.txt
    for ext in [".sha256", ".sha256sum", ".sha256.txt"] {
        let expected = format!("{clean_target}{ext}");
        if let Some(found) = assets.iter().find(|a| a.name == expected) {
            return Some(found);
        }
    }

    // 2. Collective checksum files
    let collective_names = [
        "sha256sums",
        "sha256sums.txt",
        "checksums.txt",
        "shasums256.txt",
        "hashes.txt",
    ];
    for col in &collective_names {
        if let Some(found) = assets.iter().find(|a| {
            std::path::Path::new(&a.name)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                == col.to_lowercase()
        }) {
            return Some(found);
        }
    }

    // 3. Any asset ending with .sha256 / .sha256sum
    assets.iter().find(|a| is_checksum_asset(&a.name))
}

fn find_sha256_in_string(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if is_hex_byte(bytes[i]) {
            let mut j = i;
            while j < bytes.len() && is_hex_byte(bytes[j]) {
                j += 1;
            }
            if j - i == 64 {
                return Some(&s[i..j]);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

fn is_hex_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(is_hex_byte)
}

fn is_hex_byte(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

fn regex_sha256() -> &'static str {
    r"\b[a-fA-F0-9]{64}\b"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_single_hash() {
        let result =
            parse_checksum_file("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(
            result.get("*").map(|s| s.as_str()),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
    }

    #[test]
    fn parse_gnu_format() {
        let content = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  app.zip";
        let result = parse_checksum_file(content);
        assert_eq!(
            result.get("app.zip").map(|s| s.as_str()),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
    }

    #[test]
    fn parse_bsd_format() {
        let content =
            "SHA256 (app.zip) = e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let result = parse_checksum_file(content);
        assert_eq!(
            result.get("app.zip").map(|s| s.as_str()),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
    }

    #[test]
    fn find_checksum_in_release_body() {
        let body = "## Assets\n- app.zip: e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let result = super::find_checksum_in_release_body(Some(body), "app.zip");
        assert_eq!(
            result,
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string())
        );
    }

    #[test]
    fn is_checksum_asset() {
        assert!(super::is_checksum_asset("app.zip.sha256"));
        assert!(super::is_checksum_asset("checksums.txt"));
        assert!(super::is_checksum_asset("SHA256SUMS"));
        assert!(!super::is_checksum_asset("app.zip"));
    }

    #[test]
    fn find_companion_checksum_asset_direct() {
        let assets = vec![
            crate::models::ReleaseAsset {
                name: "app.zip".to_string(),
                download_url: "https://example.com/app.zip".to_string(),
                size: 100,
                digest_sha256: None,
            },
            crate::models::ReleaseAsset {
                name: "app.zip.sha256".to_string(),
                download_url: "https://example.com/app.zip.sha256".to_string(),
                size: 64,
                digest_sha256: None,
            },
        ];
        let result = find_companion_checksum_asset(&assets, "app.zip");
        assert!(result.is_some());
        assert_eq!(result.unwrap().name, "app.zip.sha256");
    }
}
