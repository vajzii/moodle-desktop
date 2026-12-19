//! Main application controller coordinating views, async Moodle API tasks,
//! local storage, desktop notifications, and the system tray.

pub mod demo;
pub mod events;
pub mod sidebar;
pub mod state;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use egui::{Color32, RichText};
use tracing::{error, info, warn};

use crate::api::{CourseSection, MoodleClient};
use crate::core::autostart::AutostartManager;
use crate::core::notifications::{MoodleActivityLink, NotificationTarget};
use crate::core::{
    load_moodle_logo_color_image, AppIdentity, AppSettings, NotificationService, RecentSite,
    SavedAccount, StorageRepository, SystemTrayController, TrayAction, UpdateRelease,
    UpdateService, UpdateStatus,
};
use crate::ui::calendar::{render_calendar_view, CalendarAction, CalendarViewState};
use crate::ui::courses::{
    render_courses_view, ActivityDetailData, CourseDetailTab, CourseFilter, CoursesAction,
    CoursesViewState,
};
use crate::ui::home::{render_home, HomeAction, TimelineFilter};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::image_viewer::{
    decode_image_bytes, render_image_viewer, ImageViewerAction, ImageViewerContent,
    ImageViewerState,
};
use crate::ui::messages_view::{render_messages_view, MessagesAction, MessagesViewState};
use crate::ui::more_view::{render_more_view, MoreAction};
use crate::ui::notifications_view::{
    render_notifications_view, NotificationsAction, NotificationsViewState,
};
use crate::ui::quiz_view::{
    ActiveQuizSession, QuizOverviewData, QuizReviewSession, QuizRunnerAction,
};
use crate::ui::site_selector::{render_site_selector, SiteSelectorAction, SiteSelectorState};
use crate::ui::theme::{
    apply_moodle_theme, configure_fonts, take_pending_image_preview, truncate_ellipsis,
    ImagePreviewRequest, ImagePreviewSource, MoodlePalette, MOODLE_GREEN, MOODLE_ORANGE,
    MOODLE_RED,
};

use self::events::AppEvent;
use self::sidebar::{NavTab, SidebarAction, SidebarView};
use self::state::WorkspaceState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppScreen {
    SiteSelector,
    Workspace,
}

struct ToastBanner {
    text: String,
    is_error: bool,
    expires_at: Instant,
}

struct DemoCaptureState {
    out_dir: PathBuf,
    scene_idx: usize,
    settle_frames: u8,
    awaiting_screenshot: bool,
}

const DEMO_CAPTURE_SCENES: &[&str] = &[
    "01_dashboard.png",
    "02_courses.png",
    "03_course_detail.png",
    "04_grades.png",
    "05_calendar.png",
    "06_messages_dark.png",
    "07_dashboard_dark.png",
    "08_assignment_rich.png",
];

/// Top-level `eframe::App` coordinator for Moodle Desktop.
pub struct MoodleDesktopApp {
    rt: Arc<tokio::runtime::Runtime>,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
    storage: StorageRepository,
    notifications: NotificationService,
    tray: Option<SystemTrayController>,
    tray_rx: Receiver<TrayAction>,
    logo_texture: egui::TextureHandle,
    settings: AppSettings,

    screen: AppScreen,
    active_tab: NavTab,
    allow_quit: bool,

    // Accounts & Moodle client
    recent_sites: Vec<RecentSite>,
    saved_accounts: Vec<SavedAccount>,
    active_account: Option<SavedAccount>,
    client: Option<MoodleClient>,
    workspace: WorkspaceState,

    // Sub-view UI states
    site_selector_state: SiteSelectorState,
    timeline_filter: TimelineFilter,
    courses_state: CoursesViewState,
    calendar_state: CalendarViewState,
    notifications_state: NotificationsViewState,
    messages_state: MessagesViewState,

    // Background sync & feedback flags
    is_syncing: bool,
    loading_course: bool,
    loading_notifications: bool,
    loading_messages: bool,
    has_done_initial_poll: bool,
    last_poll_at: Instant,
    toast: Option<ToastBanner>,
    update_status: UpdateStatus,
    update_banner_dismissed: bool,
    pending_activity: Option<MoodleActivityLink>,
    image_viewer: Option<ImageViewerState>,
    next_image_request_id: u64,
    demo_mode: bool,
    demo_capture: Option<DemoCaptureState>,
}

impl MoodleDesktopApp {
    /// Initializes fonts, storage, Windows AUMID notifications, system tray, and background ticker.
    #[allow(dead_code)]
    pub fn new(cc: &eframe::CreationContext<'_>, rt: Arc<tokio::runtime::Runtime>) -> Self {
        Self::new_with_options(cc, rt, false, None)
    }

    /// Initializes the app, optionally in offline `--demo` mode or automated demo screenshot capture.
    pub fn new_with_options(
        cc: &eframe::CreationContext<'_>,
        rt: Arc<tokio::runtime::Runtime>,
        demo_mode: bool,
        capture_demo_dir: Option<PathBuf>,
    ) -> Self {
        configure_fonts(&cc.egui_ctx);

        // Capture the native root HWND on Windows so tray clicks / "Open Moodle Desktop"
        // can restore the window immediately even while hidden (SW_HIDE suppresses WM_PAINT).
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(wh) = cc.window_handle() {
                if let RawWindowHandle::Win32(h) = wh.as_raw() {
                    crate::core::register_main_window_handle(h.hwnd.get());
                }
            }
        }

        let (tx, rx) = mpsc::channel();
        let storage = if demo_mode {
            StorageRepository::open_ephemeral().expect("Failed to open demo storage")
        } else {
            StorageRepository::open().expect("Failed to open local storage")
        };
        let notifications =
            NotificationService::new(storage.data_dir(), tx.clone(), cc.egui_ctx.clone());
        let settings = if demo_mode {
            AppSettings {
                dark_mode: false,
                close_to_tray: false,
                auto_check_updates: false,
                ..AppSettings::default()
            }
        } else {
            let mut s = storage.load_settings();
            s.start_on_login = AutostartManager::is_enabled();
            s
        };
        let recent_sites = if demo_mode {
            Vec::new()
        } else {
            storage.list_recent_sites().unwrap_or_default()
        };
        let saved_accounts = if demo_mode {
            Vec::new()
        } else {
            storage.list_accounts().unwrap_or_default()
        };
        let active_account = if demo_mode {
            None
        } else {
            storage.get_active_account().unwrap_or(None)
        };

        let (tray_tx, tray_rx) = mpsc::channel();
        let tray = if capture_demo_dir.is_some() {
            None
        } else {
            match SystemTrayController::new() {
                Ok(t) => {
                    t.start_event_pump(cc.egui_ctx.clone(), tray_tx);
                    Some(t)
                }
                Err(e) => {
                    warn!("System tray unavailable: {e}");
                    None
                }
            }
        };

        let logo_img = load_moodle_logo_color_image(128);
        let logo_texture =
            cc.egui_ctx
                .load_texture("moodle_brand_logo", logo_img, egui::TextureOptions::LINEAR);

