//! Native OS desktop notification service with Windows AUMID registration,
//! off-STA thread dispatch, and click-to-navigate activation callbacks.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::Utc;
use notify_rust::Notification;
use tracing::{info, warn};

use crate::api::{CalendarEvent, Conversation, Course, CourseSection, PopupNotification};
use crate::app::events::AppEvent;
use crate::core::config::AppSettings;
use crate::core::html::{decode_moodle_text, html_to_plain_text};
use crate::core::identity::APP_NAME;
use crate::core::storage::StorageRepository;
use crate::core::tray::write_icon_png;

#[cfg(target_os = "windows")]
const WINDOWS_APP_ID: &str = "MoodleDesktop.App";

#[cfg(target_os = "macos")]
const MACOS_BUNDLE_ID: &str = "org.moodledesktop.app";

/// Parsed internal Moodle destination extracted from a notification's `contexturl` or HTML link.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoodleActivityLink {
    pub course_id: Option<i64>,
    pub cmid: Option<i64>,
    pub instance: Option<i64>,
    pub modname: Option<String>,
    pub discussion_id: Option<i64>,
}

impl MoodleActivityLink {
    pub fn has_target(&self) -> bool {
        self.course_id.is_some()
            || self.cmid.is_some()
            || self.discussion_id.is_some()
            || self.modname.as_deref() == Some("messages")
    }
}

/// High-level category used to group and filter Moodle notifications in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationCategory {
    Assignments,
    Grades,
    Forums,
    Quizzes,
    Deadlines,
    Messages,
    Other,
}

impl NotificationCategory {
    pub const ALL: [Self; 7] = [
        Self::Assignments,
        Self::Grades,
        Self::Forums,
        Self::Quizzes,
        Self::Deadlines,
        Self::Messages,
        Self::Other,
    ];

    /// Plural display label for filter chips.
    pub fn label(self) -> &'static str {
        match self {
            Self::Assignments => "Assignments",
            Self::Grades => "Grades",
            Self::Forums => "Forums",
            Self::Quizzes => "Quizzes",
            Self::Deadlines => "Deadlines",
            Self::Messages => "Messages",
            Self::Other => "Other",
        }
    }

    /// Concise singular label for per-notification card badges.
    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Assignments => "Assignment",
            Self::Grades => "Grade",
            Self::Forums => "Forum",
            Self::Quizzes => "Quiz",
            Self::Deadlines => "Deadline",
            Self::Messages => "Message",
            Self::Other => "Other",
        }
    }
}

