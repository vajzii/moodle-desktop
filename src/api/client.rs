use std::path::Path;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::models::*;

/// Normalize user-entered site URLs like `moodle.vsemba.sk` or `https://moodle.vsemba.sk/`
/// into a clean base URL (`https://moodle.vsemba.sk`).
pub fn normalize_site_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(anyhow!("Please enter a Moodle site URL"));
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.starts_with("localhost") || trimmed.starts_with("127.0.0.1") {
        format!("http://{trimmed}")
    } else {
        format!("https://{trimmed}")
    };

    let parsed = url::Url::parse(&with_scheme).context("Invalid Moodle URL format")?;
    if parsed.host_str().is_none() {
        return Err(anyhow!("Invalid Moodle URL: missing host"));
    }
    Ok(with_scheme.trim_end_matches('/').to_string())
}

#[derive(Debug, Clone)]
pub struct MoodleClient {
    http: Client,
    pub base_url: String,
    pub token: String,
}

/// Official Moodle Mobile Android/WebView User-Agent (avoids custom non-standard client tags).
const MOODLE_MOBILE_UA: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36 MoodleMobile 4.5.0";

impl MoodleClient {
    pub fn build_http() -> Result<Client> {
        let mut default_headers = reqwest::header::HeaderMap::new();
        default_headers.insert(
            reqwest::header::ACCEPT,
            reqwest::header::HeaderValue::from_static("application/json, text/plain, */*"),
        );
        default_headers.insert(
            reqwest::header::ACCEPT_LANGUAGE,
            reqwest::header::HeaderValue::from_static("en-US,en;q=0.9"),
        );
        Client::builder()
            .user_agent(MOODLE_MOBILE_UA)
            .default_headers(default_headers)
            .timeout(Duration::from_secs(25))
            .connect_timeout(Duration::from_secs(12))
            .build()
            .context("Failed to create HTTP client")
    }

    pub fn new(base_url: String, token: String) -> Result<Self> {
        Ok(Self {
            http: Self::build_http()?,
            base_url: base_url.trim_end_matches('/').to_string(),
            token,
        })
    }

    /// Queries `/lib/ajax/service.php?info=tool_mobile_get_public_config` just like
    /// the official Moodle Mobile app when the user enters a site URL.
    pub async fn fetch_public_config(raw_url: &str) -> Result<SitePublicConfig> {
        let base_url = normalize_site_url(raw_url)?;
        let http = Self::build_http()?;
        let endpoint = format!(
            "{base_url}/lib/ajax/service.php?info=tool_mobile_get_public_config"
        );
        let payload = serde_json::json!([
            {
                "index": 0,
                "methodname": "tool_mobile_get_public_config",
                "args": {}
            }
        ]);

        let resp = http
            .post(&endpoint)
            .json(&payload)
            .send()
            .await
            .with_context(|| format!("Could not reach {base_url}"))?;

        if !resp.status().is_success() {
            return Err(anyhow!(
                "Server returned HTTP {} for {}",
                resp.status(),
                base_url
            ));
        }

        let items: Vec<AjaxResponse<SitePublicConfig>> = resp
            .json()
            .await
            .context("This URL does not appear to be a Moodle site with mobile config support")?;

        let first = items
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("Empty public config response from Moodle server"))?;

        if first.error {
            let msg = first
                .exception
                .and_then(|e| e.message)
                .unwrap_or_else(|| "Moodle returned an error fetching public config".into());
            return Err(anyhow!(msg));
        }

        let config = first
            .data
            .ok_or_else(|| anyhow!("Missing site config data from Moodle server"))?;

        if !config.enablemobilewebservice {
            return Err(anyhow!(
                "{} has Moodle Mobile web services disabled by its administrator.",
                if config.sitename.is_empty() {
                    &base_url
                } else {
                    &config.sitename
                }
            ));
        }

