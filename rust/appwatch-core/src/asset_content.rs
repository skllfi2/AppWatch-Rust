//! AssetContent — classifies a release asset by content.
//! Ported from C# AppWatch.Core.Domain.AssetContent.

/// Returns true if the asset name indicates an archive (needs extraction).
pub fn is_archive(asset_name: &str) -> bool {
    let lower = asset_name.to_lowercase();
    [".zip", ".7z", ".tar.gz"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// Returns true if the asset name indicates a single executable (copy as-is).
pub fn is_single_executable(asset_name: &str) -> bool {
    let lower = asset_name.to_lowercase();
    [".exe", ".msi"].iter().any(|ext| lower.ends_with(ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_is_archive() {
        assert!(is_archive("app-x64.zip"));
        assert!(is_archive("app-v1.0.zip"));
    }

    #[test]
    fn seven_zip_is_archive() {
        assert!(is_archive("app-x64.7z"));
    }

    #[test]
    fn tar_gz_is_archive() {
        assert!(is_archive("app-x64.tar.gz"));
    }

    #[test]
    fn exe_is_single_executable() {
        assert!(is_single_executable("app.exe"));
        assert!(is_single_executable("setup.exe"));
    }

    #[test]
    fn msi_is_single_executable() {
        assert!(is_single_executable("app.msi"));
    }

    #[test]
    fn txt_is_neither() {
        assert!(!is_archive("readme.txt"));
        assert!(!is_single_executable("readme.txt"));
    }

    #[test]
    fn case_insensitive() {
        assert!(is_archive("APP.ZIP"));
        assert!(is_single_executable("APP.EXE"));
    }
}
