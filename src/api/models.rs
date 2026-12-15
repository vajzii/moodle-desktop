use serde::{Deserialize, Deserializer, Serialize};

/// Helper to deserialize Moodle fields that may arrive as bool, int (0/1), or null.
fn de_bool_or_int<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Bool(b) => Ok(b),
        serde_json::Value::Number(n) => Ok(n.as_i64().unwrap_or(0) != 0),
        serde_json::Value::String(s) => Ok(s == "1" || s.eq_ignore_ascii_case("true")),
        _ => Ok(false),
    }
}

fn de_opt_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::String(s) if !s.is_empty() => Ok(Some(s)),
        serde_json::Value::Number(n) => Ok(Some(n.to_string())),
        _ => Ok(None),
    }
}

fn de_f64_opt<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => Ok(n.as_f64()),
        serde_json::Value::String(s) => Ok(s.parse::<f64>().ok()),
        _ => Ok(None),
    }
}

fn de_i64_default<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => Ok(n.as_i64().unwrap_or(0)),
        serde_json::Value::String(s) => Ok(s.parse::<i64>().unwrap_or(0)),
        serde_json::Value::Bool(b) => Ok(if b { 1 } else { 0 }),
        _ => Ok(0),
    }
}

/// Response item from `/lib/ajax/service.php?info=tool_mobile_get_public_config`
#[derive(Debug, Clone, Deserialize)]
pub struct AjaxResponse<T> {
    pub error: bool,
    pub data: Option<T>,
    pub exception: Option<MoodleException>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MoodleException {
    pub exception: Option<String>,
    pub errorcode: Option<String>,
    pub message: Option<String>,
}

/// Public config returned before authentication — tells the client site name,
/// whether Mobile Web Services are enabled, and what login type to use.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitePublicConfig {
    pub wwwroot: String,
    #[serde(default)]
    pub httpswwwroot: String,
    #[serde(default)]
    pub sitename: String,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub guestlogin: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub enablewebservices: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub enablemobilewebservice: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub maintenanceenabled: bool,
    #[serde(default)]
    pub maintenancemessage: String,
    /// 1 = via app (in-app username/password), 2 = via browser (SSO), 3 = via embedded browser
    #[serde(default = "default_login_type", deserialize_with = "de_i64_default")]
    pub typeoflogin: i64,
    #[serde(default)]
    pub launchurl: String,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub logourl: Option<String>,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub compactlogourl: Option<String>,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub authinstructions: String,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub showloginform: bool,
    #[serde(default)]
    pub identityproviders: Vec<IdentityProvider>,
}

fn default_login_type() -> i64 {
    1
}

impl SitePublicConfig {
    pub fn canonical_url(&self) -> &str {
        if !self.httpswwwroot.is_empty() {
            &self.httpswwwroot
        } else {
            &self.wwwroot
        }
    }

