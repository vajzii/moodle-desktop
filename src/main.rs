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

fn main() -> eframe::Result<()> {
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

    let start_minimized = std::env::args().any(|a| a == "--minimized" || a == "-m");

    let icon_size = 64u32;
    let icon = egui::IconData {
        rgba: generate_moodle_icon_rgba(icon_size),
        width: icon_size,
        height: icon_size,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Moodle Desktop")
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([860.0, 580.0])
            .with_visible(!start_minimized)
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };

    eframe::run_native(
        "Moodle Desktop",
        options,
        Box::new(move |cc| Ok(Box::new(MoodleDesktopApp::new(cc, rt)))),
    )
}
