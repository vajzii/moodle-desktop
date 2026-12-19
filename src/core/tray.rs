//! System tray controller and embedded Moodle brand icon decoder.

use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering};

use anyhow::Result;
use image::imageops::FilterType;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::core::AppIdentity;

pub const MOODLE_ICON_BYTES: &[u8] = include_bytes!("../../assets/moodle-icon.jpg");

#[cfg(target_os = "windows")]
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

#[cfg(target_os = "windows")]
#[link(name = "user32")]
unsafe extern "system" {
    fn ShowWindow(hwnd: isize, cmd_show: i32) -> i32;
    fn IsIconic(hwnd: isize) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn BringWindowToTop(hwnd: isize) -> i32;
    fn SetWindowPos(
        hwnd: isize,
        hwnd_insert_after: isize,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
}

/// Registers the native root window handle so tray clicks, tray menu actions, and OS toast clicks
/// can restore a hidden/minimized window immediately on Windows (where hidden `SW_HIDE` windows
/// stop receiving `WM_PAINT` and therefore never wake `eframe::App::update` via `request_repaint`).
pub fn register_main_window_handle(hwnd: isize) {
    #[cfg(target_os = "windows")]
    {
        MAIN_HWND.store(hwnd, Ordering::SeqCst);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = hwnd;
    }
}

/// Immediately restores, un-minimizes, and brings the main window to the foreground on Windows,
/// bypassing the `WM_PAINT` stall on hidden `SW_HIDE` windows.
pub fn restore_main_window_native() {
    #[cfg(target_os = "windows")]
    {
        let hwnd = MAIN_HWND.load(Ordering::SeqCst);
        if hwnd != 0 {
            const SW_SHOW: i32 = 5;
            const SW_RESTORE: i32 = 9;
            const HWND_TOPMOST: isize = -1;
            const HWND_NOTOPMOST: isize = -2;
            const SWP_NOMOVE: u32 = 0x0002;
            const SWP_NOSIZE: u32 = 0x0001;
            const SWP_SHOWWINDOW: u32 = 0x0040;
            unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_SHOW);
                }
                // Brief topmost pulse guarantees Z-order lift above other windows even when
                // foreground lock prevents SetForegroundWindow alone from raising it.
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                );
                SetWindowPos(
                    hwnd,
                    HWND_NOTOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                );
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowWindow,
    CheckNow,
    Quit,
}

/// Manages the native OS system tray icon, tooltip, and context menu actions.
pub struct SystemTrayController {
    tray: TrayIcon,
    open_id: MenuId,
    check_id: MenuId,
    quit_id: MenuId,
    status_item: MenuItem,
}

