//! Moodle Desktop — Pure-Rust desktop client for Moodle.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app;
mod core;
mod ui;

use std::sync::Arc;

use eframe::egui;
use tracing_subscriber::EnvFilter;

use crate::app::MoodleDesktopApp;
use crate::core::tray::generate_moodle_icon_rgba;
use crate::core::{AppIdentity, UpdateService};

fn main() -> eframe::Result<()> {
    UpdateService::cleanup_previous_backup();
    let identity = AppIdentity::current();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{}", identity.cli_version_line());
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "{} (Unofficial pure-Rust desktop client for Moodle)\n\n\
             Usage: moodle-desktop [OPTIONS]\n\n\
             Options:\n  \
               -m, --minimized   Start hidden in the system tray\n  \
                   --demo        Start with offline placeholder data (no account needed)\n  \
               -V, --version     Print version and exit\n  \
               -h, --help        Print this help message and exit",
            identity.window_title()
        );
        return Ok(());
    }

    let capture_demo_dir = args
        .windows(2)
        .find(|w| w[0] == "--capture-demo")
        .map(|w| std::path::PathBuf::from(&w[1]));
    let demo_mode = capture_demo_dir.is_some() || args.iter().any(|a| a == "--demo");

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Failed to start Tokio runtime"),
    );

    let start_minimized = args.iter().any(|a| a == "--minimized" || a == "-m");

    let icon_size = 64u32;
    let icon = egui::IconData {
        rgba: generate_moodle_icon_rgba(icon_size),
        width: icon_size,
        height: icon_size,
    };

    let window_title = identity.window_title();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(window_title.clone())
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([860.0, 580.0])
            .with_visible(!start_minimized)
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };

    eframe::run_native(
        &window_title,
        options,
        Box::new(move |cc| {
            Ok(Box::new(MoodleDesktopApp::new_with_options(
                cc,
                rt,
                demo_mode,
                capture_demo_dir,
            )))
        }),
    )
}