/// Classifies a Moodle [`PopupNotification`] into a user-facing [`NotificationCategory`]
/// using its `component`, `eventtype`, `contexturl`, and subject/message fallbacks.
pub fn classify_notification(notif: &PopupNotification) -> NotificationCategory {
    let component = notif.component.trim().to_ascii_lowercase();
    let eventtype = notif.eventtype.trim().to_ascii_lowercase();
    let url_path = notif
        .contexturl
        .as_deref()
        .and_then(|u| url::Url::parse(u.trim()).ok())
        .map(|u| u.path().to_ascii_lowercase())
        .unwrap_or_default();

    // 1. Messages
    if component == "core_message"
        || component.starts_with("message_")
        || eventtype == "message"
        || eventtype.contains("instantmessage")
        || eventtype.contains("messagecontact")
        || url_path.contains("/message/")
    {
        return NotificationCategory::Messages;
    }

    // 2. Deadlines & calendar reminders (takes precedence over mod_assign / mod_quiz)
    if component.contains("calendar")
        || matches!(
            eventtype.as_str(),
            "due" | "close" | "expectcompletionon" | "gradingdue" | "reminder" | "deadline"
        )
        || eventtype.contains("due_soon")
        || eventtype.contains("due_digest")
        || eventtype.contains("overdue")
        || eventtype.contains("open_soon")
        || eventtype.contains("deadline")
        || eventtype.contains("reminder")
    {
        return NotificationCategory::Deadlines;
    }

    let is_forum = component == "mod_forum"
        || component.contains("forum")
        || matches!(eventtype.as_str(), "posts" | "digests")
        || url_path.contains("/mod/forum/");

    let subject_lower = decode_moodle_text(&notif.subject).to_ascii_lowercase();
    let small_lower = decode_moodle_text(&notif.smallmessage).to_ascii_lowercase();

    // Text-based deadline fallback (never overrides forum discussions mentioning a deadline)
    if !is_forum
        && (subject_lower.contains("deadline")
            || subject_lower.contains("due tomorrow")
            || subject_lower.contains("due soon")
            || contains_word(&subject_lower, "overdue"))
    {
        return NotificationCategory::Deadlines;
    }

    // 3. Grades & feedback
    if component.contains("grade")
        || component.contains("grading")
        || eventtype.contains("grade")
        || url_path.contains("/grade/")
    {
        return NotificationCategory::Grades;
    }

    // Moodle's mod_assign / mod_quiz / mod_workshop send grading alerts under their module
    // component with generic eventtype (e.g. `assign_notification`), so check subject/preview.
    if !is_forum
        && (component.is_empty()
            || component == "moodle"
            || component == "core"
            || component == "mod_assign"
            || component == "mod_quiz"
            || component == "mod_workshop")
    {
        let text_has_grade = |s: &str| {
            contains_word(s, "graded")
                || s.contains("new grade")
                || s.contains("grade has been")
                || s.contains("posted some feedback")
                || s.contains("posted feedback")
                || s.contains("provided some feedback")
                || s.contains("feedback on your")
        };
        if text_has_grade(&subject_lower) || text_has_grade(&small_lower) {
            return NotificationCategory::Grades;
        }
    }

    // 4. Forums & announcements
    if is_forum {
        return NotificationCategory::Forums;
    }

    // 5. Quizzes
    if component == "mod_quiz"
        || component.contains("quiz")
        || eventtype.contains("quiz")
        || url_path.contains("/mod/quiz/")
    {
        return NotificationCategory::Quizzes;
    }

    // 6. Assignments & workshops
    if component == "mod_assign"
        || component == "mod_workshop"
        || component.contains("assign")
        || eventtype.contains("assign")
        || eventtype.contains("submission")
        || url_path.contains("/mod/assign/")
        || url_path.contains("/mod/workshop/")
    {
        return NotificationCategory::Assignments;
    }

    // 7. Everything else (system notices, badges, enrolments, third-party activities)
    NotificationCategory::Other
}