impl SystemTrayController {
    pub fn new() -> Result<Self> {
        let identity = AppIdentity::current();
        let title = identity.window_title();
        let menu = Menu::new();
        let status_item = MenuItem::new(&title, false, None);
        let open_item = MenuItem::new(format!("Open {}", identity.name()), true, None);
        let check_item = MenuItem::new("Check Notifications Now", true, None);
        let quit_item = MenuItem::new(format!("Quit {}", identity.name()), true, None);

        let open_id = open_item.id().clone();
        let check_id = check_item.id().clone();
        let quit_id = quit_item.id().clone();

        menu.append(&status_item)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&open_item)?;
        menu.append(&check_item)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&quit_item)?;

        let rgba = generate_moodle_icon_rgba(32);
        let icon = Icon::from_rgba(rgba, 32, 32)?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(&title)
            .with_icon(icon)
            .build()?;

        Ok(Self {
            tray,
            open_id,
            check_id,
            quit_id,
            status_item,
        })
    }

    /// Spawns a lightweight background watcher that wakes/restores the native window immediately
    /// when a tray action arrives — critical on Windows when the window is hidden (`SW_HIDE`) and
    /// therefore not receiving `WM_PAINT` / `eframe::App::update` ticks.
    pub fn start_event_pump(
        &self,
        ctx: egui::Context,
        tx: std::sync::mpsc::Sender<TrayAction>,
    ) {
        let open_id = self.open_id.clone();
        let check_id = self.check_id.clone();
        let quit_id = self.quit_id.clone();

        std::thread::spawn(move || {
            let menu_rx = MenuEvent::receiver();
            let icon_rx = TrayIconEvent::receiver();
            loop {
                let mut woke = false;

                while let Ok(event) = menu_rx.try_recv() {
                    if event.id == open_id {
                        restore_main_window_native();
                        let _ = tx.send(TrayAction::ShowWindow);
                        woke = true;
                    } else if event.id == check_id {
                        let _ = tx.send(TrayAction::CheckNow);
                        woke = true;
                    } else if event.id == quit_id {
                        // Unhide first so eframe receives the redraw & processes ViewportCommand::Close
                        restore_main_window_native();
                        let _ = tx.send(TrayAction::Quit);
                        woke = true;
                    }
                }

                while let Ok(event) = icon_rx.try_recv() {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } | TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    ) {
                        restore_main_window_native();
                        let _ = tx.send(TrayAction::ShowWindow);
                        woke = true;
                    }
                }

                if woke {
                    ctx.request_repaint();
                }

                std::thread::sleep(std::time::Duration::from_millis(60));
            }
        });
    }

    pub fn update_status(&self, site_name: Option<&str>, unread_total: i64) {
        let title = AppIdentity::current().window_title();
        let text = match site_name {
            Some(site) if unread_total > 0 => format!("{site} · {unread_total} unread"),
            Some(site) => format!("{site} · Up to date"),
            None => format!("{title} · Not signed in"),
        };
        self.status_item.set_text(text.clone());
        let _ = self.tray.set_tooltip(Some(text));
    }
}

/// Decodes the embedded Moodle icon, resizes via Lanczos3, and applies anti-aliased rounded corners.
pub fn generate_moodle_icon_rgba(size: u32) -> Vec<u8> {
    if let Ok(img) = image::load_from_memory(MOODLE_ICON_BYTES) {
        let mut rgba = img
            .resize_exact(size, size, FilterType::Lanczos3)
            .to_rgba8()
            .into_raw();
        apply_rounded_corners(&mut rgba, size, size as f32 * 0.20);
        return rgba;
    }

    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for px in rgba.chunks_exact_mut(4) {
        px[0] = 249;
        px[1] = 128;
        px[2] = 18;
        px[3] = 255;
    }
    apply_rounded_corners(&mut rgba, size, size as f32 * 0.20);
    rgba
}

/// Saves the rounded Moodle icon as a PNG file (used by Windows Toast Notifications).
pub fn write_icon_png(path: &Path, size: u32) -> Result<()> {
    let rgba = generate_moodle_icon_rgba(size);
    let img = image::RgbaImage::from_raw(size, size, rgba)
        .ok_or_else(|| anyhow::anyhow!("Invalid RGBA buffer"))?;
    img.save(path)?;
    Ok(())
}

/// Loads the embedded Moodle icon as an `egui::ColorImage` for in-app brand rendering.
pub fn load_moodle_logo_color_image(size: u32) -> egui::ColorImage {
    let rgba = generate_moodle_icon_rgba(size);
    egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], &rgba)
}

fn apply_rounded_corners(rgba: &mut [u8], size: u32, radius: f32) {
    let s = size as f32;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let qx = (fx - s * 0.5).abs() - (s * 0.5 - radius);
            let qy = (fy - s * 0.5).abs() - (s * 0.5 - radius);
            let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;

            let idx = ((y * size + x) * 4) as usize;
            if dist > 0.5 {
                rgba[idx + 3] = 0;
            } else if dist > -0.5 {
                let alpha = (0.5 - dist).clamp(0.0, 1.0);
                rgba[idx + 3] = (rgba[idx + 3] as f32 * alpha) as u8;
            }
        }
    }
}
