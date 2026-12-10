//! Core domain entities, persistence repository, HTML sanitization,
//! OS notification service, and system tray controller.

pub mod config;
pub mod html;
pub mod notifications;
pub mod storage;
pub mod tray;

pub use config::{AppSettings, RecentSite, SavedAccount};
pub use notifications::NotificationService;
pub use storage::StorageRepository;
pub use tray::{load_moodle_logo_color_image, SystemTrayController, TrayAction};