fn contains_word(haystack: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(word) {
        let idx = start + rel;
        let end = idx + word.len();
        let left_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

/// Destination opened inside Moodle Desktop when the user clicks an OS toast notification.
#[derive(Debug, Clone)]
pub enum NotificationTarget {
    Home,
    Activity(MoodleActivityLink),
    Conversation(i64),
    NotificationsTab {
        notification_id: i64,
        link: Option<MoodleActivityLink>,
    },
}

/// Encapsulates OS notification registration, dispatch, click activation, and deduplication.
pub struct NotificationService {
    #[cfg(target_os = "windows")]
    aumid_registered: bool,
    #[cfg(target_os = "windows")]
    os_enabled_cache: Mutex<(Instant, bool)>,
    #[cfg(all(unix, not(target_os = "macos")))]
    linux_icon_path: Option<PathBuf>,
    tx: Sender<AppEvent>,
    ctx: egui::Context,
}

impl NotificationService {
    /// Creates the service, writes the embedded Moodle icon PNG, and registers the OS notification
    /// identity (Windows AppUserModelID / macOS bundle identifier / Linux desktop icon path).
    pub fn new(data_dir: &Path, tx: Sender<AppEvent>, ctx: egui::Context) -> Self {
        let png_path = data_dir.join("moodle-toast-icon.png");
        let icon_path: Option<PathBuf> = match write_icon_png(&png_path, 128) {
            Ok(()) => Some(png_path),
            Err(e) => {
                warn!("Could not write toast icon PNG: {e}");
                None
            }
        };

        #[cfg(target_os = "windows")]
        let aumid_registered = register_windows_aumid(icon_path.as_deref());
        #[cfg(target_os = "windows")]
        let os_enabled = is_windows_toasts_enabled();

        #[cfg(target_os = "macos")]
        {
            let _ = icon_path;
            // Bind macOS notifications to our .app bundle when installed; ignore error in bare dev binaries.
            let _ = notify_rust::set_application(MACOS_BUNDLE_ID);
        }

        Self {
            #[cfg(target_os = "windows")]
            aumid_registered,
            #[cfg(target_os = "windows")]
            os_enabled_cache: Mutex::new((Instant::now(), os_enabled)),
            #[cfg(all(unix, not(target_os = "macos")))]
            linux_icon_path: icon_path,
            tx,
            ctx,
        }
    }

    /// Returns `false` on Windows if global OS Toast Notifications are disabled in Windows Settings.
    /// Cached for 3 seconds so UI repaints never spawn registry queries per frame.
    pub fn os_notifications_enabled(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            if let Ok(mut guard) = self.os_enabled_cache.lock() {
                if guard.0.elapsed() >= Duration::from_secs(3) {
                    guard.1 = is_windows_toasts_enabled();
                    guard.0 = Instant::now();
                }
                return guard.1;
            }
            is_windows_toasts_enabled()
        }
        #[cfg(not(target_os = "windows"))]
        {
            true
        }
    }

    /// Dispatches a native OS notification on a dedicated worker thread and listens
    /// for click activation to bring the window forward and open `target`.
    pub fn send(&self, title: &str, body: &str, target: NotificationTarget) {
        let clean_title = truncate(title.trim(), 100);
        let clean_body = truncate(body.trim(), 240);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        #[cfg(target_os = "windows")]
        let use_custom_aumid = self.aumid_registered;
        #[cfg(all(unix, not(target_os = "macos")))]
        let linux_icon = self.linux_icon_path.clone();

        std::thread::spawn(move || {
            #[cfg(target_os = "windows")]
            {
                match show_windows_toast(&clean_title, &clean_body, use_custom_aumid) {
                    Ok(handle) => {
                        info!("Dispatched OS notification: {}", clean_title);
                        listen_windows_activation(handle, target, tx, ctx);
                    }
                    Err(e) => warn!("Failed to dispatch OS notification: {}", e),
                }
            }

            #[cfg(all(unix, not(target_os = "macos")))]
            {
                let icon_str = linux_icon
                    .as_deref()
                    .and_then(|p| p.to_str())
                    .unwrap_or("moodle-desktop");
                match Notification::new()
                    .appname(APP_NAME)
                    .summary(&clean_title)
                    .body(&clean_body)
                    .icon(icon_str)
                    .action("default", "Open")
                    .timeout(notify_rust::Timeout::Milliseconds(6000))
                    .show()
                {
                    Ok(handle) => {
                        info!("Dispatched Linux desktop notification: {}", clean_title);
                        handle.wait_for_action(|action| {
                            if action == "default" {
                                let _ = tx.send(AppEvent::NotificationActivated(target.clone()));
                                ctx.request_repaint();
                            }
                        });
                    }
                    Err(e) => warn!("Failed to dispatch Linux notification: {}", e),
                }
            }

            #[cfg(target_os = "macos")]
            {
                let _ = (target, tx, ctx);
                match Notification::new()
                    .appname(APP_NAME)
                    .summary(&clean_title)
                    .body(&clean_body)
                    .sound_name("Ping")
                    .show()
                {
                    Ok(_) => info!("Dispatched macOS notification: {}", clean_title),
                    Err(e) => warn!("Failed to dispatch macOS notification: {}", e),
                }
            }
        });
    }

    /// Fires a test notification and verifies WinRT dispatch before returning.
    /// Clicking the test toast brings the app forward (or opens the first course if available).
    pub fn send_test(&self, site_name: &str, target: NotificationTarget) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            let enabled = is_windows_toasts_enabled();
            if let Ok(mut guard) = self.os_enabled_cache.lock() {
                *guard = (Instant::now(), enabled);
            }
            if !enabled {
                return Err(
                    "Windows notifications are turned OFF in Windows Settings. Click \"Open Settings\" and turn Notifications ON."
                        .to_string(),
                );
            }
        }

                let title = format!("{APP_NAME} · {site_name}");
        let body = "Notifications are active. Click a notification to jump straight into its course."
            .to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        #[cfg(target_os = "windows")]
        let use_custom_aumid = self.aumid_registered;
        #[cfg(all(unix, not(target_os = "macos")))]
        let linux_icon = self.linux_icon_path.clone();

        let (done_tx, done_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            #[cfg(target_os = "windows")]
            {
                match show_windows_toast(&title, &body, use_custom_aumid) {
                    Ok(handle) => {
                        let _ = done_tx.send(Ok(()));
                        listen_windows_activation(handle, target, tx, ctx);
                    }
                    Err(e) => {
                        let _ = done_tx.send(Err(e));
                    }
                }
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                let icon_str = linux_icon
                    .as_deref()
                    .and_then(|p| p.to_str())
                    .unwrap_or("moodle-desktop");
                match Notification::new()
                    .appname(APP_NAME)
                    .summary(&title)
                    .body(&body)
                    .icon(icon_str)
                    .action("default", "Open")
                    .timeout(notify_rust::Timeout::Milliseconds(6000))
                    .show()
                {
                    Ok(handle) => {
                        let _ = done_tx.send(Ok(()));
                        handle.wait_for_action(|action| {
                            if action == "default" {
                                let _ = tx.send(AppEvent::NotificationActivated(target.clone()));
                                ctx.request_repaint();
                            }
                        });
                    }
                    Err(e) => {
                        let _ = done_tx.send(Err(e.to_string()));
                    }
                }
            }
            #[cfg(target_os = "macos")]
            {
                let _ = (target, tx, ctx);
                let res = Notification::new()
                    .appname(APP_NAME)
                    .summary(&title)
                    .body(&body)
                    .sound_name("Ping")
                    .show()
                    .map(|_| ())
                    .map_err(|e| e.to_string());
                let _ = done_tx.send(res);
            }
        });

        done_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "Timed out dispatching OS notification".to_string())?
    }

    /// Processes polled Moodle alerts, messages, and upcoming deadlines, firing native OS toasts
    /// only for unseen items and routing clicks straight into the relevant course or chat.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_unseen_alerts(
        &self,
        storage: &StorageRepository,
        account_id: &str,
        site_name: &str,
        current_user_id: i64,
        settings: &AppSettings,
        courses: &[Course],
        course_sections: &HashMap<i64, Vec<CourseSection>>,
        notifications: &[PopupNotification],
        conversations: &[Conversation],
        upcoming_events: &[CalendarEvent],
        suppress_initial_flood: bool,
    ) {
        if settings.notifications_enabled {
            let mut fired = 0usize;
            for n in notifications {
                if n.read {
                    continue;
                }
                let key = format!("notif:{}", n.id);
                if storage.has_seen_alert(account_id, &key) {
                    continue;
                }
                let _ = storage.mark_alert_seen(account_id, &key);

                if !suppress_initial_flood && fired < 3 {
                    let title = if !n.subject.trim().is_empty() {
                        format!("{site_name} · {}", decode_moodle_text(&n.subject))
                    } else {
                        format!("{site_name} · New Notification")
                    };
                    let body = if !n.smallmessage.trim().is_empty() {
                        html_to_plain_text(&n.smallmessage)
                    } else {
                        html_to_plain_text(&n.text)
                    };
                    let link = resolve_notification_activity(n, courses, course_sections);
                    let target = if link.has_target() {
                        NotificationTarget::Activity(link)
                    } else {
                        NotificationTarget::NotificationsTab {
                            notification_id: n.id,
                            link: None,
                        }
                    };
                    self.send(&title, &body, target);
                    fired += 1;
                }
            }
        }

        if settings.message_notifications_enabled {
            let mut fired = 0usize;
            for conv in conversations {
                if conv.isread && conv.unreadcount == 0 {
                    continue;
                }
                let latest_msg = conv.messages.first();
                let msg_id = latest_msg.map(|m| m.id).unwrap_or(conv.unreadcount);
                let key = format!("msg:{}:{}", conv.id, msg_id);
                if storage.has_seen_alert(account_id, &key) {
                    continue;
                }
                let _ = storage.mark_alert_seen(account_id, &key);

                if !suppress_initial_flood && fired < 3 {
                    let sender = conv.display_name(current_user_id);
                    let preview = latest_msg
                        .map(|m| html_to_plain_text(&m.text))
                        .unwrap_or_else(|| format!("{} unread message(s)", conv.unreadcount.max(1)));
                    self.send(
                        &format!("Message from {sender}"),
                        &preview,
                        NotificationTarget::Conversation(conv.id),
                    );
                    fired += 1;
                }
            }
        }

        if settings.deadline_reminders_enabled {
            let now = Utc::now().timestamp();
            let mut fired = 0usize;
            for ev in upcoming_events {
                let due = if ev.timesort > 0 { ev.timesort } else { ev.timestart };
                let remaining = due - now;
                if remaining <= 0 {
                    continue;
                }

                let bucket = if remaining <= 3600 {
                    Some(("1h", "Due in under 1 hour"))
                } else if remaining <= 86400 {
                    Some(("24h", "Due within 24 hours"))
                } else {
                    None
                };

                if let Some((tag, label)) = bucket {
                    let key = format!("deadline:{}:{}", ev.id, tag);
                    if storage.has_seen_alert(account_id, &key) {
                        continue;
                    }
                    let _ = storage.mark_alert_seen(account_id, &key);

                    if !suppress_initial_flood && fired < 2 {
                        let course_name = ev
                            .course
                            .as_ref()
                            .map(|c| decode_moodle_text(&c.fullname))
                            .unwrap_or_else(|| site_name.to_string());
                        let target = match &ev.course {
                            Some(c) => {
                                let mut link = ev
                                    .url
                                    .as_deref()
                                    .and_then(parse_moodle_activity_url)
                                    .unwrap_or_default();
                                link.course_id = Some(c.id);
                                if link.modname.is_none() {
                                    link.modname = ev.modulename.clone();
                                }
                                NotificationTarget::Activity(link)
                            }
                            None => NotificationTarget::Home,
                        };
                        self.send(
                            &format!("{label}: {}", decode_moodle_text(&ev.name)),
                            &course_name,
                            target,
                        );
                        fired += 1;
                    }
                }
            }
        }
    }
}

