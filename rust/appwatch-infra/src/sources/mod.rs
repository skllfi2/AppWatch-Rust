//! Source providers for update sources (GitLab, GitVerse, Feed/Web).
//! Each implements `appwatch_core::update_sources::UpdateSourceProvider`.

pub mod feed;
pub mod gitlab;
pub mod gitverse;
