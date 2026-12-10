//! Cross-platform launch-on-login manager (Windows Registry, macOS LaunchAgent, Linux XDG autostart).

use std::path::Path;

use anyhow::{Context, Result};

/// Manages automatic minimized startup when the user signs into their desktop session.
pub struct AutostartManager;

impl AutostartManager {
    /// Applies the requested autostart preference for the current user across Windows, macOS, and Linux.
    pub fn set_enabled(enabled: bool) -> Result<()> {
        let exe = std::env::current_exe().context("Could not determine Moodle Desktop binary path")?;
        Self::set_enabled_for_exe(enabled, &exe)
    }

    /// Queries whether per-user autostart is currently configured on this machine.
    pub fn is_enabled() -> bool {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            std::process::Command::new("reg")
                .args([
                    "query",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "MoodleDesktop",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }
        #[cfg(target_os = "macos")]
        {
            macos_plist_path().map(|p| p.exists()).unwrap_or(false)
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            linux_autostart_path().map(|p| p.exists()).unwrap_or(false)
        }
    }

    fn set_enabled_for_exe(enabled: bool, exe: &Path) -> Result<()> {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
            if enabled {
                let value = format!("\"{}\" --minimized", exe.display());
                let status = std::process::Command::new("reg")
                    .args(["add", key, "/v", "MoodleDesktop", "/t", "REG_SZ", "/d", &value, "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()
                    .context("Failed to invoke reg.exe")?;
                if !status.success() {
                    anyhow::bail!("Registry update failed with status {status}");
                }
            } else {
                let _ = std::process::Command::new("reg")
                    .args(["delete", key, "/v", "MoodleDesktop", "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            }
            Ok(())
        }

        #[cfg(target_os = "macos")]
        {
            let plist_path = macos_plist_path()
                .ok_or_else(|| anyhow::anyhow!("Could not resolve ~/Library/LaunchAgents"))?;
            if enabled {
                if let Some(parent) = plist_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let content = render_macos_launch_agent_plist(exe);
                std::fs::write(&plist_path, content)?;
            } else if plist_path.exists() {
                std::fs::remove_file(&plist_path)?;
            }
            Ok(())
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let desktop_path = linux_autostart_path()
                .ok_or_else(|| anyhow::anyhow!("Could not resolve XDG autostart directory"))?;
            if enabled {
                if let Some(parent) = desktop_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let content = render_linux_autostart_desktop(exe);
                std::fs::write(&desktop_path, content)?;
            } else if desktop_path.exists() {
                std::fs::remove_file(&desktop_path)?;
            }
            Ok(())
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> Option<std::path::PathBuf> {
    directories::BaseDirs::new()
        .map(|b| b.home_dir().join("Library/LaunchAgents/org.moodledesktop.app.plist"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_autostart_path() -> Option<std::path::PathBuf> {
    directories::BaseDirs::new()
        .map(|b| b.config_dir().join("autostart/moodle-desktop.desktop"))
}

#[allow(dead_code)]
pub fn render_macos_launch_agent_plist(exe: &Path) -> String {
    let escaped = exe
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>org.moodledesktop.app</string>
    <key>ProgramArguments</key>
    <array>
        <string>{escaped}</string>
        <string>--minimized</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#
    )
}

#[allow(dead_code)]
pub fn render_linux_autostart_desktop(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Moodle Desktop\n\
         Comment=Unofficial pure-Rust desktop client for Moodle\n\
         Exec=\"{}\" --minimized\n\
         Icon=moodle-desktop\n\
         Terminal=false\n\
         Categories=Education;Network;\n\
         X-GNOME-Autostart-enabled=true\n",
        exe.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_autostart_descriptors() {
        let plist = render_macos_launch_agent_plist(Path::new("/Applications/Moodle Desktop.app/Contents/MacOS/moodle-desktop"));
        assert!(plist.contains("org.moodledesktop.app"));
        assert!(plist.contains("--minimized"));

        let desktop = render_linux_autostart_desktop(Path::new("/usr/bin/moodle-desktop"));
        assert!(desktop.contains("Exec=\"/usr/bin/moodle-desktop\" --minimized"));
        assert!(desktop.contains("X-GNOME-Autostart-enabled=true"));
    }
}