/// Parses an internal Moodle URL (course, module activity, forum discussion, grades, messages)
/// into a structured [`MoodleActivityLink`] for in-app navigation.
pub fn parse_moodle_activity_url(url_str: &str) -> Option<MoodleActivityLink> {
    let parsed = url::Url::parse(url_str.trim()).ok()?;
    let path = parsed.path().to_ascii_lowercase();

    let query_i64 = |keys: &[&str]| -> Option<i64> {
        parsed
            .query_pairs()
            .find(|(k, _)| keys.iter().any(|key| k.eq_ignore_ascii_case(key)))
            .and_then(|(_, v)| v.parse::<i64>().ok())
    };

    // 1. Messages URL
    if path.contains("/message/") {
        return Some(MoodleActivityLink {
            modname: Some("messages".into()),
            ..Default::default()
        });
    }

    // 2. Gradebook URL (`/grade/report/user/index.php?id=<course_id>`)
    if path.contains("/grade/") {
        let course_id = query_i64(&["id", "course", "courseid"]);
        if course_id.is_some() {
            return Some(MoodleActivityLink {
                course_id,
                modname: Some("grades".into()),
                ..Default::default()
            });
        }
    }

    // 3. Direct course page (`/course/view.php?id=<course_id>`)
    if path.contains("/course/view.php") {
        let course_id = query_i64(&["id", "course", "courseid"]);
        if course_id.is_some() {
            return Some(MoodleActivityLink {
                course_id,
                ..Default::default()
            });
        }
    }

    // 4. Activity module URL (`/mod/<modname>/view.php?id=<cmid>` or `/mod/forum/discuss.php?d=<did>`)
    if let Some(mod_pos) = path.find("/mod/") {
        let after = &path[mod_pos + 5..];
        let modname = after.split('/').next().unwrap_or("").trim().to_string();
        if !modname.is_empty() {
            let course_id = query_i64(&["course", "courseid"]);
            if modname == "forum" && path.contains("discuss.php") {
                let discussion_id = query_i64(&["d", "discussion"]);
                let cmid = query_i64(&["cmid", "id"]);
                return Some(MoodleActivityLink {
                    course_id,
                    cmid,
                    modname: Some(modname),
                    discussion_id,
                    ..Default::default()
                });
            }

            let cmid = query_i64(&["cmid", "id"]);
            if cmid.is_some() || course_id.is_some() {
                return Some(MoodleActivityLink {
                    course_id,
                    cmid,
                    modname: Some(modname),
                    ..Default::default()
                });
            }
        }
    }

    None
}

