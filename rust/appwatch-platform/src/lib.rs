//! AppWatch platform-specific code — Windows registry, tray, notifications, elevation, etc.

pub mod autostart;
mod com;
pub mod dialog_service;
pub mod elevation;
pub mod hidpi;
pub mod icons;
pub mod launcher;
pub mod native_bridge;
pub mod notifications;
pub mod process;
pub mod shortcuts;
pub mod single_instance;
pub mod sound;
pub mod system_scanner;
pub mod theme;
pub mod tray;
pub mod trust;

pub use notifications::NotificationService;
pub use system_scanner::{InstalledApp, SystemScanner};
pub use tray::TrayService;
