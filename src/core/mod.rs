//! Core domain entities, persistence repository, HTML sanitization,
//! OS notification service, system tray controller, autostart, quiz parser, identity, and updater.

pub mod autostart;
pub mod config;
pub mod html;
pub mod identity;
pub mod notifications;
pub mod quiz_parser;
pub mod storage;
pub mod tray;
pub mod updater;

pub use config::{AppSettings, RecentSite, ReleaseChannel, SavedAccount};
pub use identity::AppIdentity;
pub use notifications::NotificationService;
pub use storage::StorageRepository;
pub use tray::{
    load_moodle_logo_color_image, register_main_window_handle, restore_main_window_native,
    SystemTrayController, TrayAction,
};
pub use updater::{UpdateRelease, UpdateService, UpdateStatus};