/// Resolves a Moodle popup notification into the most specific in-app [`MoodleActivityLink`]
/// available (using `contexturl`, cached `course_sections`, `component`, and course title match).
pub fn resolve_notification_activity(
    notif: &PopupNotification,
    courses: &[Course],
    course_sections: &HashMap<i64, Vec<CourseSection>>,
) -> MoodleActivityLink {
    let mut link = notif
        .contexturl
        .as_deref()
        .and_then(parse_moodle_activity_url)
        .unwrap_or_default();

    if link.modname.is_none() {
        if let Some(stripped) = notif.component.strip_prefix("mod_") {
            if !stripped.is_empty() {
                link.modname = Some(stripped.to_string());
            }
        }
    }

    // Look up cached course_id & instance from already-loaded course sections if cmid is known
    if let Some(cmid) = link.cmid {
        if link.course_id.is_none() || link.instance.is_none() {
            for (cid, secs) in course_sections {
                for sec in secs {
                    if let Some(m) = sec.modules.iter().find(|m| m.id == cmid) {
                        link.course_id = Some(*cid);
                        link.instance = Some(m.instance);
                        if link.modname.is_none() {
                            link.modname = Some(m.modname.clone());
                        }
                        break;
                    }
                }
            }
        }
    }

    if link.course_id.is_none() {
        link.course_id = resolve_course_id_for_notification(notif, courses, course_sections);
    }

    link
}

