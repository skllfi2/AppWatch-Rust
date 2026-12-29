//! UI views — Wave 4 implementation.

pub mod about;
pub mod app_details;
pub mod catalog;
pub mod dialogs;
pub mod history;
pub mod main;
pub mod onboarding;
pub mod package_tools;
pub mod palette;
pub mod settings;
pub mod tracked_apps;
pub mod updates;
pub mod winget;

pub use about::about_view;
pub use app_details::app_details_view;
pub use catalog::catalog_view;
pub use history::history_view;
pub use main::main_view;
pub use onboarding::onboarding_view;
pub use package_tools::package_tools_view;
pub use settings::settings_view;
pub use tracked_apps::tracked_apps_view;
pub use updates::updates_view;
pub use winget::winget_view;
