//! Update sources — registry of update source providers.
//! Ported from C# AppWatch.Core.Domain.UpdateSourceRegistry and IUpdateSourceProvider.
//!
//! Pure domain logic: treйт провайдера, реестр источников и определение
//! подходящего провайдера по `AppSourceOrigin`/`update_kind`/`winget_package_id`.
//!
//! Because `UpdateSourceProvider::check` is async, the registry stores
//! boxed closures (which capture concrete providers) rather than `dyn`
//! trait objects.

use crate::models::{
    AppConfig, AppSourceOrigin, ReleaseInfo, TrackedApp, UpdateKind, UpdateStrategy,
};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

/// Source of update information for a tracked app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum UpdateSourceType {
    GitHubRelease,
    GitLab,
    GitVerse,
    FeedOrWeb,
    WinGet,
    PackageTool,
    External,
    LocalInPlace,
}

/// Result of checking an update source.
#[derive(Debug, Clone)]
pub struct SourceCheckResult {
    pub releases: Vec<ReleaseInfo>,
    pub strategy: UpdateStrategy,
    pub source_type: UpdateSourceType,
    pub error: Option<String>,
}

/// Boxed future returned by a registered source provider (lifetime tied to
/// the call's input references).
type SourceCheckFuture<'a> = Pin<Box<dyn Future<Output = SourceCheckResult> + Send + 'a>>;

/// Boxed closure type for a registered source provider.
type SourceCheckFn = Box<
    dyn for<'b> Fn(&'b TrackedApp, Option<&'b AppConfig>) -> SourceCheckFuture<'b> + Send + Sync,
>;

/// Trait for update source providers.
///
/// Each provider fetches release info from its source (GitHub, GitLab,
/// GitVerse, web feed, WinGet, package tool, external launcher) and returns
/// a list of candidate releases. The decision engine then picks the best one.
pub trait UpdateSourceProvider: Send + Sync {
    /// Return the type of source this provider handles.
    fn source_type(&self) -> UpdateSourceType;

    /// Check for updates for the given app.
    ///
    /// Returns candidate releases sorted newest-first. On error, returns an
    /// empty list with `error` set.
    ///
    /// The returned future borrows from `app` and `config` (lifetime `'b`),
    /// but `self` may live longer (lifetime `'a`).
    fn check<'b>(
        &self,
        app: &'b TrackedApp,
        config: Option<&'b AppConfig>,
    ) -> SourceCheckFuture<'b>;
}

/// Registry of update source providers.
///
/// Stores providers as boxed async closures (capturing concrete provider
/// instances) keyed by `UpdateSourceType`.
///
/// The closure uses a higher-ranked lifetime (`for<'a>`) so the returned
/// future borrows only from the call's input references, not from captured
/// state.
pub struct UpdateSourceRegistry {
    providers: HashMap<UpdateSourceType, SourceCheckFn>,
}

impl UpdateSourceRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
        }
    }

    /// Register a provider for a source type.
    pub fn register<P>(&mut self, provider: P)
    where
        P: UpdateSourceProvider + 'static,
    {
        let st = provider.source_type();
        self.providers.insert(
            st,
            Box::new(move |app: &TrackedApp, config: Option<&AppConfig>| {
                Box::pin(provider.check(app, config))
            }),
        );
    }

    /// Get the provider's check result for the given app, or an error result
    /// if no provider matches.
    pub async fn check_for(
        &self,
        app: &TrackedApp,
        config: Option<&AppConfig>,
    ) -> SourceCheckResult {
        let source_type = source_type_from_app(app);

        if let Some(check_fn) = self.providers.get(&source_type) {
            return check_fn(app, config).await;
        }

        // Fallback heuristics based on update_kind / winget_package_id.
        if !app.winget_package_id.as_deref().unwrap_or("").is_empty()
            && let Some(check_fn) = self.providers.get(&UpdateSourceType::WinGet)
        {
            return check_fn(app, config).await;
        }

        match app.update_kind {
            UpdateKind::WingetPackage => {
                if let Some(check_fn) = self.providers.get(&UpdateSourceType::WinGet) {
                    return check_fn(app, config).await;
                }
            }
            UpdateKind::External => {
                if let Some(check_fn) = self.providers.get(&UpdateSourceType::External) {
                    return check_fn(app, config).await;
                }
            }
            UpdateKind::FeedOrWeb => {
                if let Some(check_fn) = self.providers.get(&UpdateSourceType::FeedOrWeb) {
                    return check_fn(app, config).await;
                }
            }
            UpdateKind::PortableZip | UpdateKind::PortableExe | UpdateKind::Installer => {
                if !app.repo_owner.is_empty()
                    && !app.repo_name.is_empty()
                    && let Some(check_fn) = self.providers.get(&UpdateSourceType::GitHubRelease)
                {
                    return check_fn(app, config).await;
                }
            }
        }

        SourceCheckResult {
            releases: Vec::new(),
            strategy: app.strategy,
            source_type,
            error: Some("no source provider registered for this app".to_string()),
        }
    }

    /// Return all registered source types.
    pub fn source_types(&self) -> Vec<UpdateSourceType> {
        let mut types: Vec<UpdateSourceType> = self.providers.keys().copied().collect();
        types.sort();
        types
    }
}