/// Attempts to map a Moodle popup notification to its enrolled course ID
/// via `contexturl` (`/course/view.php?id=...`, `/mod/.../view.php?id=...`) or course title match.
pub fn resolve_course_id_for_notification(
    notif: &PopupNotification,
    courses: &[Course],
    course_sections: &HashMap<i64, Vec<CourseSection>>,
) -> Option<i64> {
    if let Some(url_str) = &notif.contexturl {
        if let Ok(parsed) = url::Url::parse(url_str) {
            let id_param = parsed
                .query_pairs()
                .find(|(k, _)| k == "id" || k == "course" || k == "courseid")
                .and_then(|(_, v)| v.parse::<i64>().ok());

            if parsed.path().contains("/course/view.php") {
                if let Some(cid) = id_param {
                    return Some(cid);
                }
            }

            if let Some(cmid) = id_param {
                for (cid, secs) in course_sections {
                    if secs
                        .iter()
                        .any(|s| s.modules.iter().any(|m| m.id == cmid || m.instance == cmid))
                    {
                        return Some(*cid);
                    }
                }
            }
        }
    }

    // Fallback: match course fullname or shortname inside subject / message / contexturlname
    let haystack = format!(
        "{} {} {} {}",
        decode_moodle_text(&notif.subject),
        decode_moodle_text(&notif.smallmessage),
        decode_moodle_text(&notif.text),
        notif
            .contexturlname
            .as_deref()
            .map(decode_moodle_text)
            .unwrap_or_default()
    )
    .to_lowercase();

    let mut best: Option<(usize, i64)> = None;
    for c in courses {
        let title = decode_moodle_text(c.title()).to_lowercase();
        let short = decode_moodle_text(&c.shortname).to_lowercase();
        for needle in [&title, &short] {
            if needle.len() >= 3 && haystack.contains(needle.as_str()) {
                if best.map(|(len, _)| needle.len() > len).unwrap_or(true) {
                    best = Some((needle.len(), c.id));
                }
            }
        }
    }
    best.map(|(_, id)| id)
}

#[cfg(target_os = "windows")]
fn is_windows_toasts_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let out = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\PushNotifications",
            "/v",
            "ToastEnabled",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let Ok(output) = out else {
        return true;
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    !stdout.contains("0x0")
}

