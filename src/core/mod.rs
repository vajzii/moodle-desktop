//! Core domain entities, persistence repository, HTML sanitization,
//! OS notification service, system tray controller, autostart, quiz parser, and updater.

pub mod autostart;
pub mod config;
pub mod html;
pub mod notifications;
pub mod quiz_parser;
pub mod storage;
pub mod tray;
pub mod updater;

pub use config::{AppSettings, RecentSite, ReleaseChannel, SavedAccount};
pub use notifications::NotificationService;
pub use storage::StorageRepository;
pub use tray::{load_moodle_logo_color_image, SystemTrayController, TrayAction};
pub use updater::{
    UpdateCheckResult, UpdateRelease, UpdateService, UpdateStatus, BUILD_CHANNEL, BUILD_SHA,
    BUILD_VERSION_LABEL,
};
