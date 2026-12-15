//! Typed asynchronous event bus carrying background Moodle API responses back to the UI thread.

use std::path::PathBuf;

use crate::api::{
    Assignment, AttendanceSession, CalendarEvent, Conversation, ConversationMessage, Course,
    CourseSection, Forum, ForumDiscussion, ForumPost, GradeItem, MobilePluginContent, PageModule,
    PopupNotification, QuizAccessInfo, QuizAttempt, QuizAttemptDataResponse,
    QuizAttemptReviewResponse, QuizModule, SiteInfo, SitePublicConfig, SubmissionStatusResponse,
};
use crate::core::notifications::{MoodleActivityLink, NotificationTarget};
use crate::core::{SavedAccount, UpdateRelease};

/// Events delivered from background Tokio tasks and file dialogs to [`crate::app::MoodleDesktopApp`].
pub enum AppEvent {
    SiteVerified(Result<SitePublicConfig, String>),
    AuthCompleted(Result<(SavedAccount, SiteInfo), String>),
    SiteInfoLoaded(Result<SiteInfo, String>),
    CoursesLoaded(Result<Vec<Course>, String>),
    RecentCoursesLoaded(Result<Vec<Course>, String>),
    TimelineLoaded(Result<Vec<CalendarEvent>, String>),
    CourseContentLoaded {
        course_id: i64,
        sections: Result<Vec<CourseSection>, String>,
        assignments: Result<Vec<Assignment>, String>,
        forums: Result<Vec<Forum>, String>,
        grades: Result<Vec<GradeItem>, String>,
        pages: Result<Vec<PageModule>, String>,
        quizzes: Result<Vec<QuizModule>, String>,
    },
    ModuleActivityLoaded {
        cmid: i64,
        mobile_content: Option<MobilePluginContent>,
        attendance_sessions: Vec<AttendanceSession>,
        error: Option<String>,
    },
    AssignmentStatusLoaded {
        assign_id: i64,
        result: Result<SubmissionStatusResponse, String>,
    },
    AssignmentFilesPicked {
        assign_id: i64,
        files: Vec<PathBuf>,
    },
    AssignmentUploaded {
        assign_id: i64,
        result: Result<(), String>,
    },
    AssignmentFinalized {
        assign_id: i64,
        result: Result<(), String>,
    },
    ForumDiscussionsLoaded {
        forum_id: i64,
        result: Result<Vec<ForumDiscussion>, String>,
    },
    DiscussionPostsLoaded {
        discussion_id: i64,
        result: Result<Vec<ForumPost>, String>,
    },
    ForumReplySent {
        discussion_id: i64,
        result: Result<(), String>,
    },
    CompletionToggled {
        course_id: i64,
        result: Result<(), String>,
    },
    NotificationsLoaded {
        result: Result<(Vec<PopupNotification>, i64), String>,
        from_background_poll: bool,
    },
    NotificationMarkedRead(Result<(), String>),
    ConversationsLoaded {
        result: Result<Vec<Conversation>, String>,
        from_background_poll: bool,
    },
    ConversationMessagesLoaded {
        conversation_id: i64,
        result: Result<Vec<ConversationMessage>, String>,
    },
    MessageSent {
        conversation_id: i64,
        result: Result<(), String>,
    },
    FileDownloaded {
        filename: String,
        path: PathBuf,
        open_after: bool,
        result: Result<(), String>,
    },
    ImagePreviewLoaded {
        request_id: u64,
        result: Result<(Vec<u8>, usize, usize), String>,
    },
    /// Emitted when the user clicks a Windows/OS desktop toast notification.
    NotificationActivated(NotificationTarget),
    /// Emitted after resolving a `cmid` via `core_course_get_course_module` for in-app deep linking.
    ActivityLinkResolved(Result<MoodleActivityLink, String>),
    /// Native interactive quiz events
    QuizOverviewLoaded {
        quiz_id: i64,
        access_info: Result<QuizAccessInfo, String>,
        attempts: Result<Vec<QuizAttempt>, String>,
    },
    QuizSessionOpened {
        quiz: QuizModule,
        web_url: Option<String>,
        result: Result<QuizAttemptDataResponse, String>,
    },
    QuizPageLoaded {
        result: Result<QuizAttemptDataResponse, String>,
        saved_only: bool,
    },
    QuizAttemptFinished {
        quiz_id: i64,
        attempt_id: i64,
        quiz_name: String,
        web_url: Option<String>,
        result: Result<String, String>,
    },
    QuizReviewLoaded {
        quiz_name: String,
        web_url: Option<String>,
        result: Result<QuizAttemptReviewResponse, String>,
    },
    /// In-app GitHub Releases auto-updater events
    UpdateCheckCompleted {
        result: Result<Option<UpdateRelease>, String>,
        manual: bool,
    },
    UpdateDownloaded {
        version: String,
        result: Result<(PathBuf, bool), String>,
    },
}
