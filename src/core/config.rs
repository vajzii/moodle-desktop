//! Domain configuration entities persisted locally by [`crate::core::StorageRepository`].

use std::path::PathBuf;

use directories::UserDirs;
use serde::{Deserialize, Serialize};

/// Persisted Moodle account credentials (token-based; raw passwords are never stored).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedAccount {
    pub id: String,
    pub site_url: String,
    pub site_name: String,
    pub username: String,
    pub fullname: String,
    pub user_id: i64,
    pub token: String,
    pub private_token: Option<String>,
    pub user_picture_url: String,
    pub last_used_at: i64,
    pub is_active: bool,
}

/// Recently visited Moodle environment shown under "Last Used" on the launch screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentSite {
    pub site_url: String,
    pub site_name: String,
    pub last_used_at: i64,
}

fn default_true() -> bool {
    true
}

/// Update release track selectable in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ReleaseChannel {
    /// Stable tagged releases (`vX.Y.Z`) published intentionally.
    #[default]
    Official,
    /// Rolling pre-release builds updated automatically after every commit to `main`.
    Nightly,
}

impl ReleaseChannel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Official => "Official (Stable)",
            Self::Nightly => "Nightly (Every Commit)",
        }
    }
}

/// User-configurable application preferences.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub dark_mode: bool,
    pub notifications_enabled: bool,
    pub message_notifications_enabled: bool,
    pub deadline_reminders_enabled: bool,
    pub poll_interval_secs: u64,
    pub close_to_tray: bool,
    pub download_dir: String,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub start_on_login: bool,
    #[serde(default)]
    pub update_channel: ReleaseChannel,
}

impl Default for AppSettings {
    fn default() -> Self {
        let download_dir = UserDirs::new()
            .and_then(|u| u.download_dir().map(|d| d.join("MoodleDesktop")))
            .unwrap_or_else(|| PathBuf::from("MoodleDownloads"))
            .to_string_lossy()
            .to_string();

        Self {
            dark_mode: false,
            notifications_enabled: true,
            message_notifications_enabled: true,
            deadline_reminders_enabled: true,
            poll_interval_secs: 45,
            close_to_tray: true,
            download_dir,
            auto_check_updates: true,
            start_on_login: false,
            update_channel: if env!("MOODLE_BUILD_CHANNEL") == "nightly" {
                ReleaseChannel::Nightly
            } else {
                ReleaseChannel::Official
            },
        }
    }
}
