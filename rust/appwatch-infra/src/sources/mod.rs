//! Source providers for update sources (GitLab, GitVerse).
//! Each implements `appwatch_core::update_sources::UpdateSourceProvider`.
//!
//! The Feed/Web provider was removed: the engine's FeedOrWeb path uses the
//! live `appwatch_core::feed_web_client::FeedWebReleaseClient` — the ported
//! duplicate had no callers.

pub mod gitlab;
pub mod gitverse;
