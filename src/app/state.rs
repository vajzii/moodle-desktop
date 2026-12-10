//! Encapsulated in-memory Moodle workspace state with offline cache hydration.

use std::collections::HashMap;

use crate::api::{
    Assignment, CalendarEvent, Conversation, ConversationMessage, Course, CourseSection, Forum,
    ForumDiscussion, ForumPost, GradeItem, PageModule, PopupNotification, QuizModule, SiteInfo,
    SubmissionStatusResponse,
};
use crate::core::{SavedAccount, StorageRepository};
use crate::ui::courses::ActivityDetailData;
use crate::ui::quiz_view::QuizOverviewData;

/// Holds all Moodle domain collections for the currently active account.
#[derive(Default)]
pub struct WorkspaceState {
    pub site_info: SiteInfo,
    pub courses: Vec<Course>,
    pub recent_courses: Vec<Course>,
    pub timeline_events: Vec<CalendarEvent>,
    pub course_sections: HashMap<i64, Vec<CourseSection>>,
    pub course_assignments: HashMap<i64, Vec<Assignment>>,
    pub assignment_statuses: HashMap<i64, SubmissionStatusResponse>,
    pub course_forums: HashMap<i64, Vec<Forum>>,
    pub forum_discussions: HashMap<i64, Vec<ForumDiscussion>>,
    pub discussion_posts: HashMap<i64, Vec<ForumPost>>,
    pub course_grades: HashMap<i64, Vec<GradeItem>>,
    pub course_pages: HashMap<i64, Vec<PageModule>>,
    pub course_quizzes: HashMap<i64, Vec<QuizModule>>,
    pub quiz_overviews: HashMap<i64, QuizOverviewData>,
    pub activity_details: HashMap<i64, ActivityDetailData>,
    pub notifications: Vec<PopupNotification>,
    pub unread_notifications: i64,
    pub conversations: Vec<Conversation>,
    pub conversation_messages: HashMap<i64, Vec<ConversationMessage>>,
}

impl WorkspaceState {
    /// Resets transient per-course data and hydrates top-level lists from local `redb` cache
    /// so the UI opens instantaneously even offline.
    pub fn hydrate_for_account(&mut self, account: &SavedAccount, storage: &StorageRepository) {
        let id = &account.id;
        self.courses = storage.load_cache(id, "courses").unwrap_or_default();
        self.recent_courses = storage.load_cache(id, "recent_courses").unwrap_or_default();
        self.timeline_events = storage.load_cache(id, "timeline").unwrap_or_default();
        self.notifications = storage.load_cache(id, "notifications").unwrap_or_default();
        self.unread_notifications = self.notifications.iter().filter(|n| !n.read).count() as i64;
        self.conversations = storage.load_cache(id, "conversations").unwrap_or_default();

        self.clear_transient_details();

        self.site_info = SiteInfo {
            sitename: account.site_name.clone(),
            username: account.username.clone(),
            fullname: account.fullname.clone(),
            userid: account.user_id,
            siteurl: account.site_url.clone(),
            userpictureurl: account.user_picture_url.clone(),
            ..Default::default()
        };
    }

    pub fn clear_transient_details(&mut self) {
        self.course_sections.clear();
        self.course_assignments.clear();
        self.assignment_statuses.clear();
        self.course_forums.clear();
        self.forum_discussions.clear();
        self.discussion_posts.clear();
        self.course_grades.clear();
        self.course_pages.clear();
        self.course_quizzes.clear();
        self.quiz_overviews.clear();
        self.activity_details.clear();
        self.conversation_messages.clear();
    }

    /// Computes total unread message count across all conversations.
    pub fn unread_messages_count(&self) -> i64 {
        self.conversations
            .iter()
            .map(|c| {
                if c.unreadcount > 0 {
                    c.unreadcount
                } else if !c.isread {
                    1
                } else {
                    0
                }
            })
            .sum()
    }
}