        Ok(config)
    }

    /// Authenticates with username & password via `/login/token.php?service=moodle_mobile_app`.
    pub async fn login_with_password(
        base_url: &str,
        username: &str,
        password: &str,
    ) -> Result<(String, Option<String>)> {
        let base_url = normalize_site_url(base_url)?;
        let http = Self::build_http()?;
        let endpoint = format!("{base_url}/login/token.php");

        let resp = http
            .post(&endpoint)
            .form(&[
                ("username", username.trim()),
                ("password", password),
                ("service", "moodle_mobile_app"),
            ])
            .send()
            .await
            .context("Network error while signing in")?;

        let status = resp.status();
        let text = resp.text().await.context("Failed to read login response")?;
        if !status.is_success() {
            return Err(anyhow!("Login failed (HTTP {status})"));
        }

        let parsed: TokenResponse =
            serde_json::from_str(&text).context("Unexpected response from Moodle login endpoint")?;

        if let Some(err) = parsed.error {
            return Err(anyhow!(err));
        }

        let token = parsed
            .token
            .filter(|t| !t.is_empty())
            .ok_or_else(|| anyhow!("No authentication token returned by Moodle"))?;

        Ok((token, parsed.privatetoken))
    }

    /// Builds the browser SSO launch URL for Moodle sites with `typeoflogin == 2 || 3`.
    pub fn build_sso_launch_url(config: &SitePublicConfig) -> String {
        let passport = uuid::Uuid::new_v4().to_string();
        let launch = if !config.launchurl.is_empty() {
            config.launchurl.clone()
        } else {
            format!("{}/admin/tool/mobile/launch.php", config.canonical_url())
        };
        format!(
            "{launch}?service=moodle_mobile_app&passport={}&urlscheme=moodlemobile",
            urlencoding::encode(&passport)
        )
    }

    /// Core REST caller for `/webservice/rest/server.php`.
    pub async fn call<T: DeserializeOwned>(
        &self,
        wsfunction: &str,
        params: &[(&str, String)],
    ) -> Result<T> {
        let val = self.call_raw(wsfunction, params).await?;
        serde_json::from_value(val).with_context(|| {
            format!("Failed to deserialize Moodle response for `{wsfunction}`")
        })
    }

    pub async fn call_raw(
        &self,
        wsfunction: &str,
        params: &[(&str, String)],
    ) -> Result<Value> {
        let endpoint = format!("{}/webservice/rest/server.php", self.base_url);
        let mut form: Vec<(String, String)> = Vec::with_capacity(params.len() + 3);
        form.push(("wstoken".into(), self.token.clone()));
        form.push(("wsfunction".into(), wsfunction.into()));
        form.push(("moodlewsrestformat".into(), "json".into()));
        for (k, v) in params {
            form.push(((*k).to_string(), v.clone()));
        }

        let resp = self
            .http
            .post(&endpoint)
            .form(&form)
            .send()
            .await
            .with_context(|| format!("Network error calling `{wsfunction}`"))?;

        if !resp.status().is_success() {
            return Err(anyhow!(
                "Moodle API `{wsfunction}` returned HTTP {}",
                resp.status()
            ));
        }

        let val: Value = resp
            .json()
            .await
            .with_context(|| format!("Invalid JSON from `{wsfunction}`"))?;

        if let Some(obj) = val.as_object() {
            if obj.contains_key("exception") && obj.contains_key("message") {
                let msg = obj
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Moodle Web Service error");
                let code = obj
                    .get("errorcode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                return Err(anyhow!("{msg} ({code})"));
            }
        }

        Ok(val)
    }

    pub async fn get_site_info(&self) -> Result<SiteInfo> {
        self.call("core_webservice_get_site_info", &[]).await
    }

    pub async fn get_courses_by_classification(
        &self,
        classification: &str,
        user_id: i64,
    ) -> Result<Vec<Course>> {
        let res: Result<EnrolledCoursesResponse> = self
            .call(
                "core_course_get_enrolled_courses_by_timeline_classification",
                &[
                    ("classification", classification.to_string()),
                    ("limit", "0".to_string()),
                    ("offset", "0".to_string()),
                    ("sort", "fullname".to_string()),
                ],
            )
            .await;

        match res {
            Ok(data) => Ok(data.courses),
            Err(_) if classification == "all" || classification == "inprogress" => {
                // Fallback for older Moodle installations
                self.call(
                    "core_enrol_get_users_courses",
                    &[("userid", user_id.to_string())],
                )
                .await
            }
            Err(e) => Err(e),
        }
    }

    pub async fn get_recent_courses(&self, user_id: i64) -> Result<Vec<Course>> {
        self.call(
            "core_course_get_recent_courses",
            &[
                ("userid", user_id.to_string()),
                ("limit", "8".to_string()),
            ],
        )
        .await
    }

    pub async fn get_course_contents(&self, course_id: i64) -> Result<Vec<CourseSection>> {
        self.call(
            "core_course_get_contents",
            &[("courseid", course_id.to_string())],
        )
        .await
    }

    /// Resolves a course module ID (`cmid`, e.g. from `/mod/assign/view.php?id=<cmid>`)
    /// into its parent course ID, module type, and activity instance ID.
    pub async fn get_course_module(&self, cmid: i64) -> Result<CourseModuleSummary> {
        let resp: CourseModuleResponse = self
            .call(
                "core_course_get_course_module",
                &[("cmid", cmid.to_string())],
            )
            .await?;
        Ok(resp.cm)
    }

    pub async fn update_manual_completion(&self, cmid: i64, completed: bool) -> Result<()> {
        let _: Value = self
            .call_raw(
                "core_completion_update_activity_completion_status_manually",
                &[
                    ("cmid", cmid.to_string()),
                    ("completed", if completed { "1" } else { "0" }.to_string()),
                ],
            )
            .await?;
        Ok(())
    }

    pub async fn get_course_assignments(&self, course_id: i64) -> Result<Vec<Assignment>> {
        let resp: AssignmentsResponse = self
            .call(
                "mod_assign_get_assignments",
                &[("courseids[0]", course_id.to_string())],
            )
            .await?;
        Ok(resp
            .courses
            .into_iter()
            .flat_map(|c| c.assignments)
            .collect())
    }

    pub async fn get_assignment_status(&self, assign_id: i64) -> Result<SubmissionStatusResponse> {
        self.call(
            "mod_assign_get_submission_status",
            &[("assignid", assign_id.to_string())],
        )
        .await
    }

    /// Uploads a local file to Moodle's user draft file area via `/webservice/upload.php`.
    /// Pass `existing_itemid = 0` for the first file, and reuse the returned `itemid` for additional files.
    pub async fn upload_draft_file(
        &self,
        file_path: &Path,
        existing_itemid: i64,
    ) -> Result<UploadedFileResponse> {
        let filename = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| anyhow!("Invalid file name"))?
            .to_string();

        let bytes = tokio::fs::read(file_path)
            .await
            .with_context(|| format!("Failed to read local file {}", file_path.display()))?;

        let file_part = reqwest::multipart::Part::bytes(bytes).file_name(filename.clone());
        let form = reqwest::multipart::Form::new()
            .text("token", self.token.clone())
            .text("filearea", "draft")
            .text("itemid", existing_itemid.to_string())
            .text("filepath", "/")
            .part("file_1", file_part);

        let endpoint = format!("{}/webservice/upload.php", self.base_url);
        let resp = self
            .http
            .post(&endpoint)
            .multipart(form)
            .send()
            .await
            .context("Network error uploading file to Moodle")?;

        if !resp.status().is_success() {
            return Err(anyhow!("Upload failed with HTTP {}", resp.status()));
        }

        let val: Value = resp
            .json()
            .await
            .context("Unexpected response from Moodle upload endpoint")?;

        if let Some(obj) = val.as_object() {
            if let Some(err) = obj.get("error").and_then(|v| v.as_str()) {
                return Err(anyhow!("Moodle upload error: {err}"));
            }
            if let Some(msg) = obj.get("message").and_then(|v| v.as_str()) {
                return Err(anyhow!("Moodle upload error: {msg}"));
            }
        }

        let items: Vec<UploadedFileResponse> = serde_json::from_value(val)
            .context("Failed to parse Moodle upload response")?;

        items
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("Moodle did not return uploaded file metadata"))
    }

    /// Saves uploaded draft files and/or online text to an assignment submission.
    pub async fn save_assignment_submission(
        &self,
        assign_id: i64,
        draft_itemid: Option<i64>,
        online_text: Option<&str>,
    ) -> Result<()> {
        let mut params: Vec<(&str, String)> = vec![("assignmentid", assign_id.to_string())];
        if let Some(itemid) = draft_itemid {
            params.push(("plugindata[files_filemanager]", itemid.to_string()));
        }
        if let Some(text) = online_text {
            if !text.trim().is_empty() {
                params.push(("plugindata[onlinetext_editor][text]", text.to_string()));
                params.push(("plugindata[onlinetext_editor][format]", "1".to_string()));
                params.push(("plugindata[onlinetext_editor][itemid]", "0".to_string()));
            }
        }

        let val = self.call_raw("mod_assign_save_submission", &params).await?;
        if let Some(arr) = val.as_array() {
            if let Some(first_warn) = arr.first().and_then(|v| v.get("message")).and_then(|m| m.as_str()) {
                return Err(anyhow!("{first_warn}"));
            }
        }
        Ok(())
    }

    /// Finalizes a draft submission for grading (equivalent to clicking "Submit assignment").
    pub async fn submit_assignment_for_grading(&self, assign_id: i64) -> Result<()> {
        let val = self
            .call_raw(
                "mod_assign_submit_for_grading",
                &[
                    ("assignmentid", assign_id.to_string()),
                    ("acceptsubmissionstatement", "1".to_string()),
                ],
            )
            .await?;
        if let Some(arr) = val.as_array() {
            if let Some(first_warn) = arr.first().and_then(|v| v.get("message")).and_then(|m| m.as_str()) {
                return Err(anyhow!("{first_warn}"));
            }
        }
        Ok(())
    }

    pub async fn get_course_forums(&self, course_id: i64) -> Result<Vec<Forum>> {
        self.call(
            "mod_forum_get_forums_by_courses",
            &[("courseids[0]", course_id.to_string())],
        )
        .await
    }

    pub async fn get_forum_discussions(&self, forum_id: i64) -> Result<Vec<ForumDiscussion>> {
        let resp: ForumDiscussionsResponse = self
            .call(
                "mod_forum_get_forum_discussions",
                &[
                    ("forumid", forum_id.to_string()),
                    ("perpage", "30".to_string()),
                ],
            )
            .await?;
        Ok(resp.discussions)
    }

    pub async fn get_discussion_posts(&self, discussion_id: i64) -> Result<Vec<ForumPost>> {
        let resp: ForumPostsResponse = self
            .call(
                "mod_forum_get_discussion_posts",
                &[("discussionid", discussion_id.to_string())],
            )
            .await?;
        Ok(resp.posts)
    }

    pub async fn reply_to_forum_post(
        &self,
        post_id: i64,
        subject: &str,
        message: &str,
    ) -> Result<()> {
        let _: Value = self
            .call_raw(
                "mod_forum_add_discussion_post",
                &[
                    ("postid", post_id.to_string()),
                    ("subject", subject.to_string()),
                    ("message", message.to_string()),
                ],
            )
            .await?;
        Ok(())
    }

    pub async fn get_course_grades(&self, course_id: i64, user_id: i64) -> Result<Vec<GradeItem>> {
        let resp: GradeItemsResponse = self
            .call(
                "gradereport_user_get_grade_items",
                &[
                    ("courseid", course_id.to_string()),
                    ("userid", user_id.to_string()),
                ],
            )
            .await?;
        Ok(resp
            .usergrades
            .into_iter()
            .flat_map(|ug| ug.gradeitems)
            .collect())
    }

    pub async fn get_course_pages(&self, course_id: i64) -> Result<Vec<PageModule>> {
        let resp: PagesResponse = self
            .call(
                "mod_page_get_pages_by_courses",
                &[("courseids[0]", course_id.to_string())],
            )
            .await?;
        Ok(resp.pages)
    }

    pub async fn get_course_quizzes(&self, course_id: i64) -> Result<Vec<QuizModule>> {
        let resp: QuizzesResponse = self
            .call(
                "mod_quiz_get_quizzes_by_courses",
                &[("courseids[0]", course_id.to_string())],
            )
            .await?;
        Ok(resp.quizzes)
    }

    pub async fn get_quiz_access_info(&self, quiz_id: i64) -> Result<QuizAccessInfo> {
        self.call(
            "mod_quiz_get_quiz_access_information",
            &[("quizid", quiz_id.to_string())],
        )
        .await
    }

    pub async fn get_quiz_user_attempts(
        &self,
        quiz_id: i64,
        user_id: i64,
    ) -> Result<Vec<QuizAttempt>> {
        let resp: QuizAttemptsResponse = self
            .call(
                "mod_quiz_get_user_attempts",
                &[
                    ("quizid", quiz_id.to_string()),
                    ("userid", user_id.to_string()),
                    ("status", "all".to_string()),
                    ("includepreviews", "1".to_string()),
                ],
            )
            .await?;
        Ok(resp.attempts)
    }

    pub async fn start_quiz_attempt(
        &self,
        quiz_id: i64,
        password: Option<&str>,
    ) -> Result<QuizAttempt> {
        let mut params: Vec<(&str, String)> = vec![("quizid", quiz_id.to_string())];
        if let Some(pwd) = password {
            if !pwd.trim().is_empty() {
                params.push(("preflightdata[0][name]", "quizpassword".to_string()));
                params.push(("preflightdata[0][value]", pwd.to_string()));
            }
        }
        let resp: QuizStartAttemptResponse = self.call("mod_quiz_start_attempt", &params).await?;
        Ok(resp.attempt)
    }

    pub async fn get_quiz_attempt_data(
        &self,
        attempt_id: i64,
        page: i64,
    ) -> Result<QuizAttemptDataResponse> {
        self.call(
            "mod_quiz_get_attempt_data",
            &[
                ("attemptid", attempt_id.to_string()),
                ("page", page.to_string()),
            ],
        )
        .await
    }

    pub async fn process_quiz_attempt(
        &self,
        attempt_id: i64,
        data: &[(String, String)],
        finish_attempt: bool,
    ) -> Result<QuizProcessAttemptResponse> {
        let mut owned_keys: Vec<(String, String)> = vec![
            ("attemptid".to_string(), attempt_id.to_string()),
            (
                "finishattempt".to_string(),
                if finish_attempt { "1" } else { "0" }.to_string(),
            ),
            ("timeup".to_string(), "0".to_string()),
        ];
        for (idx, (name, value)) in data.iter().enumerate() {
            owned_keys.push((format!("data[{idx}][name]"), name.clone()));
            owned_keys.push((format!("data[{idx}][value]"), value.clone()));
        }
        let params: Vec<(&str, String)> = owned_keys
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        self.call("mod_quiz_process_attempt", &params).await
    }

    pub async fn get_quiz_attempt_review(
        &self,
        attempt_id: i64,
    ) -> Result<QuizAttemptReviewResponse> {
        self.call(
            "mod_quiz_get_attempt_review",
            &[
                ("attemptid", attempt_id.to_string()),
                ("page", "-1".to_string()),
            ],
        )
        .await
    }

    /// Calls `tool_mobile_get_content` (the official Moodle Mobile plugin rendering API)
    /// to fetch views for plugins like `mod_attendance`, `mod_choice`, `mod_questionnaire`, etc.
    pub async fn get_mobile_plugin_content(
        &self,
        component: &str,
        method: &str,
        cmid: i64,
        course_id: i64,
    ) -> Result<MobilePluginContent> {
        self.call(
            "tool_mobile_get_content",
            &[
                ("component", component.to_string()),
                ("method", method.to_string()),
                ("args[0][name]", "cmid".to_string()),
                ("args[0][value]", cmid.to_string()),
                ("args[1][name]", "courseid".to_string()),
                ("args[1][value]", course_id.to_string()),
            ],
        )
        .await
    }

    /// Attempts `mod_attendance_get_sessions` directly (works on Moodle sites granting student access).
    pub async fn get_attendance_sessions(
        &self,
        attendance_id: i64,
    ) -> Result<Vec<AttendanceSession>> {
        self.call(
            "mod_attendance_get_sessions",
            &[("attendanceid", attendance_id.to_string())],
        )
        .await
    }

    pub async fn get_timeline_events(
        &self,
        timesort_from: i64,
        timesort_to: Option<i64>,
        limit: i64,
    ) -> Result<Vec<CalendarEvent>> {
        let mut params = vec![
            ("timesortfrom", timesort_from.to_string()),
            ("limitnum", limit.to_string()),
        ];
        if let Some(to) = timesort_to {
            params.push(("timesortto", to.to_string()));
        }
        let resp: ActionEventsResponse = self
            .call("core_calendar_get_action_events_by_timesort", &params)
            .await?;
        Ok(resp.events)
    }

    pub async fn get_popup_notifications(
        &self,
        user_id: i64,
        limit: i64,
    ) -> Result<PopupNotificationsResponse> {
        self.call(
            "message_popup_get_popup_notifications",
            &[
                ("useridto", user_id.to_string()),
                ("newestfirst", "1".to_string()),
                ("limit", limit.to_string()),
                ("offset", "0".to_string()),
            ],
        )
        .await
    }

    pub async fn mark_notification_read(&self, notification_id: i64) -> Result<()> {
        let _: Value = self
            .call_raw(
                "core_message_mark_notification_read",
                &[("notificationid", notification_id.to_string())],
            )
            .await?;
        Ok(())
    }

    pub async fn mark_all_notifications_read(&self, user_id: i64) -> Result<()> {
        let _: Value = self
            .call_raw(
                "core_message_mark_all_notifications_as_read",
                &[("useridto", user_id.to_string())],
            )
            .await?;
        Ok(())
    }

    pub async fn get_conversations(&self, user_id: i64) -> Result<Vec<Conversation>> {
        let resp: ConversationsResponse = self
            .call(
                "core_message_get_conversations",
                &[
                    ("userid", user_id.to_string()),
                    ("limitnum", "40".to_string()),
                    ("limitfrom", "0".to_string()),
                ],
            )
            .await?;
        Ok(resp.conversations)
    }

    pub async fn get_conversation_messages(
        &self,
        user_id: i64,
        conversation_id: i64,
    ) -> Result<Vec<ConversationMessage>> {
        let resp: ConversationMessagesResponse = self
            .call(
                "core_message_get_conversation_messages",
                &[
                    ("currentuserid", user_id.to_string()),
                    ("convid", conversation_id.to_string()),
                    ("limitnum", "50".to_string()),
                    ("limitfrom", "0".to_string()),
                    ("newest", "1".to_string()),
                ],
            )
            .await?;
        let mut msgs = resp.messages;
        msgs.reverse();
        Ok(msgs)
    }

    pub async fn send_conversation_message(
        &self,
        conversation_id: i64,
        text: &str,
    ) -> Result<()> {
        let _: Value = self
            .call_raw(
                "core_message_send_messages_to_conversation",
                &[
                    ("conversationid", conversation_id.to_string()),
                    ("messages[0][text]", text.to_string()),
                    ("messages[0][textformat]", "1".to_string()),
                ],
            )
            .await?;
        Ok(())
    }

    pub async fn mark_conversation_read(
        &self,
        user_id: i64,
        conversation_id: i64,
    ) -> Result<()> {
        let _: Value = self
            .call_raw(
                "core_message_mark_all_conversation_messages_as_read",
                &[
                    ("userid", user_id.to_string()),
                    ("conversationid", conversation_id.to_string()),
                ],
            )
            .await?;
        Ok(())
    }

    /// Appends `?token=...` or `&token=...` when needed for Moodle pluginfile URLs.
    pub fn authed_url(&self, raw_url: &str) -> String {
        if raw_url.contains("token=") {
            return raw_url.to_string();
        }
        let rewritten = if raw_url.contains("/pluginfile.php")
            && !raw_url.contains("/webservice/pluginfile.php")
        {
            raw_url.replace("/pluginfile.php", "/webservice/pluginfile.php")
        } else {
            raw_url.to_string()
        };

        let sep = if rewritten.contains('?') { '&' } else { '?' };
        format!("{rewritten}{sep}token={}", urlencoding::encode(&self.token))
    }

    pub async fn fetch_bytes(&self, file_url: &str) -> Result<Vec<u8>> {
        let url = if file_url.starts_with(&self.base_url) || file_url.contains("pluginfile.php") {
            self.authed_url(file_url)
        } else {
            file_url.to_string()
        };
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .context("Failed to fetch file from Moodle")?;
        if !resp.status().is_success() {
            return Err(anyhow!("Fetch failed with HTTP {}", resp.status()));
        }
        let bytes = resp.bytes().await.context("Failed to read file bytes")?;
        Ok(bytes.to_vec())
    }

    pub async fn download_file(&self, file_url: &str, dest_path: &Path) -> Result<()> {
        let url = self.authed_url(file_url);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .context("Failed to download file from Moodle")?;
        if !resp.status().is_success() {
            return Err(anyhow!("Download failed with HTTP {}", resp.status()));
        }
        let bytes = resp.bytes().await.context("Failed to read file bytes")?;
        if let Some(parent) = dest_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(dest_path, &bytes).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_site_url() {
        assert_eq!(
            normalize_site_url("moodle.vsemba.sk").unwrap(),
            "https://moodle.vsemba.sk"
        );
        assert_eq!(
            normalize_site_url("  https://moodle.vsemba.sk/  ").unwrap(),
            "https://moodle.vsemba.sk"
        );
        assert_eq!(
            normalize_site_url("localhost:8080/").unwrap(),
            "http://localhost:8080"
        );
        assert!(normalize_site_url("   ").is_err());
    }
}