#[cfg(target_os = "windows")]
fn register_windows_aumid(icon_path: Option<&Path>) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let key = format!(r"HKCU\Software\Classes\AppUserModelId\{WINDOWS_APP_ID}");
    let ok_name = std::process::Command::new("reg")
        .args([
            "add",
            &key,
            "/v",
            "DisplayName",
            "/t",
            "REG_SZ",
            "/d",
            APP_NAME,
            "/f",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if ok_name {
        if let Some(icon) = icon_path {
            let _ = std::process::Command::new("reg")
                .args([
                    "add",
                    &key,
                    "/v",
                    "IconUri",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &icon.to_string_lossy(),
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
    }
    ok_name
}

#[cfg(target_os = "windows")]
fn show_windows_toast(
    title: &str,
    body: &str,
    use_custom_aumid: bool,
) -> Result<notify_rust::NotificationHandle, String> {
    let try_send = |app_id: Option<&str>| -> Result<notify_rust::NotificationHandle, String> {
        let mut n = Notification::new();
        // Clean compact toast without an oversized bottom hero image;
        // the small app icon is supplied by Windows via the registered AUMID IconUri.
        n.summary(title)
            .body(body)
            .sound_name("Default")
            .timeout(notify_rust::Timeout::Milliseconds(6000));
        if let Some(id) = app_id {
            n.app_id(id);
        }
        n.show().map_err(|e| e.to_string())
    };

    if use_custom_aumid {
        if let Ok(handle) = try_send(Some(WINDOWS_APP_ID)) {
            return Ok(handle);
        }
    }

    try_send(None)
}

#[cfg(target_os = "windows")]
fn listen_windows_activation(
    handle: notify_rust::NotificationHandle,
    target: NotificationTarget,
    tx: Sender<AppEvent>,
    ctx: egui::Context,
) {
    use notify_rust::NotificationResponse;
    let _ = handle.wait_for_response(move |resp: &NotificationResponse| {
        if matches!(
            resp,
            NotificationResponse::Default | NotificationResponse::Action(_)
        ) {
            crate::core::tray::restore_main_window_native();
            let _ = tx.send(AppEvent::NotificationActivated(target));
            ctx.request_repaint();
        }
    });
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_course_id_from_contexturl() {
        let notif = PopupNotification {
            id: 1,
            subject: "New grade".into(),
            shortenedsubject: None,
            text: "".into(),
            fullmessage: "".into(),
            fullmessagehtml: "".into(),
            smallmessage: "".into(),
            component: "mod_assign".into(),
            eventtype: "assign_notification".into(),
            contexturl: Some("https://moodle.example.edu/course/view.php?id=77".into()),
            contexturlname: None,
            timecreated: 0,
            timecreatedpretty: None,
            read: false,
            userfromfullname: None,
        };
        assert_eq!(
            resolve_course_id_for_notification(&notif, &[], &HashMap::new()),
            Some(77)
        );

        let assign_link = parse_moodle_activity_url(
            "https://moodle.example.edu/mod/assign/view.php?id=512&action=view",
        )
        .unwrap();
        assert_eq!(assign_link.cmid, Some(512));
        assert_eq!(assign_link.modname.as_deref(), Some("assign"));

        let forum_link = parse_moodle_activity_url(
            "https://moodle.example.edu/mod/forum/discuss.php?d=88#p123",
        )
        .unwrap();
        assert_eq!(forum_link.modname.as_deref(), Some("forum"));
        assert_eq!(forum_link.discussion_id, Some(88));

        let grade_link = parse_moodle_activity_url(
            "https://moodle.example.edu/grade/report/user/index.php?id=19",
        )
        .unwrap();
        assert_eq!(grade_link.course_id, Some(19));
        assert_eq!(grade_link.modname.as_deref(), Some("grades"));
    }

    fn make_notif(
        component: &str,
        eventtype: &str,
        subject: &str,
        smallmessage: &str,
        contexturl: Option<&str>,
    ) -> PopupNotification {
        PopupNotification {
            id: 1,
            subject: subject.into(),
            shortenedsubject: None,
            text: String::new(),
            fullmessage: String::new(),
            fullmessagehtml: String::new(),
            smallmessage: smallmessage.into(),
            component: component.into(),
            eventtype: eventtype.into(),
            contexturl: contexturl.map(str::to_string),
            contexturlname: None,
            timecreated: 0,
            timecreatedpretty: None,
            read: false,
            userfromfullname: None,
        }
    }

    #[test]
    fn test_classify_notification_categories() {
        // Assignment graded -> Grades
        let graded = make_notif(
            "mod_assign",
            "assign_notification",
            "Prof. Elena Vance graded Lab 3: Balanced Search Trees",
            "Graded 96/100",
            Some("https://moodle.example.edu/mod/assign/view.php?id=3022"),
        );
        assert_eq!(classify_notification(&graded), NotificationCategory::Grades);

        // Moodle default feedback text -> Grades
        let feedback = make_notif(
            "mod_assign",
            "assign_notification",
            "Prof. Vance has posted some feedback on your assignment submission",
            "",
            Some("https://moodle.example.edu/mod/assign/view.php?id=3022"),
        );
        assert_eq!(
            classify_notification(&feedback),
            NotificationCategory::Grades
        );

        // Gradebook URL -> Grades
        let gradebook = make_notif(
            "moodle",
            "notices",
            "Course total updated",
            "",
            Some("https://moodle.example.edu/grade/report/user/index.php?id=101"),
        );
        assert_eq!(
            classify_notification(&gradebook),
            NotificationCategory::Grades
        );

        // Assignment submission receipt -> Assignments
        let assign_sub = make_notif(
            "mod_assign",
            "assign_notification",
            "You have made a submission for Lab 4",
            "Submission receipt",
            Some("https://moodle.example.edu/mod/assign/view.php?id=3012"),
        );
        assert_eq!(
            classify_notification(&assign_sub),
            NotificationCategory::Assignments
        );

        // Deadline reminder -> Deadlines
        let deadline = make_notif(
            "mod_assign",
            "due",
            "Deadline reminder: Lab 4 due tomorrow",
            "",
            Some("https://moodle.example.edu/mod/assign/view.php?id=3012"),
        );
        assert_eq!(
            classify_notification(&deadline),
            NotificationCategory::Deadlines
        );

        // Moodle 4.4+ quiz open soon -> Deadlines
        let quiz_soon = make_notif(
            "mod_quiz",
            "quiz_open_soon",
            "Quiz 3 opens soon",
            "",
            Some("https://moodle.example.edu/mod/quiz/view.php?id=3021"),
        );
        assert_eq!(
            classify_notification(&quiz_soon),
            NotificationCategory::Deadlines
        );

        // Quiz submission confirmation -> Quizzes
        let quiz_conf = make_notif(
            "mod_quiz",
            "confirmation",
            "Submission confirmation for Quiz 3",
            "",
            Some("https://moodle.example.edu/mod/quiz/view.php?id=3021"),
        );
        assert_eq!(
            classify_notification(&quiz_conf),
            NotificationCategory::Quizzes
        );

        // Forum post mentioning "graded" and "deadline" stays in Forums
        let forum_post = make_notif(
            "mod_forum",
            "posts",
            "Midterm graded & Lab 4 deadline extended",
            "Check your grades and updated deadline.",
            Some("https://moodle.example.edu/mod/forum/discuss.php?d=5101"),
        );
        assert_eq!(
            classify_notification(&forum_post),
            NotificationCategory::Forums
        );

        // Instant message -> Messages
        let msg = make_notif(
            "moodle",
            "instantmessage",
            "New message from Prof. Elena Vance",
            "Hi Alex!",
            Some("https://moodle.example.edu/message/index.php"),
        );
        assert_eq!(classify_notification(&msg), NotificationCategory::Messages);

        // Badge / system notice -> Other
        let badge = make_notif(
            "moodle",
            "badgerecipientnotice",
            "You have been awarded a new badge",
            "Algorithms Ace",
            None,
        );
        assert_eq!(classify_notification(&badge), NotificationCategory::Other);

        // Word-boundary check: "upgraded" must not trigger "graded"
        let sys_upgrade = make_notif(
            "moodle",
            "notices",
            "Site upgraded to Moodle 4.5",
            "Maintenance complete.",
            None,
        );
        assert_eq!(
            classify_notification(&sys_upgrade),
            NotificationCategory::Other
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_windows_winrt_toast_dispatch() {
        let res = show_windows_toast(
            "Moodle Test",
            "Compact WinRT toast verified.",
            true,
        );
        assert!(res.is_ok(), "WinRT toast call failed: {:?}", res);
    }
}