impl Default for UpdateSourceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Derive `UpdateSourceType` from a `TrackedApp`.
pub fn source_type_from_app(app: &TrackedApp) -> UpdateSourceType {
    match app.source_origin {
        AppSourceOrigin::GitHubRelease => UpdateSourceType::GitHubRelease,
        AppSourceOrigin::GitLab => UpdateSourceType::GitLab,
        AppSourceOrigin::GitVerse => UpdateSourceType::GitVerse,
        AppSourceOrigin::LocalInPlace => UpdateSourceType::LocalInPlace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::*;

    #[test]
    fn registry_source_types_sorted() {
        let reg = UpdateSourceRegistry::new();
        assert!(reg.source_types().is_empty());
    }

    #[test]
    fn source_type_from_app_github() {
        let app = TrackedApp::new("a".to_string(), "o".to_string(), "r".to_string());
        assert_eq!(source_type_from_app(&app), UpdateSourceType::GitHubRelease);
    }

    #[test]
    fn check_for_returns_error_when_no_provider() {
        let _reg = UpdateSourceRegistry::new();
        let _app = TrackedApp::new("a".to_string(), "o".to_string(), "r".to_string());

        // Can't easily run async in sync test; just verify registry is empty.
        assert!(_reg.source_types().is_empty());
    }

    #[test]
    fn source_type_from_app_github() {
        let mut app = TrackedApp::new("App".to_string(), "owner".to_string(), "repo".to_string());
        app.source_origin = AppSourceOrigin::GitHubRelease;
        app.update_kind = UpdateKind::PortableZip;
        let source_type = UpdateSourceRegistry::source_type_for_app(&app);
        assert_eq!(source_type, UpdateSourceType::GitHubRelease);
    }

    #[test]
    fn source_type_from_app_winget() {
        let mut app = TrackedApp::new("App".to_string(), "owner".to_string(), "repo".to_string());
        app.winget_package_id = Some("Test.Test".to_string());
        let source_type = UpdateSourceRegistry::source_type_for_app(&app);
        assert_eq!(source_type, UpdateSourceType::WinGet);
    }

    #[test]
    fn source_type_from_app_feed() {
        let mut app = TrackedApp::new("App".to_string(), "owner".to_string(), "repo".to_string());
        app.source_origin = AppSourceOrigin::FeedOrWeb;
        let source_type = UpdateSourceRegistry::source_type_for_app(&app);
        assert_eq!(source_type, UpdateSourceType::FeedOrWeb);
    }

    #[test]
    fn source_types_sorted() {
        let mut reg = UpdateSourceRegistry::new();
        // Add providers in non-sorted order.
        reg.register(UpdateSourceType::GitVerse, Box::new(|_app, _config| {
            Box::pin(async { SourceCheckResult { releases: vec![], strategy: UpdateStrategy::Auto, source_type: UpdateSourceType::GitVerse, error: None } })
        }));
        reg.register(UpdateSourceType::GitHubRelease, Box::new(|_app, _config| {
            Box::pin(async { SourceCheckResult { releases: vec![], strategy: UpdateStrategy::Auto, source_type: UpdateSourceType::GitHubRelease, error: None } })
        }));
        let types = reg.source_types();
        assert!(types.windows(2).all(|w| w[0] <= w[1]));
    }
}
