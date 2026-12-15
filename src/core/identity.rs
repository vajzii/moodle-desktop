//! Encapsulated application identity and build-channel metadata value object.
//!
//! Centralizes the display name (`Moodle`), version, release track (`Official` vs `Nightly`),
//! and commit SHA so window titles, tray menus, OS notifications, CLI output, and UI headers
//! stay consistent from a single source of truth.

use crate::core::config::ReleaseChannel;

/// User-facing application display name.
pub const APP_NAME: &str = "Moodle";

/// Immutable value object describing the running build's identity and release track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppIdentity {
    name: &'static str,
    version: &'static str,
    channel: ReleaseChannel,
    commit_sha: &'static str,
}

impl AppIdentity {
    /// Constructs the identity of the currently compiled binary from build-time metadata.
    pub fn current() -> Self {
        let channel = if env!("MOODLE_BUILD_CHANNEL") == "nightly" {
            ReleaseChannel::Nightly
        } else {
            ReleaseChannel::Official
        };
        Self::new(env!("CARGO_PKG_VERSION"), channel, env!("MOODLE_BUILD_SHA"))
    }

    /// Pure constructor for explicit channel/version formatting and unit testing.
    pub const fn new(
        version: &'static str,
        channel: ReleaseChannel,
        commit_sha: &'static str,
    ) -> Self {
        Self {
            name: APP_NAME,
            version,
            channel,
            commit_sha,
        }
    }

    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub const fn version(&self) -> &'static str {
        self.version
    }

    pub const fn channel(&self) -> ReleaseChannel {
        self.channel
    }

    pub const fn is_nightly(&self) -> bool {
        matches!(self.channel, ReleaseChannel::Nightly)
    }

    pub const fn commit_sha(&self) -> &'static str {
        self.commit_sha
    }

    /// Window title bar text: `"Moodle"` for Official builds,
    /// or `"Moodle (nightly · <sha>)"` for Nightly builds.
    pub fn window_title(&self) -> String {
        if self.is_nightly() {
            format!("{} (nightly · {})", self.name, self.commit_sha)
        } else {
            self.name.to_string()
        }
    }

    /// Compact version label displayed in the sidebar footer and Settings header.
    pub fn version_badge(&self) -> String {
        if self.is_nightly() {
            format!("v{}-nightly ({})", self.version, self.commit_sha)
        } else {
            format!("v{} (Official)", self.version)
        }
    }

    /// Formatted `--version` CLI output.
    pub fn cli_version_line(&self) -> String {
        if self.is_nightly() {
            format!(
                "{} v{}-nightly ({}) (unofficial)",
                self.name, self.version, self.commit_sha
            )
        } else {
            format!(
                "{} v{} (Official) [commit: {}] (unofficial)",
                self.name, self.version, self.commit_sha
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_official_and_nightly_identity_formatting() {
        let official = AppIdentity::new("1.1.0", ReleaseChannel::Official, "f55eb80");
        assert_eq!(official.name(), "Moodle");
        assert!(!official.is_nightly());
        assert_eq!(official.window_title(), "Moodle");
        assert_eq!(official.version_badge(), "v1.1.0 (Official)");

        let nightly = AppIdentity::new("1.1.0", ReleaseChannel::Nightly, "f55eb80");
        assert_eq!(nightly.name(), "Moodle");
        assert!(nightly.is_nightly());
        assert_eq!(nightly.window_title(), "Moodle (nightly · f55eb80)");
        assert_eq!(nightly.version_badge(), "v1.1.0-nightly (f55eb80)");
    }
}