    pub fn login_mode_label(&self) -> &'static str {
        match self.typeoflogin {
            1 => "In-App Credentials",
            2 => "Browser SSO Login",
            3 => "Embedded Browser SSO",
            _ => "Standard Login",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityProvider {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub iconurl: String,
}

/// Response from `/login/token.php`.
#[derive(Debug, Clone, Deserialize)]
pub struct TokenResponse {
    pub token: Option<String>,
    pub privatetoken: Option<String>,
    pub error: Option<String>,
}

/// Response from `core_webservice_get_site_info`
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SiteInfo {
    #[serde(default)]
    pub sitename: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub firstname: String,
    #[serde(default)]
    pub lastname: String,
    #[serde(default)]
    pub fullname: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub userid: i64,
    #[serde(default)]
    pub siteurl: String,
    #[serde(default)]
    pub userpictureurl: String,
    #[serde(default)]
    pub release: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub siteid: i64,
}

/// Course model compatible with both `core_enrol_get_users_courses` and
/// `core_course_get_enrolled_courses_by_timeline_classification`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Course {
    pub id: i64,
    #[serde(default)]
    pub shortname: String,
    #[serde(default)]
    pub fullname: String,
    #[serde(default)]
    pub displayname: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub startdate: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub enddate: i64,
    #[serde(default, deserialize_with = "de_f64_opt")]
    pub progress: Option<f64>,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub completed: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub isfavourite: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub hidden: bool,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub courseimage: Option<String>,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub coursecategory: Option<String>,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub viewurl: Option<String>,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub lastaccess: i64,
}

impl Course {
    pub fn title(&self) -> &str {
        self.displayname
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.fullname)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct EnrolledCoursesResponse {
    #[serde(default)]
    pub courses: Vec<Course>,
}

/// Course section from `core_course_get_contents`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseSection {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub section: i64,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub modules: Vec<CourseModule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseModule {
    pub id: i64,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub instance: i64,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub modicon: Option<String>,
    #[serde(default)]
    pub modname: String,
    #[serde(default)]
    pub modplural: Option<String>,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub completion: i64,
    #[serde(default)]
    pub completiondata: Option<CompletionData>,
    #[serde(default)]
    pub contents: Vec<ModuleContent>,
    #[serde(default)]
    pub dates: Vec<ModuleDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseModuleSummary {
    #[serde(default, deserialize_with = "de_i64_default")]
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub course: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub instance: i64,
    #[serde(default)]
    pub modname: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CourseModuleResponse {
    pub cm: CourseModuleSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionData {
    #[serde(default, deserialize_with = "de_i64_default")]
    pub state: i64,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub isautomatic: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub uservisible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleDate {
    #[serde(default)]
    pub label: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleContent {
    #[serde(rename = "type", default)]
    pub content_type: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub filepath: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub filesize: i64,
    #[serde(default)]
    pub fileurl: Option<String>,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timemodified: i64,
    #[serde(default)]
    pub mimetype: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
}

/// Assignments from `mod_assign_get_assignments`
#[derive(Debug, Clone, Deserialize)]
pub struct AssignmentsResponse {
    #[serde(default)]
    pub courses: Vec<AssignmentCourse>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssignmentCourse {
    #[serde(default)]
    pub assignments: Vec<Assignment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Assignment {
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub cmid: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub course: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub intro: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub duedate: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub allowsubmissionsfromdate: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub grade: i64,
    #[serde(default)]
    pub introattachments: Vec<IntroAttachment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntroAttachment {
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub fileurl: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub filesize: i64,
    #[serde(default)]
    pub mimetype: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionStatusResponse {
    pub lastattempt: Option<SubmissionAttempt>,
    pub feedback: Option<SubmissionFeedback>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionAttempt {
    pub submission: Option<SubmissionInfo>,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub canedit: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub cansubmit: bool,
    #[serde(default)]
    pub gradingstatus: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionInfo {
    #[serde(default)]
    pub status: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timemodified: i64,
    #[serde(default)]
    pub plugins: Vec<SubmissionPlugin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionPlugin {
    #[serde(rename = "type", default)]
    pub plugin_type: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub fileareas: Vec<SubmissionFileArea>,
    #[serde(default)]
    pub editorfields: Vec<SubmissionEditorField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionFileArea {
    #[serde(default)]
    pub area: String,
    #[serde(default)]
    pub files: Vec<SubmittedFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmittedFile {
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub fileurl: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub filesize: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timemodified: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionEditorField {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
}

/// Response item from `/webservice/upload.php`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadedFileResponse {
    #[serde(default, deserialize_with = "de_i64_default")]
    pub itemid: i64,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub filepath: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionFeedback {
    #[serde(default)]
    pub gradefordisplay: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub gradeddate: i64,
    #[serde(default)]
    pub plugins: Vec<SubmissionPlugin>,
}

/// Response from `tool_mobile_get_content` (used by Moodle Mobile for Attendance & third-party plugins)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MobilePluginContent {
    #[serde(default)]
    pub templates: Vec<MobileTemplate>,
    #[serde(default)]
    pub otherdata: serde_json::Value,
    #[serde(default)]
    pub files: Vec<ModuleContent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobileTemplate {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub html: String,
}

/// Session from `mod_attendance_get_sessions` (if accessible)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceSession {
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub sessdate: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub duration: i64,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub statuses: Vec<AttendanceStatusDef>,
    #[serde(default)]
    pub attendance_log: Vec<AttendanceLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceStatusDef {
    pub id: i64,
    #[serde(default)]
    pub acronym: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceLogEntry {
    #[serde(default, deserialize_with = "de_i64_default")]
    pub studentid: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub statusid: i64,
    #[serde(default)]
    pub remarks: String,
}

/// Page activity from `mod_page_get_pages_by_courses`
#[derive(Debug, Clone, Deserialize)]
pub struct PagesResponse {
    #[serde(default)]
    pub pages: Vec<PageModule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageModule {
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub coursemodule: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub intro: String,
    #[serde(default)]
    pub content: String,
}

/// Quiz activity from `mod_quiz_get_quizzes_by_courses`
#[derive(Debug, Clone, Deserialize)]
pub struct QuizzesResponse {
    #[serde(default)]
    pub quizzes: Vec<QuizModule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizModule {
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub coursemodule: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub intro: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timeopen: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timeclose: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timelimit: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub attempts: i64,
    #[serde(default, deserialize_with = "de_f64_opt")]
    pub grade: Option<f64>,
    #[serde(default, deserialize_with = "de_f64_opt")]
    pub sumgrades: Option<f64>,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub hasfeedback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuizAccessInfo {
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub canattempt: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub canreviewmyattempts: bool,
    #[serde(default)]
    pub accessrules: Vec<String>,
    #[serde(default)]
    pub preventaccessreasons: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuizAttemptsResponse {
    #[serde(default)]
    pub attempts: Vec<QuizAttempt>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuizAttempt {
    #[serde(default, deserialize_with = "de_i64_default")]
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub quiz: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub userid: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub attempt: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub uniqueid: i64,
    #[serde(default)]
    pub layout: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub currentpage: i64,
    #[serde(default)]
    pub state: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timestart: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timefinish: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timemodified: i64,
    #[serde(default, deserialize_with = "de_f64_opt")]
    pub sumgrades: Option<f64>,
}

impl QuizAttempt {
    /// Computes total number of pages from Moodle's comma-separated layout string (0 denotes page breaks).
    pub fn total_pages(&self) -> i64 {
        let breaks = self
            .layout
            .split(',')
            .filter(|tok| tok.trim() == "0")
            .count() as i64;
        breaks.max(1)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuizStartAttemptResponse {
    pub attempt: QuizAttempt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizAttemptDataResponse {
    pub attempt: QuizAttempt,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub nextpage: i64,
    #[serde(default)]
    pub questions: Vec<QuizQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizQuestion {
    #[serde(default, deserialize_with = "de_i64_default")]
    pub slot: i64,
    #[serde(rename = "type", default)]
    pub question_type: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub page: i64,
    #[serde(default)]
    pub html: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub sequencecheck: i64,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub number: Option<String>,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub state: Option<String>,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "de_opt_string")]
    pub mark: Option<String>,
    #[serde(default, deserialize_with = "de_f64_opt")]
    pub maxmark: Option<f64>,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub flagged: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuizProcessAttemptResponse {
    #[serde(default)]
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizAttemptReviewResponse {
    #[serde(default, deserialize_with = "de_opt_string")]
    pub grade: Option<String>,
    pub attempt: QuizAttempt,
    #[serde(default)]
    pub questions: Vec<QuizQuestion>,
    #[serde(default)]
    pub additionaldata: Vec<QuizAdditionalData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizAdditionalData {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
}

/// Forum models
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Forum {
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub cmid: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub intro: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForumDiscussionsResponse {
    #[serde(default)]
    pub discussions: Vec<ForumDiscussion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForumDiscussion {
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub discussion: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub userfullname: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timemodified: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub numreplies: i64,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub pinned: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForumPostsResponse {
    #[serde(default)]
    pub posts: Vec<ForumPost>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForumPost {
    pub id: i64,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub message: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timecreated: i64,
    pub author: Option<ForumPostAuthor>,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub parentid: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForumPostAuthor {
    #[serde(default)]
    pub fullname: String,
}

/// Grades from `gradereport_user_get_grade_items`
#[derive(Debug, Clone, Deserialize)]
pub struct GradeItemsResponse {
    #[serde(default)]
    pub usergrades: Vec<UserGrades>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserGrades {
    #[serde(default)]
    pub gradeitems: Vec<GradeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeItem {
    pub id: i64,
    #[serde(default)]
    pub itemname: Option<String>,
    #[serde(default)]
    pub itemtype: String,
    #[serde(default)]
    pub itemmodule: Option<String>,
    #[serde(default)]
    pub gradeformatted: Option<String>,
    #[serde(default)]
    pub grademin: Option<f64>,
    #[serde(default)]
    pub grademax: Option<f64>,
    #[serde(default)]
    pub percentageformatted: Option<String>,
    #[serde(default)]
    pub feedback: Option<String>,
    #[serde(default)]
    pub weightformatted: Option<String>,
}

/// Calendar events from `core_calendar_get_action_events_by_timesort`
#[derive(Debug, Clone, Deserialize)]
pub struct ActionEventsResponse {
    #[serde(default)]
    pub events: Vec<CalendarEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub modulename: Option<String>,
    #[serde(default)]
    pub eventtype: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timestart: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timesort: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timeduration: i64,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub overdue: bool,
    #[serde(default)]
    pub url: Option<String>,
    pub course: Option<CalendarEventCourse>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEventCourse {
    pub id: i64,
    #[serde(default)]
    pub fullname: String,
    #[serde(default)]
    pub shortname: String,
}

/// Notifications from `message_popup_get_popup_notifications`
#[derive(Debug, Clone, Deserialize)]
pub struct PopupNotificationsResponse {
    #[serde(default)]
    pub notifications: Vec<PopupNotification>,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub unreadcount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PopupNotification {
    pub id: i64,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub shortenedsubject: Option<String>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub fullmessage: String,
    #[serde(default)]
    pub fullmessagehtml: String,
    #[serde(default)]
    pub smallmessage: String,
    #[serde(default)]
    pub component: String,
    #[serde(default)]
    pub eventtype: String,
    #[serde(default)]
    pub contexturl: Option<String>,
    #[serde(default)]
    pub contexturlname: Option<String>,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timecreated: i64,
    #[serde(default)]
    pub timecreatedpretty: Option<String>,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub read: bool,
    #[serde(default)]
    pub userfromfullname: Option<String>,
}

/// Messaging models (`core_message_get_conversations` / `core_message_get_conversation_messages`)
#[derive(Debug, Clone, Deserialize)]
pub struct ConversationsResponse {
    #[serde(default)]
    pub conversations: Vec<Conversation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub subname: Option<String>,
    #[serde(rename = "type", default, deserialize_with = "de_i64_default")]
    pub conv_type: i64,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub isfavourite: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub ismuted: bool,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub isread: bool,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub unreadcount: i64,
    #[serde(default)]
    pub members: Vec<ConversationMember>,
    #[serde(default)]
    pub messages: Vec<ConversationMessage>,
}

impl Conversation {
    pub fn display_name(&self, current_user_id: i64) -> String {
        if let Some(name) = &self.name {
            if !name.trim().is_empty() {
                return name.clone();
            }
        }
        if let Some(other) = self.members.iter().find(|m| m.id != current_user_id) {
            if !other.fullname.is_empty() {
                return other.fullname.clone();
            }
        }
        if let Some(first) = self.members.first() {
            if !first.fullname.is_empty() {
                return first.fullname.clone();
            }
        }
        format!("Conversation #{}", self.id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationMember {
    pub id: i64,
    #[serde(default)]
    pub fullname: String,
    #[serde(default)]
    pub profileimageurl: Option<String>,
    #[serde(default, deserialize_with = "de_bool_or_int")]
    pub isonline: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConversationMessagesResponse {
    #[serde(default)]
    pub messages: Vec<ConversationMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationMessage {
    pub id: i64,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub useridfrom: i64,
    #[serde(default)]
    pub text: String,
    #[serde(default, deserialize_with = "de_i64_default")]
    pub timecreated: i64,
}