        // Lightweight background wakeup ticker so tray actions and polling stay responsive while minimized.
        let repaint_ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(700));
            repaint_ctx.request_repaint();
        });

        let demo_capture = capture_demo_dir.map(|out_dir| {
            let _ = std::fs::create_dir_all(&out_dir);
            DemoCaptureState {
                out_dir,
                scene_idx: 0,
                settle_frames: 0,
                awaiting_screenshot: false,
            }
        });

        let mut app = Self {
            rt,
            tx,
            rx,
            storage,
            notifications,
            tray,
            tray_rx,
            logo_texture,
            settings,
            screen: if demo_mode || active_account.is_some() {
                AppScreen::Workspace
            } else {
                AppScreen::SiteSelector
            },
            active_tab: NavTab::Home,
            allow_quit: demo_mode,
            recent_sites,
            saved_accounts,
            active_account: None,
            client: None,
            workspace: WorkspaceState::default(),
            site_selector_state: SiteSelectorState::default(),
            timeline_filter: TimelineFilter::Next30Days,
            courses_state: CoursesViewState::default(),
            calendar_state: CalendarViewState::default(),
            notifications_state: NotificationsViewState::default(),
            messages_state: MessagesViewState::default(),
            is_syncing: false,
            loading_course: false,
            loading_notifications: false,
            loading_messages: false,
            has_done_initial_poll: false,
            last_poll_at: Instant::now(),
            toast: None,
            update_status: UpdateStatus::Idle,
            update_banner_dismissed: demo_mode,
            pending_activity: None,
            image_viewer: None,
            next_image_request_id: 1,
            demo_mode,
            demo_capture,
        };

        if demo_mode {
            let (demo_acc, demo_ws) = demo::build_demo_session();
            app.saved_accounts = vec![demo_acc.clone()];
            app.active_account = Some(demo_acc);
            app.workspace = demo_ws;
            app.messages_state.selected_conversation_id = Some(demo::DEMO_PRIMARY_CONVERSATION_ID);
            app.settings.dark_mode = false;
        } else {
            if let Some(acc) = active_account {
                app.activate_account(acc, &cc.egui_ctx);
            }

            if app.settings.auto_check_updates {
                app.check_for_updates(&cc.egui_ctx, false);
            }
        }

        app
    }

    fn apply_demo_scene(&mut self, scene_idx: usize) {
        match scene_idx {
            0 => {
                self.settings.dark_mode = false;
                self.active_tab = NavTab::Home;
            }
            1 => {
                self.settings.dark_mode = false;
                self.active_tab = NavTab::Courses;
                self.courses_state.selected_course_id = None;
            }
            2 => {
                self.settings.dark_mode = false;
                self.active_tab = NavTab::Courses;
                self.courses_state.selected_course_id = Some(demo::DEMO_PRIMARY_COURSE_ID);
                self.courses_state.detail_tab = Some(CourseDetailTab::Course);
            }
            3 => {
                self.settings.dark_mode = false;
                self.active_tab = NavTab::Courses;
                self.courses_state.selected_course_id = Some(demo::DEMO_PRIMARY_COURSE_ID);
                self.courses_state.detail_tab = Some(CourseDetailTab::Grades);
            }
            4 => {
                self.settings.dark_mode = false;
                self.active_tab = NavTab::Calendar;
            }
            5 => {
                self.settings.dark_mode = true;
                self.active_tab = NavTab::Messages;
                self.messages_state.selected_conversation_id =
                    Some(demo::DEMO_PRIMARY_CONVERSATION_ID);
            }
            6 => {
                self.settings.dark_mode = true;
                self.active_tab = NavTab::Home;
            }
            7 => {
                self.settings.dark_mode = false;
                self.active_tab = NavTab::Courses;
                self.courses_state.selected_course_id = Some(demo::DEMO_PRIMARY_COURSE_ID);
                self.courses_state.detail_tab = Some(CourseDetailTab::Assignments);
                self.courses_state.selected_assignment_id = Some(401);
            }
            _ => {}
        }
    }

    fn step_demo_capture(&mut self, ctx: &egui::Context) {
        let Some(mut cap) = self.demo_capture.take() else {
            return;
        };

        // Check if a screenshot event arrived from the previous frame.
        if cap.awaiting_screenshot {
            let maybe_img = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = maybe_img {
                if let Some(filename) = DEMO_CAPTURE_SCENES.get(cap.scene_idx) {
                    let out_path = cap.out_dir.join(filename);
                    let w = img.width() as u32;
                    let h = img.height() as u32;
                    if let Some(rgba) = image::RgbaImage::from_raw(w, h, img.as_raw().to_vec()) {
                        let _ = rgba.save(&out_path);
                        info!("Saved demo screenshot {}", out_path.display());
                    }
                }
                cap.scene_idx += 1;
                cap.settle_frames = 0;
                cap.awaiting_screenshot = false;
                if cap.scene_idx >= DEMO_CAPTURE_SCENES.len() {
                    self.allow_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            } else {
                self.demo_capture = Some(cap);
                ctx.request_repaint();
                return;
            }
        }

        if cap.scene_idx < DEMO_CAPTURE_SCENES.len() {
            if cap.settle_frames == 0 {
                self.apply_demo_scene(cap.scene_idx);
            }
            cap.settle_frames = cap.settle_frames.saturating_add(1);
            if cap.settle_frames >= 5 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::UserData::default(),
                ));
                cap.awaiting_screenshot = true;
            }
            self.demo_capture = Some(cap);
            ctx.request_repaint();
        }
    }

    fn check_for_updates(&mut self, ctx: &egui::Context, manual: bool) {
        self.update_status = UpdateStatus::Checking;
        let channel = self.settings.update_channel;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        self.rt.spawn(async move {
            let res = UpdateService::check_for_updates(channel)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::UpdateCheckCompleted {
                result: res,
                manual,
            });
            ctx_c.request_repaint();
        });
    }

    fn download_update(&mut self, release: UpdateRelease, ctx: &egui::Context) {
        let filename = release
            .update_asset
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "update".into());
        let label = release.display_name.clone();
        self.update_status = UpdateStatus::Downloading {
            version: label.clone(),
            filename: filename.clone(),
        };
        let updates_dir = self.storage.data_dir().join("updates");
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        self.show_toast(format!("Updating to {label}..."), false);
        self.rt.spawn(async move {
            let res = UpdateService::download_update(&release, &updates_dir)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::UpdateDownloaded {
                version: label,
                result: res,
            });
            ctx_c.request_repaint();
        });
    }

    fn show_toast(&mut self, text: impl Into<String>, is_error: bool) {
        self.toast = Some(ToastBanner {
            text: text.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(5),
        });
    }

    fn open_image_preview(&mut self, req: ImagePreviewRequest, ctx: &egui::Context) {
        let req_id = self.next_image_request_id;
        self.next_image_request_id = self.next_image_request_id.wrapping_add(1);
        let source = req.source.clone();
        self.image_viewer = Some(ImageViewerState::loading(req_id, req));

        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        let client_opt = self.client.clone();

        self.rt.spawn(async move {
            let result = match source {
                ImagePreviewSource::LocalFile(path) => tokio::task::spawn_blocking(move || {
                    let bytes = std::fs::read(&path)
                        .map_err(|e| format!("Could not read local image: {e}"))?;
                    decode_image_bytes(&bytes)
                })
                .await
                .unwrap_or_else(|e| Err(format!("Image decode task failed: {e}"))),
                ImagePreviewSource::RemoteUrl(url) => {
                    let bytes_res = if let Some(client) = client_opt {
                        client.fetch_bytes(&url).await.map_err(|e| e.to_string())
                    } else {
                        async {
                            let resp = reqwest::Client::new()
                                .get(&url)
                                .send()
                                .await
                                .map_err(|e| format!("Failed to fetch image: {e}"))?;
                            if !resp.status().is_success() {
                                return Err(format!("Image fetch failed (HTTP {})", resp.status()));
                            }
                            resp.bytes()
                                .await
                                .map(|b| b.to_vec())
                                .map_err(|e| format!("Failed to read image bytes: {e}"))
                        }
                        .await
                    };
                    match bytes_res {
                        Ok(bytes) => tokio::task::spawn_blocking(move || decode_image_bytes(&bytes))
                            .await
                            .unwrap_or_else(|e| Err(format!("Image decode task failed: {e}"))),
                        Err(e) => Err(e),
                    }
                }
            };

            let _ = tx.send(AppEvent::ImagePreviewLoaded {
                request_id: req_id,
                result,
            });
            ctx_c.request_repaint();
        });
    }

    /// Resolves the currently active editable assignment for window-level drag-and-drop uploads.
    fn active_drop_assignment_target(&self) -> Option<(i64, String)> {
        if self.screen != AppScreen::Workspace || self.active_tab != NavTab::Courses {
            return None;
        }
        let cid = self.courses_state.selected_course_id?;
        let assignments = self.workspace.course_assignments.get(&cid)?;

        let is_editable = |aid: i64| -> bool {
            match self
                .workspace
                .assignment_statuses
                .get(&aid)
                .and_then(|s| s.lastattempt.as_ref())
            {
                Some(attempt) => {
                    let sub_status = attempt
                        .submission
                        .as_ref()
                        .map(|s| s.status.as_str())
                        .unwrap_or("new");
                    attempt.canedit || attempt.cansubmit || sub_status != "submitted"
                }
                None => true,
            }
        };

        if let Some(aid) = self.courses_state.selected_assignment_id {
            if let Some(a) = assignments.iter().find(|a| a.id == aid) {
                if is_editable(a.id) {
                    return Some((a.id, a.name.clone()));
                }
            }
        }

        if self.courses_state.detail_tab == Some(CourseDetailTab::Assignments) {
            if let Some(a) = assignments.iter().find(|a| is_editable(a.id)) {
                return Some((a.id, a.name.clone()));
            }
        }

        None
    }

    /// Handles OS file drag-and-drop hover overlays and drops onto the active assignment.
    fn handle_file_drag_and_drop(&mut self, ctx: &egui::Context, pal: &MoodlePalette) {
        if self.screen != AppScreen::Workspace {
            return;
        }

        let (hovered, dropped) = ctx.input(|i| {
            (
                i.raw.hovered_files.clone(),
                i.raw.dropped_files.clone(),
            )
        });

        let target = self.active_drop_assignment_target();

        if !hovered.is_empty() {
            let screen = ctx.screen_rect();
            let count = hovered.len();
            egui::Area::new(egui::Id::new("moodle_file_drop_overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, 0.0, Color32::from_black_alpha(150));

                    let card_w = 460.0_f32.min(screen.width() - 48.0);
                    let card_h = 156.0_f32;
                    let card_rect = egui::Rect::from_center_size(
                        screen.center(),
                        egui::Vec2::new(card_w, card_h),
                    );
                    let accent = if target.is_some() {
                        MOODLE_ORANGE
                    } else {
                        pal.border
                    };
                    ui.painter().rect(
                        card_rect,
                        egui::CornerRadius::same(14),
                        pal.bg_card,
                        egui::Stroke::new(2.0_f32, accent),
                        egui::StrokeKind::Inside,
                    );

                    ui.scope_builder(egui::UiBuilder::new().max_rect(card_rect), |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(26.0);
                            paint_icon(ui, Icon::Upload, 28.0, accent);
                            ui.add_space(10.0);
                            if let Some((_, ref assign_name)) = target {
                                ui.label(
                                    RichText::new(format!(
                                        "Drop {count} file{} to attach to assignment",
                                        if count == 1 { "" } else { "s" }
                                    ))
                                    .size(16.0)
                                    .strong()
                                    .color(pal.text_primary),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(truncate_ellipsis(assign_name, 54))
                                        .size(13.0)
                                        .color(MOODLE_ORANGE),
                                );
                            } else {
                                ui.label(
                                    RichText::new("Open a course assignment to drop files")
                                        .size(15.0)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(
                                        "Select a course -> Assignments tab, then drop files here.",
                                    )
                                    .size(12.5)
                                    .color(pal.text_muted),
                                );
                            }
                        });
                    });
                });
        }

        if !dropped.is_empty() {
            let paths: Vec<PathBuf> = dropped.into_iter().filter_map(|f| f.path).collect();
            if paths.is_empty() {
                return;
            }
            if let Some((aid, assign_name)) = target {
                self.courses_state.detail_tab = Some(CourseDetailTab::Assignments);
                self.courses_state.selected_assignment_id = Some(aid);
                let entry = self.courses_state.staged_files.entry(aid).or_default();
                let (added, skipped) = merge_staged_paths(entry, paths);
                if added > 0 {
                    let suffix = if skipped > 0 {
                        format!(" ({skipped} skipped)")
                    } else {
                        String::new()
                    };
                    self.show_toast(
                        format!(
                            "Attached {added} file{} to {}{suffix}",
                            if added == 1 { "" } else { "s" },
                            truncate_ellipsis(&assign_name, 42)
                        ),
                        false,
                    );
                } else {
                    self.show_toast(
                        "No new files attached (folders and duplicates are skipped).",
                        true,
                    );
                }
            } else {
                self.show_toast(
                    "Open a course assignment first to drag & drop submission files.",
                    true,
                );
            }
        }
    }

    /// Navigates directly to a Moodle activity or course inside the app (never launching a browser).
    /// When only `cmid` is known, resolves the parent course & activity via `core_course_get_course_module`.
    fn navigate_to_activity_link(&mut self, link: MoodleActivityLink, ctx: &egui::Context) {
        if link.modname.as_deref() == Some("messages") {
            self.active_tab = NavTab::Messages;
            return;
        }

        if let Some(cid) = link.course_id {
            self.active_tab = NavTab::Courses;
            self.pending_activity = Some(link);
            let already_loaded = self.workspace.course_sections.contains_key(&cid);
            self.handle_courses_action(CoursesAction::SelectCourse(cid), ctx);
            if already_loaded {
                self.apply_pending_activity(cid, ctx);
            }
            return;
        }

        if let Some(cmid) = link.cmid {
            if let Some(client) = self.client.clone() {
                self.show_toast("Opening activity...", false);
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                let discussion_id = link.discussion_id;
                let fallback_modname = link.modname.clone();
                self.rt.spawn(async move {
                    let res = client
                        .get_course_module(cmid)
                        .await
                        .map(|cm| MoodleActivityLink {
                            course_id: Some(cm.course),
                            cmid: Some(cm.id),
                            instance: Some(cm.instance),
                            modname: if cm.modname.is_empty() {
                                fallback_modname
                            } else {
                                Some(cm.modname)
                            },
                            discussion_id,
                        })
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::ActivityLinkResolved(res));
                    ctx_c.request_repaint();
                });
                return;
            }
        }

        // Check if a forum discussion ID matches an already-loaded discussion
        if let Some(did) = link.discussion_id {
            for (forum_id, discs) in &self.workspace.forum_discussions {
                if discs.iter().any(|d| d.discussion == did || d.id == did) {
                    if let Some((&cid, _)) = self
                        .workspace
                        .course_forums
                        .iter()
                        .find(|(_, fs)| fs.iter().any(|f| f.id == *forum_id))
                    {
                        let mut resolved = link;
                        resolved.course_id = Some(cid);
                        resolved.instance = Some(*forum_id);
                        self.navigate_to_activity_link(resolved, ctx);
                        return;
                    }
                }
            }
        }

        self.show_toast("Could not locate this activity inside your enrolled courses.", true);
    }

    /// Deep-links to the exact Assignment, Forum, Quiz, Attendance, Grades tab, or course module
    /// once `course_id`'s content has loaded.
    fn apply_pending_activity(&mut self, course_id: i64, ctx: &egui::Context) {
        let Some(pending) = self.pending_activity.clone() else {
            return;
        };
        if pending.course_id != Some(course_id) {
            return;
        }

        let modname = pending.modname.as_deref().unwrap_or("");
        match modname {
            "grades" => {
                self.courses_state.detail_tab = Some(crate::ui::courses::CourseDetailTab::Grades);
                self.pending_activity = None;
            }
            "assign" => {
                self.courses_state.detail_tab =
                    Some(crate::ui::courses::CourseDetailTab::Assignments);
                if let Some(assigns) = self.workspace.course_assignments.get(&course_id) {
                    let target = assigns
                        .iter()
                        .find(|a| {
                            pending.cmid.map(|id| a.cmid == id).unwrap_or(false)
                                || pending.instance.map(|id| a.id == id).unwrap_or(false)
                        })
                        .or_else(|| assigns.first());
                    if let Some(a) = target {
                        let aid = a.id;
                        self.courses_state.selected_assignment_id = Some(aid);
                        self.handle_courses_action(CoursesAction::LoadAssignmentStatus(aid), ctx);
                        self.pending_activity = None;
                    }
                }
            }
            "forum" => {
                self.courses_state.detail_tab = Some(crate::ui::courses::CourseDetailTab::Forums);
                if let Some(forums) = self.workspace.course_forums.get(&course_id) {
                    let target = forums
                        .iter()
                        .find(|f| {
                            pending.cmid.map(|id| f.cmid == id).unwrap_or(false)
                                || pending.instance.map(|id| f.id == id).unwrap_or(false)
                        })
                        .or_else(|| forums.first());
                    if let Some(f) = target {
                        let fid = f.id;
                        self.courses_state.selected_forum_id = Some(fid);
                        self.handle_courses_action(CoursesAction::LoadForumDiscussions(fid), ctx);
                        if let Some(did) = pending.discussion_id {
                            self.courses_state.selected_discussion_id = Some(did);
                            self.handle_courses_action(CoursesAction::LoadDiscussionPosts(did), ctx);
                        }
                        self.pending_activity = None;
                    }
                }
            }
            _ => {
                self.courses_state.detail_tab = Some(crate::ui::courses::CourseDetailTab::Course);
                if let Some(secs) = self.workspace.course_sections.get(&course_id) {
                    let mut found_module: Option<(i64, i64, i64, String)> = None;
                    for sec in secs {
                        if let Some(m) = sec.modules.iter().find(|m| {
                            pending.cmid.map(|id| m.id == id).unwrap_or(false)
                                || (pending.instance.is_some()
                                    && pending.instance == Some(m.instance)
                                    && (modname.is_empty() || m.modname == modname))
                        }) {
                            found_module = Some((sec.id, m.id, m.instance, m.modname.clone()));
                            break;
                        }
                    }

                    if let Some((sec_id, cmid, instance, mname)) = found_module {
                        self.courses_state.collapsed_sections.remove(&sec_id);
                        self.courses_state.expanded_modules.insert(cmid);
                        if mname == "quiz" {
                            self.handle_courses_action(
                                CoursesAction::LoadQuizOverview(instance),
                                ctx,
                            );
                        } else if matches!(
                            mname.as_str(),
                            "attendance"
                                | "choice"
                                | "feedback"
                                | "questionnaire"
                                | "checklist"
                                | "scheduler"
                                | "h5pactivity"
                                | "lesson"
                                | "workshop"
                                | "wiki"
                                | "glossary"
                        ) {
                            self.handle_courses_action(
                                CoursesAction::LoadModuleActivity {
                                    course_id,
                                    cmid,
                                    instance,
                                    modname: mname,
                                },
                                ctx,
                            );
                        }
                        self.pending_activity = None;
                    } else if pending.cmid.is_none() && pending.instance.is_none() {
                        self.pending_activity = None;
                    }
                }
            }
        }
    }

    fn update_tray_status(&self) {
        if let Some(tray) = &self.tray {
            let site = self.active_account.as_ref().map(|a| a.site_name.as_str());
            let total =
                self.workspace.unread_notifications + self.workspace.unread_messages_count();
            tray.update_status(site, total);
        }
    }

    fn activate_account(&mut self, account: SavedAccount, ctx: &egui::Context) {
        let client = match MoodleClient::new(account.site_url.clone(), account.token.clone()) {
            Ok(c) => c,
            Err(e) => {
                self.show_toast(format!("Failed to initialize Moodle client: {e}"), true);
                return;
            }
        };

        self.workspace.hydrate_for_account(&account, &self.storage);
        self.courses_state.selected_course_id = None;
        self.messages_state.selected_conversation_id = None;

        self.active_account = Some(account);
        self.client = Some(client);
        self.screen = AppScreen::Workspace;
        self.active_tab = NavTab::Home;
        self.has_done_initial_poll = false;
        self.last_poll_at = Instant::now();
        self.update_tray_status();

        self.sync_all(ctx, false);
    }

    fn sync_all(&mut self, ctx: &egui::Context, from_background_poll: bool) {
        let (Some(client), Some(acc)) = (self.client.clone(), self.active_account.clone()) else {
            return;
        };
        let user_id = acc.user_id;
        self.is_syncing = true;
        self.last_poll_at = Instant::now();

        if !from_background_poll {
            let c = client.clone();
            let tx = self.tx.clone();
            let ctx_c = ctx.clone();
            self.rt.spawn(async move {
                let res = c.get_site_info().await.map_err(|e| e.to_string());
                let _ = tx.send(AppEvent::SiteInfoLoaded(res));
                ctx_c.request_repaint();
            });

            let filter = self.courses_state.active_filter().as_moodle_classification();
            let c = client.clone();
            let tx = self.tx.clone();
            let ctx_c = ctx.clone();
            self.rt.spawn(async move {
                let res = c
                    .get_courses_by_classification(filter, user_id)
                    .await
                    .map_err(|e| e.to_string());
                let _ = tx.send(AppEvent::CoursesLoaded(res));
                ctx_c.request_repaint();
            });

            let c = client.clone();
            let tx = self.tx.clone();
            let ctx_c = ctx.clone();
            self.rt.spawn(async move {
                let res = c.get_recent_courses(user_id).await.map_err(|e| e.to_string());
                let _ = tx.send(AppEvent::RecentCoursesLoaded(res));
                ctx_c.request_repaint();
            });
        }

        // Timeline / Calendar events (also feeds upcoming deadline reminders)
        {
            let c = client.clone();
            let tx = self.tx.clone();
            let ctx_c = ctx.clone();
            let from = Utc::now().timestamp() - 7 * 86400;
            self.rt.spawn(async move {
                let res = c
                    .get_timeline_events(from, None, 50)
                    .await
                    .map_err(|e| e.to_string());
                let _ = tx.send(AppEvent::TimelineLoaded(res));
                ctx_c.request_repaint();
            });
        }

        self.fetch_notifications(ctx, from_background_poll);
        self.fetch_conversations(ctx, from_background_poll);
    }

    fn fetch_notifications(&mut self, ctx: &egui::Context, from_background_poll: bool) {
        let (Some(client), Some(acc)) = (self.client.clone(), self.active_account.clone()) else {
            return;
        };
        self.loading_notifications = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        let user_id = acc.user_id;
        self.rt.spawn(async move {
            let res = client
                .get_popup_notifications(user_id, 40)
                .await
                .map(|r| (r.notifications, r.unreadcount))
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::NotificationsLoaded {
                result: res,
                from_background_poll,
            });
            ctx_c.request_repaint();
        });
    }

    fn fetch_conversations(&mut self, ctx: &egui::Context, from_background_poll: bool) {
        let (Some(client), Some(acc)) = (self.client.clone(), self.active_account.clone()) else {
            return;
        };
        self.loading_messages = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        let user_id = acc.user_id;
        self.rt.spawn(async move {
            let res = client
                .get_conversations(user_id)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ConversationsLoaded {
                result: res,
                from_background_poll,
            });
            ctx_c.request_repaint();
        });
    }

    fn fetch_course_details(&mut self, course_id: i64, ctx: &egui::Context) {
        let (Some(client), Some(acc)) = (self.client.clone(), self.active_account.clone()) else {
            return;
        };
        if !self.workspace.course_sections.contains_key(&course_id) {
            if let Some(cached) = self
                .storage
                .load_cache::<Vec<CourseSection>>(&acc.id, &format!("course_sections:{course_id}"))
            {
                self.workspace.course_sections.insert(course_id, cached);
            }
        }
        self.loading_course = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        let user_id = acc.user_id;
        self.rt.spawn(async move {
            let (sections, assignments, forums, grades, pages, quizzes) = tokio::join!(
                client.get_course_contents(course_id),
                client.get_course_assignments(course_id),
                client.get_course_forums(course_id),
                client.get_course_grades(course_id, user_id),
                client.get_course_pages(course_id),
                client.get_course_quizzes(course_id),
            );
            let _ = tx.send(AppEvent::CourseContentLoaded {
                course_id,
                sections: sections.map_err(|e| e.to_string()),
                assignments: assignments.map_err(|e| e.to_string()),
                forums: forums.map_err(|e| e.to_string()),
                grades: grades.map_err(|e| e.to_string()),
                pages: pages.map_err(|e| e.to_string()),
                quizzes: quizzes.map_err(|e| e.to_string()),
            });
            ctx_c.request_repaint();
        });
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::SiteVerified(res) => {
                    self.site_selector_state.busy = false;
                    match res {
                        Ok(cfg) => {
                            let _ = self
                                .storage
                                .upsert_recent_site(cfg.canonical_url(), &cfg.sitename);
                            self.recent_sites = self.storage.list_recent_sites().unwrap_or_default();
                            self.site_selector_state.verified_site = Some(cfg);
                            self.site_selector_state.error_message = None;
                        }
                        Err(err) => self.site_selector_state.error_message = Some(err),
                    }
                }
                AppEvent::AuthCompleted(res) => {
                    self.site_selector_state.busy = false;
                    match res {
                        Ok((account, site_info)) => {
                            if let Err(e) = self.storage.upsert_account(&account, true) {
                                error!("Failed to save account: {e}");
                            }
                            self.saved_accounts = self.storage.list_accounts().unwrap_or_default();
                            self.recent_sites = self.storage.list_recent_sites().unwrap_or_default();
                            self.site_selector_state.password.clear();
                            self.site_selector_state.manual_token.clear();
                            self.site_selector_state.verified_site = None;
                            self.site_selector_state.error_message = None;

                            self.activate_account(account, ctx);
                            self.workspace.site_info = site_info;
                            self.show_toast("Signed in successfully!", false);
                        }
                        Err(err) => self.site_selector_state.error_message = Some(err),
                    }
                }
                AppEvent::SiteInfoLoaded(Ok(info)) => {
                    self.workspace.site_info = info;
                    self.is_syncing = false;
                }
                AppEvent::SiteInfoLoaded(Err(e)) => {
                    warn!("Site info error: {e}");
                    self.is_syncing = false;
                }
                AppEvent::CoursesLoaded(Ok(courses)) => {
                    if let Some(acc) = &self.active_account {
                        let _ = self.storage.save_cache(&acc.id, "courses", &courses);
                    }
                    self.workspace.courses = courses;
                    self.is_syncing = false;
                }
                AppEvent::CoursesLoaded(Err(e)) => {
                    warn!("Courses error: {e}");
                    self.is_syncing = false;
                }
                AppEvent::RecentCoursesLoaded(Ok(recent)) => {
                    if let Some(acc) = &self.active_account {
                        let _ = self.storage.save_cache(&acc.id, "recent_courses", &recent);
                    }
                    self.workspace.recent_courses = recent;
                }
                AppEvent::RecentCoursesLoaded(Err(_)) => {}
                AppEvent::TimelineLoaded(Ok(events)) => {
                    if let Some(acc) = &self.active_account {
                        let _ = self.storage.save_cache(&acc.id, "timeline", &events);
                        self.notifications.dispatch_unseen_alerts(
                            &self.storage,
                            &acc.id,
                            &acc.site_name,
                            acc.user_id,
                            &self.settings,
                            &self.workspace.courses,
                            &self.workspace.course_sections,
                            &[],
                            &[],
                            &events,
                            !self.has_done_initial_poll,
                        );
                    }
                    self.workspace.timeline_events = events;
                }
                AppEvent::TimelineLoaded(Err(e)) => warn!("Timeline load error: {e}"),
                AppEvent::CourseContentLoaded {
                    course_id,
                    sections,
                    assignments,
                    forums,
                    grades,
                    pages,
                    quizzes,
                } => {
                    self.loading_course = false;
                    if let Ok(secs) = sections {
                        if let Some(acc) = &self.active_account {
                            let _ = self.storage.save_cache(
                                &acc.id,
                                &format!("course_sections:{course_id}"),
                                &secs,
                            );
                        }
                        self.workspace.course_sections.insert(course_id, secs);
                    }
                    if let Ok(a) = assignments {
                        self.workspace.course_assignments.insert(course_id, a);
                    }
                    if let Ok(f) = forums {
                        self.workspace.course_forums.insert(course_id, f);
                    }
                    if let Ok(g) = grades {
                        self.workspace.course_grades.insert(course_id, g);
                    }
                    if let Ok(p) = pages {
                        self.workspace.course_pages.insert(course_id, p);
                    }
                    if let Ok(q) = quizzes {
                        self.workspace.course_quizzes.insert(course_id, q);
                    }
                    self.apply_pending_activity(course_id, ctx);
                }
                AppEvent::ModuleActivityLoaded {
                    cmid,
                    mobile_content,
                    attendance_sessions,
                    error,
                } => {
                    self.workspace.activity_details.insert(
                        cmid,
                        ActivityDetailData {
                            loading: false,
                            mobile_content,
                            attendance_sessions,
                            error,
                        },
                    );
                }
                AppEvent::AssignmentStatusLoaded { assign_id, result } => match result {
                    Ok(st) => {
                        self.workspace.assignment_statuses.insert(assign_id, st);
                    }
                    Err(e) => self.show_toast(format!("Assignment status error: {e}"), true),
                },
                AppEvent::AssignmentFilesPicked { assign_id, files } => {
                    if !files.is_empty() {
                        let entry = self.courses_state.staged_files.entry(assign_id).or_default();
                        for f in files {
                            if !entry.contains(&f) {
                                entry.push(f);
                            }
                        }
                    }
                }
                AppEvent::AssignmentUploaded { assign_id, result } => {
                    self.courses_state.uploading_assignment_id = None;
                    match result {
                        Ok(()) => {
                            self.courses_state.staged_files.remove(&assign_id);
                            self.courses_state.online_text_drafts.remove(&assign_id);
                            self.show_toast("Assignment uploaded and saved to Moodle!", false);
                            self.handle_courses_action(
                                CoursesAction::LoadAssignmentStatus(assign_id),
                                ctx,
                            );
                        }
                        Err(e) => self.show_toast(format!("Upload failed: {e}"), true),
                    }
                }
                AppEvent::AssignmentFinalized { assign_id, result } => {
                    self.courses_state.uploading_assignment_id = None;
                    match result {
                        Ok(()) => {
                            self.show_toast("Assignment submitted for grading!", false);
                            self.handle_courses_action(
                                CoursesAction::LoadAssignmentStatus(assign_id),
                                ctx,
                            );
                        }
                        Err(e) => self.show_toast(format!("Final submission failed: {e}"), true),
                    }
                }
                AppEvent::ForumDiscussionsLoaded { forum_id, result } => match result {
                    Ok(discs) => {
                        self.workspace.forum_discussions.insert(forum_id, discs);
                    }
                    Err(e) => self.show_toast(format!("Forum load error: {e}"), true),
                },
                AppEvent::DiscussionPostsLoaded {
                    discussion_id,
                    result,
                } => match result {
                    Ok(posts) => {
                        self.workspace.discussion_posts.insert(discussion_id, posts);
                    }
                    Err(e) => self.show_toast(format!("Discussion posts error: {e}"), true),
                },
                AppEvent::ForumReplySent {
                    discussion_id,
                    result,
                } => match result {
                    Ok(()) => {
                        self.show_toast("Reply posted!", false);
                        if let Some(client) = self.client.clone() {
                            let tx = self.tx.clone();
                            let ctx_c = ctx.clone();
                            self.rt.spawn(async move {
                                let res = client
                                    .get_discussion_posts(discussion_id)
                                    .await
                                    .map_err(|e| e.to_string());
                                let _ = tx.send(AppEvent::DiscussionPostsLoaded {
                                    discussion_id,
                                    result: res,
                                });
                                ctx_c.request_repaint();
                            });
                        }
                    }
                    Err(e) => self.show_toast(format!("Failed to post reply: {e}"), true),
                },
                AppEvent::CompletionToggled { course_id, result } => match result {
                    Ok(()) => self.fetch_course_details(course_id, ctx),
                    Err(e) => self.show_toast(format!("Completion update failed: {e}"), true),
                },
                AppEvent::NotificationsLoaded {
                    result,
                    from_background_poll,
                } => {
                    self.loading_notifications = false;
                    self.is_syncing = false;
                    if let Ok((notifs, unread)) = result {
                        if let Some(acc) = &self.active_account {
                            let _ = self.storage.save_cache(&acc.id, "notifications", &notifs);
                            let suppress = !self.has_done_initial_poll && !from_background_poll;
                            self.notifications.dispatch_unseen_alerts(
                                &self.storage,
                                &acc.id,
                                &acc.site_name,
                                acc.user_id,
                                &self.settings,
                                &self.workspace.courses,
                                &self.workspace.course_sections,
                                &notifs,
                                &[],
                                &[],
                                suppress,
                            );
                        }
                        self.workspace.notifications = notifs;
                        self.workspace.unread_notifications = unread;
                        self.has_done_initial_poll = true;
                        self.update_tray_status();
                    }
                }
                AppEvent::NotificationMarkedRead(res) => match res {
                    Ok(()) => self.fetch_notifications(ctx, false),
                    Err(e) => self.show_toast(format!("Could not mark read: {e}"), true),
                },
                AppEvent::ConversationsLoaded {
                    result,
                    from_background_poll,
                } => {
                    self.loading_messages = false;
                    if let Ok(convs) = result {
                        if let Some(acc) = &self.active_account {
                            let _ = self.storage.save_cache(&acc.id, "conversations", &convs);
                            let suppress = !self.has_done_initial_poll && !from_background_poll;
                            self.notifications.dispatch_unseen_alerts(
                                &self.storage,
                                &acc.id,
                                &acc.site_name,
                                acc.user_id,
                                &self.settings,
                                &self.workspace.courses,
                                &self.workspace.course_sections,
                                &[],
                                &convs,
                                &[],
                                suppress,
                            );
                        }
                        self.workspace.conversations = convs;
                        self.update_tray_status();
                    }
                }
                AppEvent::ConversationMessagesLoaded {
                    conversation_id,
                    result,
                } => match result {
                    Ok(msgs) => {
                        self.workspace
                            .conversation_messages
                            .insert(conversation_id, msgs);
                    }
                    Err(e) => self.show_toast(format!("Could not load messages: {e}"), true),
                },
                AppEvent::MessageSent {
                    conversation_id,
                    result,
                } => match result {
                    Ok(()) => {
                        if let (Some(client), Some(acc)) =
                            (self.client.clone(), self.active_account.clone())
                        {
                            let tx = self.tx.clone();
                            let ctx_c = ctx.clone();
                            self.rt.spawn(async move {
                                let res = client
                                    .get_conversation_messages(acc.user_id, conversation_id)
                                    .await
                                    .map_err(|e| e.to_string());
                                let _ = tx.send(AppEvent::ConversationMessagesLoaded {
                                    conversation_id,
                                    result: res,
                                });
                                ctx_c.request_repaint();
                            });
                        }
                    }
                    Err(e) => self.show_toast(format!("Failed to send message: {e}"), true),
                },
                AppEvent::FileDownloaded {
                    filename,
                    path,
                    open_after,
                    result,
                } => match result {
                    Ok(()) => {
                        self.show_toast(format!("Saved {filename} to {}", path.display()), false);
                        if open_after {
                            let _ = open::that(&path);
                        }
                    }
                    Err(e) => self.show_toast(format!("Download failed: {e}"), true),
                },
                AppEvent::ImagePreviewLoaded { request_id, result } => {
                    if let Some(viewer) = &mut self.image_viewer {
                        if viewer.request_id == request_id {
                            match result {
                                Ok((rgba, w, h)) => viewer.set_decoded_image(ctx, rgba, w, h),
                                Err(e) => viewer.content = ImageViewerContent::Error(e),
                            }
                        }
                    }
                }
                AppEvent::NotificationActivated(target) => {
                    // Restore & bring window to foreground (even if hidden in system tray)
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);

                    if self.active_account.is_some() {
                        self.screen = AppScreen::Workspace;
                        match target {
                            NotificationTarget::Home => {
                                self.active_tab = NavTab::Home;
                            }
                            NotificationTarget::Activity(link) => {
                                self.navigate_to_activity_link(link, ctx);
                            }
                            NotificationTarget::Conversation(conv_id) => {
                                self.active_tab = NavTab::Messages;
                                self.messages_state.selected_conversation_id = Some(conv_id);
                                if let (Some(client), Some(acc)) =
                                    (self.client.clone(), self.active_account.clone())
                                {
                                    let tx = self.tx.clone();
                                    let ctx_c = ctx.clone();
                                    self.rt.spawn(async move {
                                        let res = client
                                            .get_conversation_messages(acc.user_id, conv_id)
                                            .await
                                            .map_err(|e| e.to_string());
                                        let _ = tx.send(AppEvent::ConversationMessagesLoaded {
                                            conversation_id: conv_id,
                                            result: res,
                                        });
                                        ctx_c.request_repaint();
                                    });
                                }
                            }
                            NotificationTarget::NotificationsTab {
                                notification_id,
                                link,
                            } => {
                                if let Some(activity_link) = link.filter(|l| l.has_target()) {
                                    self.navigate_to_activity_link(activity_link, ctx);
                                } else {
                                    self.active_tab = NavTab::Notifications;
                                    self.notifications_state.selected_category = None;
                                    self.notifications_state.expanded_id = Some(notification_id);
                                }
                            }
                        }
                    }
                }
                AppEvent::ActivityLinkResolved(res) => match res {
                    Ok(link) => self.navigate_to_activity_link(link, ctx),
                    Err(e) => self.show_toast(format!("Could not open activity: {e}"), true),
                },
                AppEvent::QuizOverviewLoaded {
                    quiz_id,
                    access_info,
                    attempts,
                } => {
                    let error = match (&access_info, &attempts) {
                        (Err(e1), Err(e2)) => Some(format!("{e1}; {e2}")),
                        (Err(e), _) | (_, Err(e)) => Some(e.clone()),
                        _ => None,
                    };
                    self.workspace.quiz_overviews.insert(
                        quiz_id,
                        QuizOverviewData {
                            loading: false,
                            access_info: access_info.ok(),
                            attempts: attempts.unwrap_or_default(),
                            error,
                        },
                    );
                }
                AppEvent::QuizSessionOpened {
                    quiz,
                    web_url,
                    result,
                } => match result {
                    Ok(data) => {
                        let page = data.attempt.currentpage.max(0);
                        let session = ActiveQuizSession::new(
                            quiz,
                            web_url,
                            data.attempt,
                            page,
                            data.nextpage,
                            data.questions,
                        );
                        self.courses_state.quiz_review = None;
                        self.courses_state.active_quiz = Some(session);
                    }
                    Err(e) => self.show_toast(format!("Could not open quiz attempt: {e}"), true),
                },
                AppEvent::QuizPageLoaded { result, saved_only } => match result {
                    Ok(data) => {
                        if let Some(session) = &mut self.courses_state.active_quiz {
                            let page = data
                                .questions
                                .first()
                                .map(|q| q.page)
                                .unwrap_or(data.attempt.currentpage);
                            session.attempt = data.attempt;
                            session.load_page(page, data.nextpage, data.questions);
                        }
                        if saved_only {
                            self.show_toast("Quiz progress saved.", false);
                        }
                    }
                    Err(e) => {
                        if let Some(session) = &mut self.courses_state.active_quiz {
                            session.busy = false;
                            session.error = Some(e.clone());
                        }
                        self.show_toast(format!("Quiz save/navigation failed: {e}"), true);
                    }
                },
                AppEvent::QuizAttemptFinished {
                    quiz_id,
                    attempt_id,
                    quiz_name,
                    web_url,
                    result,
                } => match result {
                    Ok(_) => {
                        self.courses_state.active_quiz = None;
                        self.show_toast("Quiz submitted! Loading review...", false);
                        self.handle_courses_action(CoursesAction::LoadQuizOverview(quiz_id), ctx);
                        self.handle_courses_action(
                            CoursesAction::OpenQuizReview {
                                quiz_name,
                                web_url,
                                attempt_id,
                            },
                            ctx,
                        );
                    }
                    Err(e) => {
                        if let Some(session) = &mut self.courses_state.active_quiz {
                            session.busy = false;
                            session.confirm_finish = false;
                            session.error = Some(e.clone());
                        }
                        self.show_toast(format!("Quiz submission failed: {e}"), true);
                    }
                },
                AppEvent::QuizReviewLoaded {
                    quiz_name,
                    web_url,
                    result,
                } => match result {
                    Ok(review) => {
                        self.courses_state.quiz_review =
                            Some(QuizReviewSession::new(quiz_name, web_url, review));
                    }
                    Err(e) => self.show_toast(format!("Could not load quiz review: {e}"), true),
                },
                AppEvent::UpdateCheckCompleted { result, manual } => match result {
                    Ok(Some(release)) => {
                        self.update_banner_dismissed = false;
                        if manual {
                            self.show_toast(
                                format!("Update ready: {}", release.display_name),
                                false,
                            );
                        }
                        self.update_status = UpdateStatus::Available(release);
                    }
                    Ok(None) => {
                        self.update_status = UpdateStatus::UpToDate;
                        if manual {
                            self.show_toast(
                                format!(
                                    "You are up to date on {}.",
                                    self.settings.update_channel.label()
                                ),
                                false,
                            );
                        }
                    }
                    Err(e) => {
                        if manual {
                            self.update_status = UpdateStatus::Error(e.clone());
                            self.show_toast(format!("Update check failed: {e}"), true);
                        } else {
                            warn!("Background update check failed: {e}");
                            self.update_status = UpdateStatus::Idle;
                        }
                    }
                },
                AppEvent::UpdateDownloaded { version, result } => match result {
                    Ok((path, sha256_verified)) => {
                        match UpdateService::apply_update_and_relaunch(&path) {
                            Ok(true) => {
                                // Binary replaced & relaunched (or elevated swap in progress): exit cleanly now.
                                self.allow_quit = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            Ok(false) => {
                                self.show_toast(
                                    format!("Downloaded {version} — follow the OS prompt to finish."),
                                    false,
                                );
                                self.update_status = UpdateStatus::ReadyToRestart {
                                    version,
                                    path,
                                    sha256_verified,
                                };
                            }
                            Err(e) => {
                                self.show_toast(format!("Could not apply update: {e}"), true);
                                self.update_status = UpdateStatus::ReadyToRestart {
                                    version,
                                    path,
                                    sha256_verified,
                                };
                            }
                        }
                    }
                    Err(e) => {
                        self.update_status = UpdateStatus::Error(e.clone());
                        self.show_toast(format!("Update download failed: {e}"), true);
                    }
                },
            }
        }
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        while let Ok(action) = self.tray_rx.try_recv() {
            match action {
                TrayAction::ShowWindow => {
                    crate::core::restore_main_window_native();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::CheckNow => {
                    info!("Manual background notification check triggered from tray");
                    self.sync_all(ctx, true);
                }
                TrayAction::Quit => {
                    self.allow_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn handle_site_selector_action(&mut self, act: SiteSelectorAction, ctx: &egui::Context) {
        match act {
            SiteSelectorAction::VerifySite(url) => {
                self.site_selector_state.busy = true;
                self.site_selector_state.error_message = None;
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let res = MoodleClient::fetch_public_config(&url)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::SiteVerified(res));
                    ctx_c.request_repaint();
                });
            }
            SiteSelectorAction::RemoveRecentSite(url) => {
                let _ = self.storage.remove_recent_site(&url);
                self.recent_sites = self.storage.list_recent_sites().unwrap_or_default();
            }
            SiteSelectorAction::LoginWithPassword {
                site_url,
                site_name,
                username,
                password,
            } => {
                self.site_selector_state.busy = true;
                self.site_selector_state.error_message = None;
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let result = async {
                        let (token, priv_token) =
                            MoodleClient::login_with_password(&site_url, &username, &password)
                                .await?;
                        let client = MoodleClient::new(site_url.clone(), token.clone())?;
                        let info = client.get_site_info().await?;
                        let account = SavedAccount {
                            id: uuid::Uuid::new_v4().to_string(),
                            site_url: site_url.clone(),
                            site_name: if info.sitename.is_empty() {
                                site_name
                            } else {
                                info.sitename.clone()
                            },
                            username: if info.username.is_empty() {
                                username
                            } else {
                                info.username.clone()
                            },
                            fullname: if info.fullname.is_empty() {
                                info.username.clone()
                            } else {
                                info.fullname.clone()
                            },
                            user_id: info.userid,
                            token,
                            private_token: priv_token,
                            user_picture_url: info.userpictureurl.clone(),
                            last_used_at: Utc::now().timestamp(),
                            is_active: true,
                        };
                        Ok::<_, anyhow::Error>((account, info))
                    }
                    .await
                    .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::AuthCompleted(result));
                    ctx_c.request_repaint();
                });
            }
            SiteSelectorAction::LoginWithToken {
                site_url,
                site_name,
                token,
            } => {
                self.site_selector_state.busy = true;
                self.site_selector_state.error_message = None;
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let result = async {
                        let client = MoodleClient::new(site_url.clone(), token.clone())?;
                        let info = client.get_site_info().await?;
                        let account = SavedAccount {
                            id: uuid::Uuid::new_v4().to_string(),
                            site_url: site_url.clone(),
                            site_name: if info.sitename.is_empty() {
                                site_name
                            } else {
                                info.sitename.clone()
                            },
                            username: info.username.clone(),
                            fullname: if info.fullname.is_empty() {
                                info.username.clone()
                            } else {
                                info.fullname.clone()
                            },
                            user_id: info.userid,
                            token,
                            private_token: None,
                            user_picture_url: info.userpictureurl.clone(),
                            last_used_at: Utc::now().timestamp(),
                            is_active: true,
                        };
                        Ok::<_, anyhow::Error>((account, info))
                    }
                    .await
                    .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::AuthCompleted(result));
                    ctx_c.request_repaint();
                });
            }
            SiteSelectorAction::SwitchSavedAccount(acc_id) => {
                if let Some(acc) = self.saved_accounts.iter().find(|a| a.id == acc_id).cloned() {
                    let _ = self.storage.set_active_account(&acc.id);
                    self.saved_accounts = self.storage.list_accounts().unwrap_or_default();
                    self.activate_account(acc, ctx);
                }
            }
            SiteSelectorAction::DeleteSavedAccount(acc_id) => {
                let _ = self.storage.delete_account(&acc_id);
                if self.active_account.as_ref().map(|a| a.id.as_str()) == Some(acc_id.as_str()) {
                    self.active_account = None;
                    self.client = None;
                }
                self.saved_accounts = self.storage.list_accounts().unwrap_or_default();
                self.update_tray_status();
            }
            SiteSelectorAction::CancelToActiveAccount => {
                if self.active_account.is_some() {
                    self.screen = AppScreen::Workspace;
                }
            }
        }
    }

    fn handle_courses_action(&mut self, act: CoursesAction, ctx: &egui::Context) {
        let Some(client) = self.client.clone() else {
            return;
        };
        match act {
            CoursesAction::ChangeFilter(filter) => {
                if let Some(acc) = &self.active_account {
                    let uid = acc.user_id;
                    let tx = self.tx.clone();
                    let ctx_c = ctx.clone();
                    self.rt.spawn(async move {
                        let res = client
                            .get_courses_by_classification(filter.as_moodle_classification(), uid)
                            .await
                            .map_err(|e| e.to_string());
                        let _ = tx.send(AppEvent::CoursesLoaded(res));
                        ctx_c.request_repaint();
                    });
                }
            }
            CoursesAction::SelectCourse(course_id) => {
                self.courses_state.selected_course_id = Some(course_id);
                self.courses_state.detail_tab = None;
                self.courses_state.selected_assignment_id = None;
                self.courses_state.selected_forum_id = None;
                self.courses_state.selected_discussion_id = None;
                self.fetch_course_details(course_id, ctx);
            }
            CoursesAction::CloseCourse => self.courses_state.selected_course_id = None,
            CoursesAction::RefreshCourse(course_id) => self.fetch_course_details(course_id, ctx),
            CoursesAction::ToggleCompletion {
                course_id,
                cmid,
                completed,
            } => {
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let res = client
                        .update_manual_completion(cmid, completed)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::CompletionToggled {
                        course_id,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::LoadModuleActivity {
                course_id,
                cmid,
                instance,
                modname,
            } => {
                self.workspace.activity_details.insert(
                    cmid,
                    ActivityDetailData {
                        loading: true,
                        ..Default::default()
                    },
                );
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let component = format!("mod_{modname}");
                    let methods: [&str; 2] = if modname == "attendance" {
                        ["mobile_view_activity", "mobile_course_view"]
                    } else {
                        ["mobile_course_view", "mobile_view_activity"]
                    };

                    let mut mobile_res = client
                        .get_mobile_plugin_content(&component, methods[0], cmid, course_id)
                        .await;
                    if mobile_res.is_err() {
                        if let Ok(fallback) = client
                            .get_mobile_plugin_content(&component, methods[1], cmid, course_id)
                            .await
                        {
                            mobile_res = Ok(fallback);
                        }
                    }

                    let att_sessions = if modname == "attendance" {
                        client
                            .get_attendance_sessions(instance)
                            .await
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let (mobile_content, error) = match mobile_res {
                        Ok(mc) => (Some(mc), None),
                        Err(e) => (None, Some(e.to_string())),
                    };
                    let _ = tx.send(AppEvent::ModuleActivityLoaded {
                        cmid,
                        mobile_content,
                        attendance_sessions: att_sessions,
                        error,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::DownloadFile {
                url,
                filename,
                open_after,
            } => {
                let safe_name: String = filename
                    .chars()
                    .map(|c| {
                        if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                            '_'
                        } else {
                            c
                        }
                    })
                    .collect();
                let dest = PathBuf::from(&self.settings.download_dir).join(&safe_name);
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.show_toast(format!("Downloading {safe_name}..."), false);
                self.rt.spawn(async move {
                    let res = client
                        .download_file(&url, &dest)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::FileDownloaded {
                        filename: safe_name,
                        path: dest,
                        open_after,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::LoadAssignmentStatus(assign_id) => {
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let res = client
                        .get_assignment_status(assign_id)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::AssignmentStatusLoaded {
                        assign_id,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::PickFilesForAssignment(assign_id) => {
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                std::thread::spawn(move || {
                    if let Some(files) = rfd::FileDialog::new()
                        .set_title("Select file(s) to upload to Moodle")
                        .pick_files()
                    {
                        let _ = tx.send(AppEvent::AssignmentFilesPicked { assign_id, files });
                        ctx_c.request_repaint();
                    }
                });
            }
            CoursesAction::UploadAndSubmitAssignment {
                assign_id,
                files,
                online_text,
            } => {
                self.courses_state.uploading_assignment_id = Some(assign_id);
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.show_toast("Uploading file(s) to Moodle...", false);
                self.rt.spawn(async move {
                    let res = async {
                        let mut draft_itemid: Option<i64> = None;
                        for path in &files {
                            let uploaded = client
                                .upload_draft_file(path, draft_itemid.unwrap_or(0))
                                .await?;
                            draft_itemid = Some(uploaded.itemid);
                        }
                        let text_opt = if online_text.trim().is_empty() {
                            None
                        } else {
                            Some(online_text.as_str())
                        };
                        client
                            .save_assignment_submission(assign_id, draft_itemid, text_opt)
                            .await
                    }
                    .await
                    .map_err(|e| e.to_string());

                    let _ = tx.send(AppEvent::AssignmentUploaded {
                        assign_id,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::FinalizeAssignmentSubmission(assign_id) => {
                self.courses_state.uploading_assignment_id = Some(assign_id);
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let res = client
                        .submit_assignment_for_grading(assign_id)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::AssignmentFinalized {
                        assign_id,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::LoadForumDiscussions(forum_id) => {
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let res = client
                        .get_forum_discussions(forum_id)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::ForumDiscussionsLoaded {
                        forum_id,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::LoadDiscussionPosts(discussion_id) => {
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let res = client
                        .get_discussion_posts(discussion_id)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::DiscussionPostsLoaded {
                        discussion_id,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::ReplyToForumPost {
                discussion_id,
                post_id,
                subject,
                message,
            } => {
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let res = client
                        .reply_to_forum_post(post_id, &subject, &message)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::ForumReplySent {
                        discussion_id,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::LoadQuizOverview(quiz_id) => {
                let uid = self.active_account.as_ref().map(|a| a.user_id).unwrap_or(0);
                self.workspace.quiz_overviews.insert(
                    quiz_id,
                    QuizOverviewData {
                        loading: true,
                        ..Default::default()
                    },
                );
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let (access_res, attempts_res) = tokio::join!(
                        client.get_quiz_access_info(quiz_id),
                        client.get_quiz_user_attempts(quiz_id, uid),
                    );
                    let _ = tx.send(AppEvent::QuizOverviewLoaded {
                        quiz_id,
                        access_info: access_res.map_err(|e| e.to_string()),
                        attempts: attempts_res.map_err(|e| e.to_string()),
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::StartOrResumeQuiz {
                quiz,
                web_url,
                existing_attempt,
                password,
            } => {
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.show_toast("Opening quiz...", false);
                self.rt.spawn(async move {
                    let res = async {
                        let attempt = match existing_attempt {
                            Some(att) => att,
                            None => client
                                .start_quiz_attempt(quiz.id, password.as_deref())
                                .await?,
                        };
                        let page = attempt.currentpage.max(0);
                        client.get_quiz_attempt_data(attempt.id, page).await
                    }
                    .await
                    .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::QuizSessionOpened {
                        quiz,
                        web_url,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::OpenQuizReview {
                quiz_name,
                web_url,
                attempt_id,
            } => {
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                self.rt.spawn(async move {
                    let res = client
                        .get_quiz_attempt_review(attempt_id)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::QuizReviewLoaded {
                        quiz_name,
                        web_url,
                        result: res,
                    });
                    ctx_c.request_repaint();
                });
            }
            CoursesAction::QuizRunner(q_act) => match q_act {
                QuizRunnerAction::Close => {
                    self.courses_state.active_quiz = None;
                }
                QuizRunnerAction::SaveAndGoToPage {
                    attempt_id,
                    data,
                    target_page,
                } => {
                    if let Some(session) = &mut self.courses_state.active_quiz {
                        session.busy = true;
                        session.error = None;
                    }
                    let tx = self.tx.clone();
                    let ctx_c = ctx.clone();
                    self.rt.spawn(async move {
                        let res = async {
                            client.process_quiz_attempt(attempt_id, &data, false).await?;
                            client.get_quiz_attempt_data(attempt_id, target_page).await
                        }
                        .await
                        .map_err(|e| e.to_string());
                        let _ = tx.send(AppEvent::QuizPageLoaded {
                            result: res,
                            saved_only: false,
                        });
                        ctx_c.request_repaint();
                    });
                }
                QuizRunnerAction::SaveCurrentPage {
                    attempt_id,
                    data,
                    current_page,
                } => {
                    if let Some(session) = &mut self.courses_state.active_quiz {
                        session.busy = true;
                        session.error = None;
                    }
                    let tx = self.tx.clone();
                    let ctx_c = ctx.clone();
                    self.rt.spawn(async move {
                        let res = async {
                            client.process_quiz_attempt(attempt_id, &data, false).await?;
                            client.get_quiz_attempt_data(attempt_id, current_page).await
                        }
                        .await
                        .map_err(|e| e.to_string());
                        let _ = tx.send(AppEvent::QuizPageLoaded {
                            result: res,
                            saved_only: true,
                        });
                        ctx_c.request_repaint();
                    });
                }
                QuizRunnerAction::SubmitAndFinish {
                    attempt_id,
                    quiz_id,
                    data,
                } => {
                    let (quiz_name, web_url) = self
                        .courses_state
                        .active_quiz
                        .as_ref()
                        .map(|s| (s.quiz.name.clone(), s.web_url.clone()))
                        .unwrap_or_default();
                    if let Some(session) = &mut self.courses_state.active_quiz {
                        session.busy = true;
                        session.error = None;
                    }
                    let tx = self.tx.clone();
                    let ctx_c = ctx.clone();
                    self.rt.spawn(async move {
                        let res = client
                            .process_quiz_attempt(attempt_id, &data, true)
                            .await
                            .map(|r| r.state)
                            .map_err(|e| e.to_string());
                        let _ = tx.send(AppEvent::QuizAttemptFinished {
                            quiz_id,
                            attempt_id,
                            quiz_name,
                            web_url,
                            result: res,
                        });
                        ctx_c.request_repaint();
                    });
                }
            },
        }
    }
}

impl eframe::App for MoodleDesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested())
            && self.settings.close_to_tray
            && !self.allow_quit
            && self.tray.is_some()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            info!("Window hidden to system tray");
        }

        self.handle_tray_events(ctx);
        self.drain_events(ctx);

        if !self.demo_mode
            && self.active_account.is_some()
            && self.last_poll_at.elapsed()
                >= Duration::from_secs(self.settings.poll_interval_secs.max(15))
        {
            self.sync_all(ctx, true);
        }

        self.step_demo_capture(ctx);

        if let Some(t) = &self.toast {
            if Instant::now() >= t.expires_at {
                self.toast = None;
            }
        }

        let pal = apply_moodle_theme(ctx, self.settings.dark_mode);

        // Auto-scroll vertical content smoothly when drag-selecting text near the top/bottom edge.
        let is_selecting_text = egui::text_selection::LabelSelectionState::load(ctx).has_selection()
            || ctx.wants_keyboard_input();
        if is_selecting_text {
            let auto_scroll_y = ctx.input(|i| {
                if !i.pointer.primary_down() {
                    return 0.0_f32;
                }
                let Some(pos) = i.pointer.latest_pos() else {
                    return 0.0_f32;
                };
                let rect = i.screen_rect();
                // Avoid triggering while dragging the window scrollbar on the far right edge
                if pos.x >= rect.right() - 18.0 {
                    return 0.0_f32;
                }
                let edge = 56.0_f32;
                if pos.y > rect.bottom() - edge {
                    let factor = ((pos.y - (rect.bottom() - edge)) / edge).clamp(0.0, 2.0);
                    -(4.0 + factor * 14.0)
                } else if pos.y < rect.top() + edge {
                    let factor = (((rect.top() + edge) - pos.y) / edge).clamp(0.0, 2.0);
                    4.0 + factor * 14.0
                } else {
                    0.0_f32
                }
            });
            if auto_scroll_y.abs() > 0.01 {
                ctx.input_mut(|i| {
                    i.smooth_scroll_delta.y += auto_scroll_y;
                });
                ctx.request_repaint();
            }
        }

        // Non-intrusive top update notification strip when a newer GitHub release is available
        if !self.update_banner_dismissed {
            if let UpdateStatus::Available(release) = self.update_status.clone() {
                let mut download_clicked = false;
                let mut dismiss_clicked = false;
                egui::TopBottomPanel::top("update_available_bar")
                    .frame(
                        egui::Frame::NONE
                            .fill(pal.orange_soft)
                            .stroke(egui::Stroke::new(1.0_f32, MOODLE_ORANGE))
                            .inner_margin(egui::Margin::symmetric(16, 6)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} {} is available!",
                                    AppIdentity::current().name(),
                                    release.display_name
                                ))
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Dismiss").clicked() {
                                        dismiss_clicked = true;
                                    }
                                    if !release.html_url.is_empty()
                                        && ui.small_button("Release Notes").clicked()
                                    {
                                        let _ = open::that(&release.html_url);
                                    }
                                    if release.update_asset.is_some()
                                        && ui.small_button("Update & Restart").clicked()
                                    {
                                        download_clicked = true;
                                    }
                                },
                            );
                        });
                    });
                if dismiss_clicked {
                    self.update_banner_dismissed = true;
                }
                if download_clicked {
                    self.download_update(release, ctx);
                }
            }
        }

        if let Some(toast) = &self.toast {
            egui::TopBottomPanel::bottom("toast_bar")
                .frame(
                    egui::Frame::NONE
                        .fill(if toast.is_error {
                            MOODLE_RED
                        } else {
                            MOODLE_GREEN
                        })
                        .inner_margin(egui::Margin::symmetric(16, 8)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&toast.text).color(Color32::WHITE).strong());
                    });
                });
        }

        match self.screen {
            AppScreen::SiteSelector => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(pal.bg_canvas))
                    .show(ctx, |ui| {
                        let can_cancel = self.active_account.is_some();
                        if let Some(act) = render_site_selector(
                            ui,
                            &pal,
                            Some(&self.logo_texture),
                            &mut self.site_selector_state,
                            &self.recent_sites,
                            &self.saved_accounts,
                            can_cancel,
                        ) {
                            self.handle_site_selector_action(act, ctx);
                        }
                    });
            }
            AppScreen::Workspace => {
                egui::SidePanel::left("moodle_nav_rail")
                    .resizable(false)
                    .exact_width(214.0)
                    .frame(
                        egui::Frame::NONE
                            .fill(pal.bg_sidebar)
                            .stroke(egui::Stroke::new(1.0_f32, pal.border))
                            .inner_margin(egui::Margin::same(10)),
                    )
                    .show(ctx, |ui| {
                        if let Some(act) = SidebarView::render(
                            ui,
                            &pal,
                            &self.logo_texture,
                            self.active_account.as_ref(),
                            self.active_tab,
                            self.workspace.unread_notifications,
                            self.workspace.unread_messages_count(),
                            self.settings.notifications_enabled,
                        ) {
                            match act {
                                SidebarAction::SelectTab(tab) => self.active_tab = tab,
                                SidebarAction::SwitchEnvironment => {
                                    self.site_selector_state.verified_site = None;
                                    self.site_selector_state.error_message = None;
                                    self.screen = AppScreen::SiteSelector;
                                }
                            }
                        }
                    });

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .fill(pal.bg_canvas)
                            .inner_margin(egui::Margin::symmetric(18, 14)),
                    )
                    .show(ctx, |ui| match self.active_tab {
                        NavTab::Home => {
                            let unread_msg = self.workspace.unread_messages_count();
                            if let Some(act) = render_home(
                                ui,
                                &pal,
                                &self.workspace.site_info,
                                &self.workspace.recent_courses,
                                &self.workspace.courses,
                                &self.workspace.timeline_events,
                                &self.workspace.notifications,
                                self.workspace.unread_notifications,
                                unread_msg,
                                &mut self.timeline_filter,
                                self.is_syncing,
                            ) {
                                match act {
                                    HomeAction::OpenCourse(cid) => {
                                        self.active_tab = NavTab::Courses;
                                        self.handle_courses_action(
                                            CoursesAction::SelectCourse(cid),
                                            ctx,
                                        );
                                    }
                                    HomeAction::OpenNotifications => {
                                        self.active_tab = NavTab::Notifications;
                                    }
                                    HomeAction::OpenMessages => {
                                        self.active_tab = NavTab::Messages;
                                    }
                                    HomeAction::OpenCoursesTab => {
                                        self.active_tab = NavTab::Courses;
                                    }
                                    HomeAction::RefreshAll => self.sync_all(ctx, false),
                                }
                            }
                        }
                        NavTab::Courses => {
                            let site_url = self
                                .active_account
                                .as_ref()
                                .map(|a| a.site_url.clone())
                                .unwrap_or_default();
                            let uid = self
                                .active_account
                                .as_ref()
                                .map(|a| a.user_id)
                                .unwrap_or(0);
                            if let Some(act) = render_courses_view(
                                ui,
                                &pal,
                                &site_url,
                                uid,
                                &mut self.courses_state,
                                &self.workspace.courses,
                                &self.workspace.course_sections,
                                &self.workspace.course_assignments,
                                &self.workspace.assignment_statuses,
                                &self.workspace.course_forums,
                                &self.workspace.forum_discussions,
                                &self.workspace.discussion_posts,
                                &self.workspace.course_grades,
                                &self.workspace.course_pages,
                                &self.workspace.course_quizzes,
                                &self.workspace.quiz_overviews,
                                &self.workspace.activity_details,
                                &self.workspace.timeline_events,
                                self.loading_course,
                            ) {
                                self.handle_courses_action(act, ctx);
                            }
                        }
                        NavTab::Calendar => {
                            if let Some(act) = render_calendar_view(
                                ui,
                                &pal,
                                &mut self.calendar_state,
                                &self.workspace.timeline_events,
                            ) {
                                match act {
                                    CalendarAction::OpenCourse(cid) => {
                                        self.active_tab = NavTab::Courses;
                                        self.handle_courses_action(
                                            CoursesAction::SelectCourse(cid),
                                            ctx,
                                        );
                                    }
                                    CalendarAction::Refresh => self.sync_all(ctx, false),
                                }
                            }
                        }
                        NavTab::Notifications => {
                            if let Some(act) = render_notifications_view(
                                ui,
                                &pal,
                                &mut self.notifications_state,
                                &self.workspace.notifications,
                                &self.workspace.courses,
                                &self.workspace.course_sections,
                                self.workspace.unread_notifications,
                                self.loading_notifications,
                            ) {
                                match act {
                                    NotificationsAction::Refresh => {
                                        self.fetch_notifications(ctx, false);
                                    }
                                    NotificationsAction::OpenNotification {
                                        notification_id,
                                        link,
                                    } => {
                                        self.navigate_to_activity_link(link, ctx);
                                        // Mark as read on click
                                        if let Some(client) = self.client.clone() {
                                            let tx = self.tx.clone();
                                            let ctx_c = ctx.clone();
                                            self.rt.spawn(async move {
                                                let res = client
                                                    .mark_notification_read(notification_id)
                                                    .await
                                                    .map_err(|e| e.to_string());
                                                let _ =
                                                    tx.send(AppEvent::NotificationMarkedRead(res));
                                                ctx_c.request_repaint();
                                            });
                                        }
                                    }
                                    NotificationsAction::MarkRead(nid) => {
                                        if let Some(client) = self.client.clone() {
                                            let tx = self.tx.clone();
                                            let ctx_c = ctx.clone();
                                            self.rt.spawn(async move {
                                                let res = client
                                                    .mark_notification_read(nid)
                                                    .await
                                                    .map_err(|e| e.to_string());
                                                let _ =
                                                    tx.send(AppEvent::NotificationMarkedRead(res));
                                                ctx_c.request_repaint();
                                            });
                                        }
                                    }
                                    NotificationsAction::MarkAllRead => {
                                        if let (Some(client), Some(acc)) =
                                            (self.client.clone(), self.active_account.clone())
                                        {
                                            let tx = self.tx.clone();
                                            let ctx_c = ctx.clone();
                                            self.rt.spawn(async move {
                                                let res = client
                                                    .mark_all_notifications_read(acc.user_id)
                                                    .await
                                                    .map_err(|e| e.to_string());
                                                let _ =
                                                    tx.send(AppEvent::NotificationMarkedRead(res));
                                                ctx_c.request_repaint();
                                            });
                                        }
                                    }
                                }
                            }
                        }
                        NavTab::Messages => {
                            let uid = self
                                .active_account
                                .as_ref()
                                .map(|a| a.user_id)
                                .unwrap_or(0);
                            if let Some(act) = render_messages_view(
                                ui,
                                &pal,
                                uid,
                                &mut self.messages_state,
                                &self.workspace.conversations,
                                &self.workspace.conversation_messages,
                                self.loading_messages,
                            ) {
                                match act {
                                    MessagesAction::RefreshList => {
                                        self.fetch_conversations(ctx, false);
                                    }
                                    MessagesAction::SelectConversation(cid) => {
                                        if let (Some(client), Some(acc)) =
                                            (self.client.clone(), self.active_account.clone())
                                        {
                                            let tx = self.tx.clone();
                                            let ctx_c = ctx.clone();
                                            self.rt.spawn(async move {
                                                let res = client
                                                    .get_conversation_messages(acc.user_id, cid)
                                                    .await
                                                    .map_err(|e| e.to_string());
                                                let _ = tx.send(
                                                    AppEvent::ConversationMessagesLoaded {
                                                        conversation_id: cid,
                                                        result: res,
                                                    },
                                                );
                                                ctx_c.request_repaint();
                                            });
                                        }
                                    }
                                    MessagesAction::SendMessage {
                                        conversation_id,
                                        text,
                                    } => {
                                        if let Some(client) = self.client.clone() {
                                            let tx = self.tx.clone();
                                            let ctx_c = ctx.clone();
                                            self.rt.spawn(async move {
                                                let res = client
                                                    .send_conversation_message(
                                                        conversation_id,
                                                        &text,
                                                    )
                                                    .await
                                                    .map_err(|e| e.to_string());
                                                let _ = tx.send(AppEvent::MessageSent {
                                                    conversation_id,
                                                    result: res,
                                                });
                                                ctx_c.request_repaint();
                                            });
                                        }
                                    }
                                    MessagesAction::MarkConversationRead(cid) => {
                                        if let (Some(client), Some(acc)) =
                                            (self.client.clone(), self.active_account.clone())
                                        {
                                            let tx = self.tx.clone();
                                            let ctx_c = ctx.clone();
                                            self.rt.spawn(async move {
                                                let _ = client
                                                    .mark_conversation_read(acc.user_id, cid)
                                                    .await;
                                                let res = client
                                                    .get_conversations(acc.user_id)
                                                    .await
                                                    .map_err(|e| e.to_string());
                                                let _ = tx.send(AppEvent::ConversationsLoaded {
                                                    result: res,
                                                    from_background_poll: false,
                                                });
                                                ctx_c.request_repaint();
                                            });
                                        }
                                    }
                                }
                            }
                        }
                        NavTab::More => {
                            if let Some(acc) = self.active_account.clone() {
                                let os_toasts_ok = self.notifications.os_notifications_enabled();
                                if let Some(act) = render_more_view(
                                    ui,
                                    &pal,
                                    &self.workspace.site_info,
                                    &acc,
                                    &self.saved_accounts,
                                    &mut self.settings,
                                    os_toasts_ok,
                                    &self.update_status,
                                ) {
                                    match act {
                                        MoreAction::SaveSettings => {
                                            let _ = self.storage.save_settings(&self.settings);
                                        }
                                        MoreAction::ChangeUpdateChannel(ch) => {
                                            self.settings.update_channel = ch;
                                            let _ = self.storage.save_settings(&self.settings);
                                            self.check_for_updates(ctx, true);
                                        }
                                        MoreAction::ToggleAutostart(enable) => {
                                            match AutostartManager::set_enabled(enable) {
                                                Ok(()) => {
                                                    self.settings.start_on_login = enable;
                                                    let _ =
                                                        self.storage.save_settings(&self.settings);
                                                    self.show_toast(
                                                        if enable {
                                                            "Autostart on login enabled."
                                                        } else {
                                                            "Autostart on login disabled."
                                                        },
                                                        false,
                                                    );
                                                }
                                                Err(e) => {
                                                    self.settings.start_on_login =
                                                        AutostartManager::is_enabled();
                                                    self.show_toast(
                                                        format!("Autostart update failed: {e}"),
                                                        true,
                                                    );
                                                }
                                            }
                                        }
                                        MoreAction::CheckForUpdates => {
                                            self.check_for_updates(ctx, true);
                                        }
                                        MoreAction::DownloadUpdate(rel) => {
                                            self.download_update(rel, ctx);
                                        }
                                        MoreAction::ApplyDownloadedUpdate(path) => {
                                            match UpdateService::apply_update_and_relaunch(&path) {
                                                Ok(true) => {
                                                    self.allow_quit = true;
                                                    ctx.send_viewport_cmd(
                                                        egui::ViewportCommand::Close,
                                                    );
                                                }
                                                Ok(false) => {}
                                                Err(e) => {
                                                    self.show_toast(
                                                        format!("Could not apply update: {e}"),
                                                        true,
                                                    );
                                                }
                                            }
                                        }
                                        MoreAction::SendTestNotification => {
                                            let test_target = self
                                                .workspace
                                                .courses
                                                .first()
                                                .map(|c| {
                                                    NotificationTarget::Activity(
                                                        MoodleActivityLink {
                                                            course_id: Some(c.id),
                                                            ..Default::default()
                                                        },
                                                    )
                                                })
                                                .unwrap_or(NotificationTarget::Home);
                                            match self
                                                .notifications
                                                .send_test(&acc.site_name, test_target)
                                            {
                                                Ok(()) => self.show_toast(
                                                    "OS notification sent! Click it to jump straight into your course.",
                                                    false,
                                                ),
                                                Err(e) => self.show_toast(
                                                    format!("Windows notification error: {e}"),
                                                    true,
                                                ),
                                            }
                                        }
                                        MoreAction::SwitchAccount(id) => {
                                            if let Some(target) = self
                                                .saved_accounts
                                                .iter()
                                                .find(|a| a.id == id)
                                                .cloned()
                                            {
                                                let _ = self.storage.set_active_account(&target.id);
                                                self.saved_accounts = self
                                                    .storage
                                                    .list_accounts()
                                                    .unwrap_or_default();
                                                self.activate_account(target, ctx);
                                            }
                                        }
                                        MoreAction::AddNewEnvironment => {
                                            self.site_selector_state.verified_site = None;
                                            self.site_selector_state.error_message = None;
                                            self.screen = AppScreen::SiteSelector;
                                        }
                                        MoreAction::OpenDownloadsFolder => {
                                            let dir = PathBuf::from(&self.settings.download_dir);
                                            let _ = std::fs::create_dir_all(&dir);
                                            let _ = open::that(dir);
                                        }
                                        MoreAction::ClearCache => {
                                            let _ = self.storage.clear_cache(&acc.id);
                                            self.workspace.clear_transient_details();
                                            self.show_toast("Offline cache cleared.", false);
                                            self.sync_all(ctx, false);
                                        }
                                        MoreAction::SignOut => {
                                            let _ = self.storage.deactivate_all_accounts();
                                            self.active_account = None;
                                            self.client = None;
                                            self.courses_state.filter = Some(CourseFilter::All);
                                            self.screen = AppScreen::SiteSelector;
                                            self.update_tray_status();
                                        }
                                        MoreAction::QuitApp => {
                                            self.allow_quit = true;
                                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                        }
                                    }
                                }
                            }
                        }
                    });
            }
        }

        // Window-level drag-and-drop overlay & file staging for assignments
        self.handle_file_drag_and_drop(ctx, &pal);

        // Pick up any image preview queued during this frame's UI pass (HTML <img>, attachments, staged files)
        if let Some(req) = take_pending_image_preview(ctx) {
            self.open_image_preview(req, ctx);
        }

        // Render in-app image preview lightbox modal when open
        if let Some(viewer) = &mut self.image_viewer {
            if let Some(act) = render_image_viewer(ctx, &pal, viewer) {
                match act {
                    ImageViewerAction::Close => {
                        self.image_viewer = None;
                    }
                    ImageViewerAction::DownloadRemote { url, filename } => {
                        self.handle_courses_action(
                            CoursesAction::DownloadFile {
                                url,
                                filename,
                                open_after: false,
                            },
                            ctx,
                        );
                    }
                }
            }
        }
    }
}

/// Appends unique non-directory file paths to `existing`, returning `(added_count, skipped_count)`.
fn merge_staged_paths(existing: &mut Vec<PathBuf>, incoming: Vec<PathBuf>) -> (usize, usize) {
    let mut added = 0usize;
    let mut skipped = 0usize;
    for path in incoming {
        if path.is_dir() || existing.iter().any(|p| p == &path) {
            skipped += 1;
            continue;
        }
        existing.push(path);
        added += 1;
    }
    (added, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_staged_paths_deduplicates_and_skips_dirs() {
        let mut staged = vec![PathBuf::from("report.pdf")];
        let temp_dir = std::env::temp_dir();
        let incoming = vec![
            PathBuf::from("report.pdf"),
            PathBuf::from("solution.rs"),
            temp_dir.clone(),
            PathBuf::from("solution.rs"),
            PathBuf::from("diagram.png"),
        ];
        let (added, skipped) = merge_staged_paths(&mut staged, incoming);
        assert_eq!(added, 2);
        assert_eq!(skipped, 3);
        assert_eq!(
            staged,
            vec![
                PathBuf::from("report.pdf"),
                PathBuf::from("solution.rs"),
                PathBuf::from("diagram.png"),
            ]
        );
    }
}
