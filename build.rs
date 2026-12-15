//! Build script embedding release channel metadata, commit SHA, and the Windows `.ico`
//! + VersionInfo resources on MSVC targets.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/moodle-icon.ico");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-env-changed=MOODLE_BUILD_CHANNEL");
    println!("cargo:rerun-if-env-changed=MOODLE_BUILD_SHA");

    let pkg_ver = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.0".into());

    let raw_channel = std::env::var("MOODLE_BUILD_CHANNEL")
        .unwrap_or_else(|_| "official".into())
        .trim()
        .to_ascii_lowercase();
    let channel = if raw_channel == "nightly" {
        "nightly"
    } else {
        "official"
    };

    let sha = std::env::var("MOODLE_BUILD_SHA")
        .ok()
        .map(|s| s.trim().chars().take(7).collect::<String>())
        .filter(|s| !s.is_empty())
        .or_else(detect_git_short_sha)
        .unwrap_or_else(|| "local".into());

    let display_label = if channel == "nightly" {
        format!("v{pkg_ver}-nightly ({sha})")
    } else {
        format!("v{pkg_ver} (Official)")
    };

    println!("cargo:rustc-env=MOODLE_BUILD_CHANNEL={channel}");
    println!("cargo:rustc-env=MOODLE_BUILD_SHA={sha}");
    println!("cargo:rustc-env=MOODLE_BUILD_VERSION_LABEL={display_label}");

    #[cfg(windows)]
    {
        // Embed native Windows icon & version resources when building with MSVC (which includes rc.exe).
        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        if target_env == "msvc" {
            let product_version = if channel == "nightly" {
                format!("{pkg_ver}-nightly+{sha}")
            } else {
                format!("{pkg_ver} (Official)")
            };
            let description = if channel == "nightly" {
                format!("Moodle Desktop (Unofficial Nightly Build {sha})")
            } else {
                "Moodle Desktop — Unofficial pure-Rust desktop client for Moodle".to_string()
            };

            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/moodle-icon.ico")
                .set("ProductName", "Moodle Desktop")
                .set("ProductVersion", &product_version)
                .set("FileDescription", &description)
                .set("LegalCopyright", "MIT License — Unofficial Community Project");
            if let Err(e) = res.compile() {
                println!("cargo:warning=Could not embed Windows icon resource: {e}");
            }
        }
    }
}

fn detect_git_short_sha() -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}
