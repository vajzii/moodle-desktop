use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::api::{
    Assignment, AttendanceSession, CalendarEvent, Course, CourseModule, CourseSection, Forum,
    ForumDiscussion, ForumPost, GradeItem, MobilePluginContent, PageModule, QuizModule,
    SubmissionStatusResponse,
};
use crate::core::html::{
    decode_moodle_text, format_moodle_status, is_previewable_image, parse_mobile_template_blocks,
    HtmlBlock,
};

use super::icons::{paint_icon, paint_icon_in_rect, Icon};
use super::quiz_view::{
    render_quiz_review, render_quiz_runner, ActiveQuizSession, QuizOverviewData, QuizReviewSession,
    QuizRunnerAction,
};
use super::theme::{
    compact_card_frame, course_banner_color, format_filesize, format_relative_due,
    format_timestamp, icon_only_button, module_badge_style, pill_badge, primary_button,
    primary_icon_button, render_html, request_image_preview, secondary_button,
    secondary_icon_button, truncate_ellipsis, ImagePreviewRequest, ImagePreviewSource,
    MoodlePalette, MOODLE_BLUE, MOODLE_GREEN, MOODLE_ORANGE, MOODLE_RED,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourseFilter {
    All,
    InProgress,
    Future,
    Past,
    Favourites,
}

impl CourseFilter {
    pub fn as_moodle_classification(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::InProgress => "inprogress",
            Self::Future => "future",
            Self::Past => "past",
            Self::Favourites => "favourites",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::InProgress => "In progress",
            Self::Future => "Future",
            Self::Past => "Past",
            Self::Favourites => "Starred",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourseDetailTab {
    Course,
    Assignments,
    Forums,
    Grades,
}

/// Loaded activity viewer state for Attendance & third-party plugins
#[derive(Debug, Clone, Default)]
pub struct ActivityDetailData {
    pub loading: bool,
    pub mobile_content: Option<MobilePluginContent>,
    pub attendance_sessions: Vec<AttendanceSession>,
    pub error: Option<String>,
}

#[derive(Debug, Default)]
pub struct CoursesViewState {
    pub search_query: String,
    pub filter: Option<CourseFilter>,
    pub selected_course_id: Option<i64>,
    pub detail_tab: Option<CourseDetailTab>,
    pub collapsed_sections: HashSet<i64>,
    pub expanded_modules: HashSet<i64>,
    pub selected_assignment_id: Option<i64>,
    pub staged_files: HashMap<i64, Vec<PathBuf>>,
    pub online_text_drafts: HashMap<i64, String>,
    pub uploading_assignment_id: Option<i64>,
    pub selected_forum_id: Option<i64>,
    pub selected_discussion_id: Option<i64>,
    pub reply_subject: String,
    pub reply_body: String,
    pub active_quiz: Option<ActiveQuizSession>,
    pub quiz_review: Option<QuizReviewSession>,
    pub quiz_passwords: HashMap<i64, String>,
}

impl CoursesViewState {
    pub fn active_filter(&self) -> CourseFilter {
        self.filter.unwrap_or(CourseFilter::All)
    }

    pub fn active_tab(&self) -> CourseDetailTab {
        self.detail_tab.unwrap_or(CourseDetailTab::Course)
    }
}

pub enum CoursesAction {
    ChangeFilter(CourseFilter),
    SelectCourse(i64),
    CloseCourse,
    RefreshCourse(i64),
    ToggleCompletion {
        course_id: i64,
        cmid: i64,
        completed: bool,
    },
    LoadModuleActivity {
        course_id: i64,
        cmid: i64,
        instance: i64,
        modname: String,
    },
    DownloadFile {
        url: String,
        filename: String,
        open_after: bool,
    },
    LoadAssignmentStatus(i64),
    PickFilesForAssignment(i64),
    UploadAndSubmitAssignment {
        assign_id: i64,
        files: Vec<PathBuf>,
        online_text: String,
    },
    FinalizeAssignmentSubmission(i64),
    LoadForumDiscussions(i64),
    LoadDiscussionPosts(i64),
    ReplyToForumPost {
        discussion_id: i64,
        post_id: i64,
        subject: String,
        message: String,
    },
    LoadQuizOverview(i64),
    StartOrResumeQuiz {
        quiz: QuizModule,
        web_url: Option<String>,
        existing_attempt: Option<crate::api::QuizAttempt>,
        password: Option<String>,
    },
    OpenQuizReview {
        quiz_name: String,
        web_url: Option<String>,
        attempt_id: i64,
    },
    QuizRunner(QuizRunnerAction),
}

#[allow(clippy::too_many_arguments)]
pub fn render_courses_view(
    ui: &mut Ui,
    pal: &MoodlePalette,
    site_url: &str,
    current_user_id: i64,
    state: &mut CoursesViewState,
    courses: &[Course],
    course_sections: &HashMap<i64, Vec<CourseSection>>,
    course_assignments: &HashMap<i64, Vec<Assignment>>,
    assignment_statuses: &HashMap<i64, SubmissionStatusResponse>,
    course_forums: &HashMap<i64, Vec<Forum>>,
    forum_discussions: &HashMap<i64, Vec<ForumDiscussion>>,
    discussion_posts: &HashMap<i64, Vec<ForumPost>>,
    course_grades: &HashMap<i64, Vec<GradeItem>>,
    course_pages: &HashMap<i64, Vec<PageModule>>,
    course_quizzes: &HashMap<i64, Vec<QuizModule>>,
    quiz_overviews: &HashMap<i64, QuizOverviewData>,
    activity_details: &HashMap<i64, ActivityDetailData>,
    timeline_events: &[CalendarEvent],
    loading_course: bool,
) -> Option<CoursesAction> {
    if let Some(session) = &mut state.active_quiz {
        if let Some(act) = render_quiz_runner(ui, pal, session) {
            return Some(CoursesAction::QuizRunner(act));
        }
        return None;
    }

    if let Some(review) = &state.quiz_review {
        if render_quiz_review(ui, pal, review) {
            state.quiz_review = None;
        }
        return None;
    }

    if let Some(course_id) = state.selected_course_id {
        if let Some(course) = courses.iter().find(|c| c.id == course_id) {
            return render_course_detail(
                ui,
                pal,
                site_url,
                current_user_id,
                state,
                course,
                course_sections.get(&course_id).map(Vec::as_slice),
                course_assignments.get(&course_id).map(Vec::as_slice),
                assignment_statuses,
                course_forums.get(&course_id).map(Vec::as_slice),
                forum_discussions,
                discussion_posts,
                course_grades.get(&course_id).map(Vec::as_slice),
                course_pages.get(&course_id).map(Vec::as_slice),
                course_quizzes.get(&course_id).map(Vec::as_slice),
                quiz_overviews,
                activity_details,
                timeline_events,
                loading_course,
            );
        }
    }

    render_courses_grid(ui, pal, state, courses, timeline_events)
}

fn render_courses_grid(
    ui: &mut Ui,
    pal: &MoodlePalette,
    state: &mut CoursesViewState,
    courses: &[Course],
    timeline_events: &[CalendarEvent],
) -> Option<CoursesAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("My Courses")
                .size(21.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            Frame::NONE
                .fill(pal.bg_input)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        paint_icon(ui, Icon::Search, 14.0, pal.text_muted);
                        ui.add_space(2.0);
                        ui.add_sized(
                            [210.0, 20.0],
                            TextEdit::singleline(&mut state.search_query)
                                .frame(false)
                                .hint_text("Search courses..."),
                        );
                    });
                });
        });
    });

    ui.add_space(10.0);

    let active_filter = state.active_filter();
    ui.horizontal(|ui| {
        for f in [
            CourseFilter::All,
            CourseFilter::InProgress,
            CourseFilter::Future,
            CourseFilter::Past,
            CourseFilter::Favourites,
        ] {
            let selected = active_filter == f;
            let btn = if selected {
                egui::Button::new(RichText::new(f.label()).size(12.0).color(Color32::WHITE).strong())
                    .fill(MOODLE_ORANGE)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(14))
                    .min_size(Vec2::new(0.0, 26.0))
            } else {
                egui::Button::new(RichText::new(f.label()).size(12.0).color(pal.text_secondary))
                    .fill(pal.bg_card)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(14))
                    .min_size(Vec2::new(0.0, 26.0))
            };
            if ui.add(btn).clicked() && !selected {
                state.filter = Some(f);
                action = Some(CoursesAction::ChangeFilter(f));
            }
        }
    });

    ui.add_space(12.0);

    let q = state.search_query.trim().to_lowercase();
    let filtered: Vec<&Course> = courses
        .iter()
        .filter(|c| {
            q.is_empty()
                || decode_moodle_text(c.title()).to_lowercase().contains(&q)
                || decode_moodle_text(&c.shortname).to_lowercase().contains(&q)
                || c.coursecategory
                    .as_deref()
                    .map(decode_moodle_text)
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&q)
        })
        .collect();

    egui::ScrollArea::vertical().show(ui, |ui| {
        if filtered.is_empty() {
            compact_card_frame(pal).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(
                        RichText::new("No courses match this filter.")
                            .size(13.5)
                            .color(pal.text_muted),
                    );
                    ui.add_space(20.0);
                });
            });
            return;
        }

        let avail = ui.available_width();
        let cols = ((avail / 270.0).floor() as usize).clamp(1, 4);

        for chunk in filtered.chunks(cols) {
            ui.columns(cols, |columns| {
                for (i, course) in chunk.iter().enumerate() {
                    let next_event = timeline_events
                        .iter()
                        .find(|ev| ev.course.as_ref().map(|c| c.id) == Some(course.id));
                    if course_grid_card(&mut columns[i], pal, course, next_event) {
                        action = Some(CoursesAction::SelectCourse(course.id));
                    }
                }
            });
            ui.add_space(12.0);
        }
    });

    action
}

/// Clean, compact course card with crisp solid banner (no decorative circle) and live next-deadline cue.
fn course_grid_card(
    ui: &mut Ui,
    pal: &MoodlePalette,
    course: &Course,
    next_event: Option<&CalendarEvent>,
) -> bool {
    let width = ui.available_width().max(210.0);
    let height = 132.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let border = if resp.hovered() { MOODLE_ORANGE } else { pal.border };
        p.rect_filled(rect, CornerRadius::same(10), pal.bg_card);

        // Clean solid color top banner
        let banner_h = 38.0;
        let banner = Rect::from_min_size(rect.min, Vec2::new(width, banner_h));
        let banner_color = course_banner_color(course.id);
        p.rect_filled(
            banner,
            CornerRadius {
                nw: 10,
                ne: 10,
                sw: 0,
                se: 0,
            },
            banner_color,
        );

        let short_clean = decode_moodle_text(if course.shortname.is_empty() {
            "COURSE"
        } else {
            &course.shortname
        });
        p.text(
            banner.left_center() + Vec2::new(14.0, 0.0),
            Align2::LEFT_CENTER,
            truncate_ellipsis(&short_clean, 30),
            FontId::proportional(11.5),
            Color32::WHITE,
        );

        if course.isfavourite {
            let star_rect = Rect::from_center_size(
                banner.right_center() + Vec2::new(-16.0, 0.0),
                Vec2::splat(13.0),
            );
            paint_icon_in_rect(p, Icon::Star, star_rect, Color32::WHITE);
        }

        // Course title with clean 14px padding
        let title_clean = decode_moodle_text(course.title());
        let title_galley = p.layout(
            truncate_ellipsis(&title_clean, 62),
            FontId::proportional(13.5),
            pal.text_primary,
            width - 28.0,
        );
        p.galley(
            Pos2::new(rect.left() + 14.0, banner.bottom() + 12.0),
            title_galley,
            pal.text_primary,
        );

        // Footer: next upcoming deadline if present, else category on left + Open cue on right
        let footer_y = rect.bottom() - 16.0;
        if let Some(ev) = next_event {
            let due = if ev.timesort > 0 { ev.timesort } else { ev.timestart };
            let (rel, col) = format_relative_due(due);
            p.text(
                Pos2::new(rect.left() + 14.0, footer_y),
                Align2::LEFT_CENTER,
                truncate_ellipsis(&format!("{rel} · {}", decode_moodle_text(&ev.name)), 30),
                FontId::proportional(11.0),
                col,
            );
        } else {
            let cat_clean = course
                .coursecategory
                .as_deref()
                .map(decode_moodle_text)
                .unwrap_or_default();
            if !cat_clean.is_empty() {
                p.text(
                    Pos2::new(rect.left() + 14.0, footer_y),
                    Align2::LEFT_CENTER,
                    truncate_ellipsis(&cat_clean, 24),
                    FontId::proportional(11.0),
                    pal.text_muted,
                );
            }
        }
        p.text(
            Pos2::new(rect.right() - 14.0, footer_y),
            Align2::RIGHT_CENTER,
            "Open",
            FontId::proportional(11.5),
            if resp.hovered() { MOODLE_ORANGE } else { MOODLE_BLUE },
        );

        p.rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
    }

    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn render_course_detail(
    ui: &mut Ui,
    pal: &MoodlePalette,
    site_url: &str,
    current_user_id: i64,
    state: &mut CoursesViewState,
    course: &Course,
    sections: Option<&[CourseSection]>,
    assignments: Option<&[Assignment]>,
    assignment_statuses: &HashMap<i64, SubmissionStatusResponse>,
    forums: Option<&[Forum]>,
    forum_discussions: &HashMap<i64, Vec<ForumDiscussion>>,
    discussion_posts: &HashMap<i64, Vec<ForumPost>>,
    grades: Option<&[GradeItem]>,
    pages: Option<&[PageModule]>,
    quizzes: Option<&[QuizModule]>,
    quiz_overviews: &HashMap<i64, QuizOverviewData>,
    activity_details: &HashMap<i64, ActivityDetailData>,
    timeline_events: &[CalendarEvent],
    loading_course: bool,
) -> Option<CoursesAction> {
    let mut action = None;

    // Header bar — cleanly vertically centered
    ui.horizontal(|ui| {
        if secondary_icon_button(ui, pal, Icon::ArrowLeft, "Courses").clicked() {
            action = Some(CoursesAction::CloseCourse);
        }
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(truncate_ellipsis(&decode_moodle_text(course.title()), 70))
                    .size(18.0)
                    .strong()
                    .color(pal.text_primary),
            );
            if !course.shortname.is_empty() {
                ui.label(
                    RichText::new(decode_moodle_text(&course.shortname))
                        .size(12.0)
                        .color(pal.text_muted),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if secondary_icon_button(ui, pal, Icon::ExternalLink, "Web").clicked() {
                let url = course
                    .viewurl
                    .clone()
                    .unwrap_or_else(|| format!("{site_url}/course/view.php?id={}", course.id));
                let _ = open::that(url);
            }
            if icon_only_button(ui, pal, Icon::Refresh, "Refresh course").clicked() {
                action = Some(CoursesAction::RefreshCourse(course.id));
            }
            if loading_course {
                ui.spinner();
            }
        });
    });

    ui.add_space(12.0);

    // Sub-tabs + subtle counts on the right
    let active_tab = state.active_tab();
    ui.horizontal(|ui| {
        for (tab, label) in [
            (CourseDetailTab::Course, "Course"),
            (CourseDetailTab::Assignments, "Assignments"),
            (CourseDetailTab::Forums, "Forums"),
            (CourseDetailTab::Grades, "Grades"),
        ] {
            let selected = active_tab == tab;
            let btn = if selected {
                primary_button(label)
            } else {
                secondary_button(label, pal)
            };
            if ui.add(btn).clicked() {
                state.detail_tab = Some(tab);
            }
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(g) = grades {
                if !g.is_empty() {
                    pill_badge(
                        ui,
                        &format!("{} grades", g.len()),
                        pal.bg_subtle,
                        pal.text_secondary,
                    );
                }
            }
            if let Some(a) = assignments {
                if !a.is_empty() {
                    pill_badge(
                        ui,
                        &format!("{} assignments", a.len()),
                        pal.orange_soft,
                        MOODLE_ORANGE,
                    );
                }
            }
            if let Some(s) = sections {
                pill_badge(
                    ui,
                    &format!("{} sections", s.len()),
                    pal.bg_subtle,
                    pal.text_secondary,
                );
            }
        });
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(10.0);

    // Full-width responsive layout: on wide screens, pair main course content with a live Course Deadlines/Grades/Assignments rail
    let avail_w = ui.available_width();
    let avail_h = ui.available_height().max(320.0);
    let show_right_rail = avail_w >= 880.0;

    if show_right_rail {
        let side_w = 292.0;
        let main_w = (avail_w - side_w - 14.0).max(480.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(main_w, avail_h),
                Layout::top_down(Align::LEFT),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("course_detail_main_scroll")
                        .show(ui, |ui| {
                            if let Some(a) = render_course_tab_body(
                                ui,
                                pal,
                                site_url,
                                current_user_id,
                                active_tab,
                                course,
                                sections,
                                assignments,
                                assignment_statuses,
                                forums,
                                forum_discussions,
                                discussion_posts,
                                grades,
                                pages,
                                quizzes,
                                quiz_overviews,
                                activity_details,
                                state,
                            ) {
                                action = Some(a);
                            }
                        });
                },
            );

            ui.add_space(6.0);

            ui.allocate_ui_with_layout(
                Vec2::new(side_w, avail_h),
                Layout::top_down(Align::LEFT),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("course_detail_side_scroll")
                        .show(ui, |ui| {
                            render_course_side_rail(
                                ui,
                                pal,
                                course,
                                assignments,
                                grades,
                                timeline_events,
                                state,
                                &mut action,
                            );
                        });
                },
            );
        });
    } else {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(a) = render_course_tab_body(
                ui,
                pal,
                site_url,
                current_user_id,
                active_tab,
                course,
                sections,
                assignments,
                assignment_statuses,
                forums,
                forum_discussions,
                discussion_posts,
                grades,
                pages,
                quizzes,
                quiz_overviews,
                activity_details,
                state,
            ) {
                action = Some(a);
            }
        });
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn render_course_tab_body(
    ui: &mut Ui,
    pal: &MoodlePalette,
    site_url: &str,
    current_user_id: i64,
    active_tab: CourseDetailTab,
    course: &Course,
    sections: Option<&[CourseSection]>,
    assignments: Option<&[Assignment]>,
    assignment_statuses: &HashMap<i64, SubmissionStatusResponse>,
    forums: Option<&[Forum]>,
    forum_discussions: &HashMap<i64, Vec<ForumDiscussion>>,
    discussion_posts: &HashMap<i64, Vec<ForumPost>>,
    grades: Option<&[GradeItem]>,
    pages: Option<&[PageModule]>,
    quizzes: Option<&[QuizModule]>,
    quiz_overviews: &HashMap<i64, QuizOverviewData>,
    activity_details: &HashMap<i64, ActivityDetailData>,
    state: &mut CoursesViewState,
) -> Option<CoursesAction> {
    let mut action = None;
    match active_tab {
        CourseDetailTab::Course => {
            if let Some(secs) = sections {
                if secs.is_empty() {
                    section_card_frame(pal).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            RichText::new("No sections in this course yet.").color(pal.text_muted),
                        );
                    });
                }
                for sec in secs {
                    if let Some(a) = render_course_section(
                        ui,
                        pal,
                        current_user_id,
                        course.id,
                        sec,
                        pages,
                        quizzes,
                        quiz_overviews,
                        grades,
                        activity_details,
                        state,
                    ) {
                        action = Some(a);
                    }
                    ui.add_space(10.0);
                }
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Loading course content...").color(pal.text_muted));
                });
            }
        }
        CourseDetailTab::Assignments => {
            if let Some(assigns) = assignments {
                if assigns.is_empty() {
                    section_card_frame(pal).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            RichText::new("No assignments in this course.").color(pal.text_muted),
                        );
                    });
                } else {
                    for assign in assigns {
                        if let Some(a) = render_assignment_card(
                            ui,
                            pal,
                            site_url,
                            assign,
                            assignment_statuses.get(&assign.id),
                            state,
                        ) {
                            action = Some(a);
                        }
                        ui.add_space(10.0);
                    }
                }
            } else {
                ui.label(RichText::new("Loading assignments...").color(pal.text_muted));
            }
        }
        CourseDetailTab::Forums => {
            if let Some(a) = render_forums_tab(
                ui,
                pal,
                forums,
                forum_discussions,
                discussion_posts,
                state,
            ) {
                action = Some(a);
            }
        }
        CourseDetailTab::Grades => {
            render_grades_tab(ui, pal, grades);
        }
    }
    action
}

#[allow(clippy::too_many_arguments)]
fn render_course_side_rail(
    ui: &mut Ui,
    pal: &MoodlePalette,
    course: &Course,
    assignments: Option<&[Assignment]>,
    grades: Option<&[GradeItem]>,
    timeline_events: &[CalendarEvent],
    state: &mut CoursesViewState,
    action: &mut Option<CoursesAction>,
) {
    // 1. Upcoming Deadlines for this course
    let course_events: Vec<&CalendarEvent> = timeline_events
        .iter()
        .filter(|e| e.course.as_ref().map(|c| c.id) == Some(course.id))
        .take(5)
        .collect();

    compact_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            paint_icon(ui, Icon::Calendar, 14.0, MOODLE_ORANGE);
            ui.label(
                RichText::new("Upcoming Deadlines")
                    .size(13.0)
                    .strong()
                    .color(pal.text_primary),
            );
        });
        ui.add_space(6.0);

        if course_events.is_empty() {
            ui.label(
                RichText::new("No upcoming deadlines in this course.")
                    .size(12.0)
                    .color(pal.text_muted),
            );
        } else {
            for (idx, ev) in course_events.iter().enumerate() {
                if idx > 0 {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                }
                let due = if ev.timesort > 0 { ev.timesort } else { ev.timestart };
                let (rel, col) = format_relative_due(due);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    pill_badge(
                        ui,
                        &rel,
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26),
                        col,
                    );
                    ui.label(
                        RichText::new(truncate_ellipsis(&decode_moodle_text(&ev.name), 36))
                            .size(12.5)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.label(
                        RichText::new(format_timestamp(due))
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                });
            }
        }
    });

    ui.add_space(10.0);

    // 2. Grades snapshot
    if let Some(items) = grades {
        let scored: Vec<&GradeItem> = items
            .iter()
            .filter(|g| {
                g.gradeformatted
                    .as_deref()
                    .map(decode_moodle_text)
                    .map(|s| !s.is_empty() && s != "-")
                    .unwrap_or(false)
            })
            .take(6)
            .collect();

        compact_card_frame(pal).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                paint_icon(ui, Icon::Check, 14.0, MOODLE_GREEN);
                ui.label(
                    RichText::new("Grades Snapshot")
                        .size(13.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .link(RichText::new("All").size(11.5).color(MOODLE_BLUE))
                        .clicked()
                    {
                        state.detail_tab = Some(CourseDetailTab::Grades);
                    }
                });
            });
            ui.add_space(6.0);

            if scored.is_empty() {
                ui.label(
                    RichText::new("No graded items yet.")
                        .size(12.0)
                        .color(pal.text_muted),
                );
            } else {
                for g in scored {
                    let name = g
                        .itemname
                        .as_deref()
                        .map(decode_moodle_text)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Course Total".into());
                    let val = g
                        .gradeformatted
                        .as_deref()
                        .map(decode_moodle_text)
                        .unwrap_or_else(|| "-".into());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(truncate_ellipsis(&name, 22))
                                .size(12.0)
                                .color(if g.itemtype == "course" {
                                    MOODLE_ORANGE
                                } else {
                                    pal.text_secondary
                                }),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(val)
                                    .size(12.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                        });
                    });
                }
            }
        });
        ui.add_space(10.0);
    }

    // 3. Quick Assignments jump list
    if let Some(assigns) = assignments {
        if !assigns.is_empty() {
            compact_card_frame(pal).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    paint_icon(ui, Icon::Upload, 14.0, MOODLE_BLUE);
                    ui.label(
                        RichText::new("Assignments")
                            .size(13.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                });
                ui.add_space(6.0);
                for a in assigns.iter().take(5) {
                    let resp = ui.add(
                        egui::Label::new(
                            RichText::new(truncate_ellipsis(&decode_moodle_text(&a.name), 34))
                                .size(12.0)
                                .color(MOODLE_BLUE),
                        )
                        .sense(Sense::click()),
                    );
                    if resp.clicked() {
                        state.detail_tab = Some(CourseDetailTab::Assignments);
                        state.selected_assignment_id = Some(a.id);
                        *action = Some(CoursesAction::LoadAssignmentStatus(a.id));
                    }
                    ui.add_space(2.0);
                }
            });
            ui.add_space(10.0);
        }
    }

    // 4. Course Summary if present
    let summary = decode_moodle_text(&course.summary);
    if !summary.is_empty() {
        compact_card_frame(pal).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("About this course")
                    .size(13.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(summary).size(12.0).color(pal.text_secondary));
        });
    }
}

fn section_card_frame(pal: &MoodlePalette) -> Frame {
    Frame::NONE
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(18, 14))
}

#[allow(clippy::too_many_arguments)]
fn render_course_section(
    ui: &mut Ui,
    pal: &MoodlePalette,
    current_user_id: i64,
    course_id: i64,
    sec: &CourseSection,
    pages: Option<&[PageModule]>,
    quizzes: Option<&[QuizModule]>,
    quiz_overviews: &HashMap<i64, QuizOverviewData>,
    grades: Option<&[GradeItem]>,
    activity_details: &HashMap<i64, ActivityDetailData>,
    state: &mut CoursesViewState,
) -> Option<CoursesAction> {
    let mut action = None;
    let is_collapsed = state.collapsed_sections.contains(&sec.id);

    section_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        // Perfectly vertically centered section header
        let header_resp = ui
            .allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 26.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let chev = if is_collapsed {
                        Icon::ChevronRight
                    } else {
                        Icon::ChevronDown
                    };
                    paint_icon(ui, chev, 15.0, MOODLE_ORANGE);
                    ui.add_space(6.0);
                    let title = if sec.name.trim().is_empty() {
                        format!("Section {}", sec.section)
                    } else {
                        decode_moodle_text(&sec.name)
                    };
                    ui.label(
                        RichText::new(title)
                            .size(15.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        pill_badge(
                            ui,
                            &format!("{} items", sec.modules.len()),
                            pal.bg_subtle,
                            pal.text_muted,
                        );
                    });
                },
            )
            .response
            .interact(Sense::click());

        if header_resp.clicked() {
            if is_collapsed {
                state.collapsed_sections.remove(&sec.id);
            } else {
                state.collapsed_sections.insert(sec.id);
            }
        }

        if !is_collapsed {
            if !sec.summary.trim().is_empty() {
                ui.add_space(8.0);
                Frame::NONE
                    .inner_margin(Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        render_html(ui, pal, &sec.summary);
                    });
            }
            if !sec.modules.is_empty() {
                ui.add_space(10.0);
                for module in &sec.modules {
                    if let Some(a) = render_module_row(
                        ui,
                        pal,
                        current_user_id,
                        course_id,
                        module,
                        pages,
                        quizzes,
                        quiz_overviews,
                        grades,
                        activity_details.get(&module.id),
                        state,
                    ) {
                        action = Some(a);
                    }
                    ui.add_space(6.0);
                }
            }
        }
    });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_module_row(
    ui: &mut Ui,
    pal: &MoodlePalette,
    current_user_id: i64,
    course_id: i64,
    module: &CourseModule,
    pages: Option<&[PageModule]>,
    quizzes: Option<&[QuizModule]>,
    quiz_overviews: &HashMap<i64, QuizOverviewData>,
    grades: Option<&[GradeItem]>,
    activity_detail: Option<&ActivityDetailData>,
    state: &mut CoursesViewState,
) -> Option<CoursesAction> {
    let mut action = None;
    let (icon, badge_color, type_label) = module_badge_style(&module.modname);
    let expanded = state.expanded_modules.contains(&module.id);

    Frame::NONE
        .fill(pal.bg_subtle)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            // Top row: strictly vertically centered icon + text on left, buttons on right
            let row_w = ui.available_width();
            ui.allocate_ui_with_layout(
                Vec2::new(row_w, 36.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), badge_color);
                    paint_icon_in_rect(ui.painter(), icon, rect.shrink(8.0), Color32::WHITE);

                    ui.add_space(10.0);

                    // Reserve safe width for title + subtitle so it never collides with right buttons
                    let text_w = (row_w - 310.0).max(160.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(text_w, 36.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let clean_name = decode_moodle_text(&module.name);
                            let name_btn = ui.add(
                                egui::Label::new(
                                    RichText::new(truncate_ellipsis(&clean_name, 72))
                                        .size(13.5)
                                        .strong()
                                        .color(pal.text_primary),
                                )
                                .sense(Sense::click()),
                            );
                            if name_btn.clicked() {
                                toggle_module_expand(
                                    module,
                                    course_id,
                                    expanded,
                                    activity_detail.is_some(),
                                    state,
                                    &mut action,
                                );
                            }

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    RichText::new(type_label).size(11.5).color(pal.text_muted),
                                );
                                if !module.contents.is_empty() {
                                    ui.label(
                                        RichText::new(format!(
                                            "· {} file(s)",
                                            module.contents.len()
                                        ))
                                        .size(11.5)
                                        .color(MOODLE_BLUE),
                                    );
                                }
                                if let Some(first_date) = module.dates.first() {
                                    ui.label(
                                        RichText::new(format!(
                                            "· {} {}",
                                            decode_moodle_text(&first_date.label),
                                            format_timestamp(first_date.timestamp)
                                        ))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                    );
                                }
                            });
                        },
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(url) = &module.url {
                            if !url.is_empty()
                                && icon_only_button(ui, pal, Icon::ExternalLink, "Open in browser")
                                    .clicked()
                            {
                                let _ = open::that(url);
                            }
                        }

                        if let Some(cd) = &module.completiondata {
                            let done = cd.state == 1 || cd.state == 2;
                            if !cd.isautomatic {
                                let clicked = if done {
                                    super::theme::action_button(
                                        ui,
                                        Icon::Check,
                                        "Done",
                                        MOODLE_GREEN,
                                        MOODLE_GREEN,
                                        Color32::WHITE,
                                        None,
                                        28.0,
                                    )
                                    .clicked()
                                } else {
                                    secondary_icon_button(ui, pal, Icon::Check, "Mark done")
                                        .clicked()
                                };
                                if clicked {
                                    action = Some(CoursesAction::ToggleCompletion {
                                        course_id,
                                        cmid: module.id,
                                        completed: !done,
                                    });
                                }
                            } else if done {
                                pill_badge(
                                    ui,
                                    "Done",
                                    Color32::from_rgba_unmultiplied(46, 133, 64, 30),
                                    MOODLE_GREEN,
                                );
                            }
                        }

                        if module.modname == "assign" {
                            if primary_icon_button(ui, Icon::Upload, "Submit / View").clicked() {
                                state.detail_tab = Some(CourseDetailTab::Assignments);
                                state.selected_assignment_id = Some(module.instance);
                                action = Some(CoursesAction::LoadAssignmentStatus(module.instance));
                            }
                        } else if module.modname == "forum" {
                            if ui.add(secondary_button("Open Forum", pal)).clicked() {
                                state.detail_tab = Some(CourseDetailTab::Forums);
                                state.selected_forum_id = Some(module.instance);
                                action = Some(CoursesAction::LoadForumDiscussions(module.instance));
                            }
                        } else if module.modname != "label" {
                            let lbl = if expanded {
                                "Hide"
                            } else if module.modname == "attendance" {
                                "Attendance"
                            } else {
                                "View"
                            };
                            if ui.add(secondary_button(lbl, pal)).clicked() {
                                toggle_module_expand(
                                    module,
                                    course_id,
                                    expanded,
                                    activity_detail.is_some(),
                                    state,
                                    &mut action,
                                );
                            }
                        }
                    });
                },
            );

            // Expanded body with clean left/right padding
            if expanded || module.modname == "label" {
                ui.add_space(8.0);
                Frame::NONE
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());

                        if let Some(desc) = &module.description {
                            if !desc.trim().is_empty() {
                                render_html(ui, pal, desc);
                                ui.add_space(6.0);
                            }
                        }

                        // Page activity inline viewer
                        if module.modname == "page" {
                            if let Some(page) = pages
                                .and_then(|list| {
                                    list.iter().find(|p| {
                                        p.coursemodule == module.id || p.id == module.instance
                                    })
                                })
                            {
                                Frame::NONE
                                    .fill(pal.bg_card)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(14, 12))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        render_html(ui, pal, &page.content);
                                    });
                                ui.add_space(6.0);
                            }
                        }

                        // Quiz activity inline viewer
                        if module.modname == "quiz" {
                            if let Some(quiz) = quizzes
                                .and_then(|list| {
                                    list.iter().find(|q| {
                                        q.coursemodule == module.id || q.id == module.instance
                                    })
                                })
                            {
                                Frame::NONE
                                    .fill(pal.bg_card)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(14, 12))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        if !quiz.intro.trim().is_empty() {
                                            render_html(ui, pal, &quiz.intro);
                                            ui.add_space(6.0);
                                        }
                                        ui.horizontal_wrapped(|ui| {
                                            if quiz.timeopen > 0 {
                                                pill_badge(
                                                    ui,
                                                    &format!(
                                                        "Opens: {}",
                                                        format_timestamp(quiz.timeopen)
                                                    ),
                                                    pal.bg_subtle,
                                                    pal.text_secondary,
                                                );
                                            }
                                            if quiz.timeclose > 0 {
                                                pill_badge(
                                                    ui,
                                                    &format!(
                                                        "Closes: {}",
                                                        format_timestamp(quiz.timeclose)
                                                    ),
                                                    pal.orange_soft,
                                                    MOODLE_ORANGE,
                                                );
                                            }
                                            if quiz.timelimit > 0 {
                                                pill_badge(
                                                    ui,
                                                    &format!(
                                                        "Time limit: {} min",
                                                        quiz.timelimit / 60
                                                    ),
                                                    pal.bg_subtle,
                                                    pal.text_secondary,
                                                );
                                            }
                                            if quiz.attempts > 0 {
                                                pill_badge(
                                                    ui,
                                                    &format!("Attempts: {}", quiz.attempts),
                                                    pal.bg_subtle,
                                                    pal.text_secondary,
                                                );
                                            }
                                        });

                                        // Native Quiz Overview, Attempts & Interactive Launch
                                        ui.add_space(8.0);
                                        let overview = quiz_overviews.get(&quiz.id);
                                        if let Some(ov) = overview {
                                            if ov.loading {
                                                ui.horizontal(|ui| {
                                                    ui.spinner();
                                                    ui.label(
                                                        RichText::new("Loading quiz attempts...")
                                                            .size(12.0)
                                                            .color(pal.text_muted),
                                                    );
                                                });
                                            } else {
                                                if let Some(err) = &ov.error {
                                                    ui.label(
                                                        RichText::new(err)
                                                            .size(12.0)
                                                            .color(MOODLE_RED),
                                                    );
                                                    ui.add_space(4.0);
                                                }
                                                if let Some(access) = &ov.access_info {
                                                    for reason in &access.preventaccessreasons {
                                                        let clean = decode_moodle_text(reason);
                                                        if !clean.is_empty() {
                                                            ui.label(
                                                                RichText::new(clean)
                                                                    .size(12.0)
                                                                    .color(MOODLE_ORANGE),
                                                            );
                                                        }
                                                    }
                                                }

                                                if !ov.attempts.is_empty() {
                                                    ui.add_space(4.0);
                                                    ui.label(
                                                        RichText::new("Your Attempts")
                                                            .size(12.0)
                                                            .strong()
                                                            .color(pal.text_secondary),
                                                    );
                                                    ui.add_space(4.0);
                                                    for att in &ov.attempts {
                                                        Frame::NONE
                                                            .fill(pal.bg_subtle)
                                                            .stroke(Stroke::new(
                                                                1.0_f32,
                                                                pal.border_subtle,
                                                            ))
                                                            .corner_radius(CornerRadius::same(7))
                                                            .inner_margin(Margin::symmetric(10, 6))
                                                            .show(ui, |ui| {
                                                                ui.set_min_width(
                                                                    ui.available_width(),
                                                                );
                                                                ui.horizontal(|ui| {
                                                                    ui.label(
                                                                        RichText::new(format!(
                                                                            "Attempt #{}",
                                                                            att.attempt.max(1)
                                                                        ))
                                                                        .size(12.0)
                                                                        .strong()
                                                                        .color(pal.text_primary),
                                                                    );
                                                                    pill_badge(
                                                                        ui,
                                                                        &format_moodle_status(
                                                                            &att.state,
                                                                        ),
                                                                        if att.state == "inprogress"
                                                                        {
                                                                            pal.orange_soft
                                                                        } else {
                                                                            pal.bg_card
                                                                        },
                                                                        if att.state == "inprogress"
                                                                        {
                                                                            MOODLE_ORANGE
                                                                        } else {
                                                                            pal.text_secondary
                                                                        },
                                                                    );
                                                                    if let Some(sg) = att.sumgrades
                                                                    {
                                                                        let score_txt = match quiz
                                                                            .sumgrades
                                                                        {
                                                                            Some(max_s)
                                                                                if max_s > 0.0 =>
                                                                            {
                                                                                format!(
                                                                                    "{sg:.2} / {max_s:.2}"
                                                                                )
                                                                            }
                                                                            _ => format!("{sg:.2}"),
                                                                        };
                                                                        ui.label(
                                                                            RichText::new(score_txt)
                                                                                .size(12.0)
                                                                                .color(MOODLE_GREEN),
                                                                        );
                                                                    }
                                                                    ui.with_layout(
                                                                        Layout::right_to_left(
                                                                            Align::Center,
                                                                        ),
                                                                        |ui| {
                                                                            if att.state
                                                                                == "inprogress"
                                                                            {
                                                                                if primary_icon_button(
                                                                                    ui,
                                                                                    Icon::ChevronRight,
                                                                                    "Continue Attempt",
                                                                                )
                                                                                .clicked()
                                                                                {
                                                                                    action = Some(
                                                                                        CoursesAction::StartOrResumeQuiz {
                                                                                            quiz: quiz.clone(),
                                                                                            web_url: module.url.clone(),
                                                                                            existing_attempt: Some(att.clone()),
                                                                                            password: None,
                                                                                        },
                                                                                    );
                                                                                }
                                                                            } else if ui
                                                                                .add(
                                                                                    secondary_button(
                                                                                        "Review",
                                                                                        pal,
                                                                                    ),
                                                                                )
                                                                                .clicked()
                                                                            {
                                                                                action = Some(
                                                                                    CoursesAction::OpenQuizReview {
                                                                                        quiz_name: quiz.name.clone(),
                                                                                        web_url: module.url.clone(),
                                                                                        attempt_id: att.id,
                                                                                    },
                                                                                );
                                                                            }
                                                                        },
                                                                    );
                                                                });
                                                            });
                                                        ui.add_space(4.0);
                                                    }
                                                }

                                                let in_progress = ov
                                                    .attempts
                                                    .iter()
                                                    .find(|a| a.state == "inprogress")
                                                    .cloned();
                                                let can_start = ov
                                                    .access_info
                                                    .as_ref()
                                                    .map(|a| a.canattempt)
                                                    .unwrap_or(true);
                                                let needs_password = ov
                                                    .access_info
                                                    .as_ref()
                                                    .map(|a| {
                                                        a.accessrules.iter().any(|r| {
                                                            r.to_ascii_lowercase()
                                                                .contains("password")
                                                        })
                                                    })
                                                    .unwrap_or(false);

                                                if needs_password && in_progress.is_none() {
                                                    ui.add_space(4.0);
                                                    let pwd = state
                                                        .quiz_passwords
                                                        .entry(quiz.id)
                                                        .or_default();
                                                    ui.add(
                                                        TextEdit::singleline(pwd)
                                                            .password(true)
                                                            .desired_width(220.0)
                                                            .hint_text("Quiz password (if required)"),
                                                    );
                                                }

                                                ui.add_space(6.0);
                                                ui.horizontal(|ui| {
                                                    if let Some(att) = in_progress {
                                                        if primary_icon_button(
                                                            ui,
                                                            Icon::ChevronRight,
                                                            "Continue Quiz In-App",
                                                        )
                                                        .clicked()
                                                        {
                                                            action = Some(
                                                                CoursesAction::StartOrResumeQuiz {
                                                                    quiz: quiz.clone(),
                                                                    web_url: module.url.clone(),
                                                                    existing_attempt: Some(att),
                                                                    password: None,
                                                                },
                                                            );
                                                        }
                                                    } else if can_start {
                                                        if primary_icon_button(
                                                            ui,
                                                            Icon::Check,
                                                            "Start Quiz In-App",
                                                        )
                                                        .clicked()
                                                        {
                                                            let pwd = state
                                                                .quiz_passwords
                                                                .get(&quiz.id)
                                                                .cloned()
                                                                .filter(|s| !s.trim().is_empty());
                                                            action = Some(
                                                                CoursesAction::StartOrResumeQuiz {
                                                                    quiz: quiz.clone(),
                                                                    web_url: module.url.clone(),
                                                                    existing_attempt: None,
                                                                    password: pwd,
                                                                },
                                                            );
                                                        }
                                                    }

                                                    if ui
                                                        .add(secondary_button("Refresh", pal))
                                                        .clicked()
                                                    {
                                                        action =
                                                            Some(CoursesAction::LoadQuizOverview(
                                                                quiz.id,
                                                            ));
                                                    }

                                                    if let Some(url) = &module.url {
                                                        if secondary_icon_button(
                                                            ui,
                                                            pal,
                                                            Icon::ExternalLink,
                                                            "Open in Browser",
                                                        )
                                                        .clicked()
                                                        {
                                                            let _ = open::that(url);
                                                        }
                                                    }
                                                });
                                            }
                                        } else {
                                            ui.horizontal(|ui| {
                                                if primary_icon_button(
                                                    ui,
                                                    Icon::Check,
                                                    "Load Quiz & Attempts",
                                                )
                                                .clicked()
                                                {
                                                    action =
                                                        Some(CoursesAction::LoadQuizOverview(
                                                            quiz.id,
                                                        ));
                                                }
                                                if let Some(url) = &module.url {
                                                    if secondary_icon_button(
                                                        ui,
                                                        pal,
                                                        Icon::ExternalLink,
                                                        "Open in Browser",
                                                    )
                                                    .clicked()
                                                    {
                                                        let _ = open::that(url);
                                                    }
                                                }
                                            });
                                        }
                                    });
                                ui.add_space(6.0);
                            }
                        }

                        // Attendance & Mobile Plugin Activity Viewer
                        if module.modname == "attendance"
                            || activity_detail.is_some()
                        {
                            render_activity_plugin_panel(
                                ui,
                                pal,
                                current_user_id,
                                module,
                                grades,
                                activity_detail,
                            );
                        }

                        // Module Files / URLs
                        if !module.contents.is_empty() {
                            for file in &module.contents {
                                Frame::NONE
                                    .fill(pal.bg_card)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            paint_icon(ui, Icon::File, 14.0, MOODLE_BLUE);
                                            ui.add_space(4.0);
                                            let size_txt = format_filesize(file.filesize);
                                            let label = if size_txt.is_empty() {
                                                decode_moodle_text(&file.filename)
                                            } else {
                                                format!(
                                                    "{} ({size_txt})",
                                                    decode_moodle_text(&file.filename)
                                                )
                                            };
                                            ui.label(
                                                RichText::new(label)
                                                    .size(12.5)
                                                    .color(pal.text_primary),
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if let Some(furl) = &file.fileurl {
                                                        if file.content_type == "url" {
                                                            if secondary_icon_button(
                                                                ui,
                                                                pal,
                                                                Icon::ExternalLink,
                                                                "Open Link",
                                                            )
                                                            .clicked()
                                                            {
                                                                let _ = open::that(furl);
                                                            }
                                                        } else {
                                                            if secondary_icon_button(
                                                                ui,
                                                                pal,
                                                                Icon::Download,
                                                                "Save",
                                                            )
                                                            .clicked()
                                                            {
                                                                action = Some(
                                                                    CoursesAction::DownloadFile {
                                                                        url: furl.clone(),
                                                                        filename: file
                                                                            .filename
                                                                            .clone(),
                                                                        open_after: false,
                                                                    },
                                                                );
                                                            }
                                                            if primary_icon_button(
                                                                ui,
                                                                Icon::ExternalLink,
                                                                "Open",
                                                            )
                                                            .clicked()
                                                            {
                                                                action = Some(
                                                                    CoursesAction::DownloadFile {
                                                                        url: furl.clone(),
                                                                        filename: file
                                                                            .filename
                                                                            .clone(),
                                                                        open_after: true,
                                                                    },
                                                                );
                                                            }
                                                            if is_previewable_image(
                                                                &file.filename,
                                                                file.mimetype.as_deref(),
                                                            ) && secondary_icon_button(
                                                                ui,
                                                                pal,
                                                                Icon::Eye,
                                                                "Preview",
                                                            )
                                                            .clicked()
                                                            {
                                                                request_image_preview(
                                                                    ui.ctx(),
                                                                    ImagePreviewRequest {
                                                                        title: file.filename.clone(),
                                                                        source: ImagePreviewSource::RemoteUrl(
                                                                            furl.clone(),
                                                                        ),
                                                                    },
                                                                );
                                                            }
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    });
            }
        });

    action
}

fn toggle_module_expand(
    module: &CourseModule,
    course_id: i64,
    currently_expanded: bool,
    already_loaded: bool,
    state: &mut CoursesViewState,
    action: &mut Option<CoursesAction>,
) {
    if currently_expanded {
        state.expanded_modules.remove(&module.id);
    } else {
        state.expanded_modules.insert(module.id);
        if module.modname == "quiz" {
            *action = Some(CoursesAction::LoadQuizOverview(module.instance));
            return;
        }
        // Trigger mobile plugin content fetch for attendance and any non-file/non-page/non-quiz plugin
        let needs_plugin_fetch = matches!(
            module.modname.as_str(),
            "attendance" | "choice" | "feedback" | "questionnaire" | "checklist" | "scheduler"
                | "h5pactivity" | "lesson" | "workshop" | "wiki" | "glossary"
        );
        if needs_plugin_fetch && !already_loaded {
            *action = Some(CoursesAction::LoadModuleActivity {
                course_id,
                cmid: module.id,
                instance: module.instance,
                modname: module.modname.clone(),
            });
        }
    }
}

fn render_activity_plugin_panel(
    ui: &mut Ui,
    pal: &MoodlePalette,
    current_user_id: i64,
    module: &CourseModule,
    grades: Option<&[GradeItem]>,
    detail: Option<&ActivityDetailData>,
) {
    Frame::NONE
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            // 1. If attendance, show matching Attendance grade summary from Grades right away
            if module.modname == "attendance" {
                if let Some(att_grade) = grades.and_then(|list| {
                    list.iter().find(|g| {
                        g.itemmodule.as_deref() == Some("attendance")
                            || g.itemname
                                .as_deref()
                                .map(|n| decode_moodle_text(n) == decode_moodle_text(&module.name))
                                .unwrap_or(false)
                    })
                }) {
                    let g_val = att_grade
                        .gradeformatted
                        .as_deref()
                        .map(decode_moodle_text)
                        .unwrap_or_else(|| "-".into());
                    let p_val = att_grade
                        .percentageformatted
                        .as_deref()
                        .map(decode_moodle_text)
                        .unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Attendance Score:")
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        pill_badge(
                            ui,
                            &g_val,
                            Color32::from_rgba_unmultiplied(46, 133, 64, 28),
                            MOODLE_GREEN,
                        );
                        if !p_val.is_empty() && p_val != "-" {
                            pill_badge(
                                ui,
                                &p_val,
                                Color32::from_rgba_unmultiplied(15, 108, 191, 26),
                                MOODLE_BLUE,
                            );
                        }
                    });
                    ui.add_space(8.0);
                }
            }

            let Some(data) = detail else {
                ui.label(
                    RichText::new("Click again or open in browser to inspect details.")
                        .size(12.0)
                        .color(pal.text_muted),
                );
                return;
            };

            if data.loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(format!("Loading {}...", decode_moodle_text(&module.name)))
                            .size(12.5)
                            .color(pal.text_muted),
                    );
                });
                return;
            }

            let mut rendered_any = false;

            // 2. Direct Attendance Sessions table if `mod_attendance_get_sessions` succeeded
            if !data.attendance_sessions.is_empty() {
                rendered_any = true;
                ui.label(
                    RichText::new(format!(
                        "Attendance Sessions ({})",
                        data.attendance_sessions.len()
                    ))
                    .size(13.0)
                    .strong()
                    .color(pal.text_primary),
                );
                ui.add_space(6.0);

                egui::Grid::new(("attendance_sessions_grid", module.id))
                    .num_columns(4)
                    .spacing([18.0, 8.0])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Date & Time").size(11.5).strong().color(pal.text_muted));
                        ui.label(RichText::new("Description").size(11.5).strong().color(pal.text_muted));
                        ui.label(RichText::new("Status").size(11.5).strong().color(pal.text_muted));
                        ui.label(RichText::new("Remarks").size(11.5).strong().color(pal.text_muted));
                        ui.end_row();

                        for sess in &data.attendance_sessions {
                            let my_log = sess
                                .attendance_log
                                .iter()
                                .find(|l| l.studentid == current_user_id);
                            let status_label = my_log
                                .and_then(|l| {
                                    sess.statuses.iter().find(|s| s.id == l.statusid)
                                })
                                .map(|s| {
                                    if !s.description.is_empty() {
                                        decode_moodle_text(&s.description)
                                    } else {
                                        s.acronym.clone()
                                    }
                                })
                                .unwrap_or_else(|| "Not recorded".into());
                            let remarks = my_log
                                .map(|l| decode_moodle_text(&l.remarks))
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| "-".into());

                            ui.label(
                                RichText::new(format_timestamp(sess.sessdate))
                                    .size(12.5)
                                    .color(pal.text_primary),
                            );
                            let desc = decode_moodle_text(&sess.description);
                            ui.label(
                                RichText::new(if desc.is_empty() {
                                    "Regular session".into()
                                } else {
                                    desc
                                })
                                .size(12.5)
                                .color(pal.text_secondary),
                            );
                            let s_lower = status_label.to_lowercase();
                            let col = if s_lower.contains("present") || s_lower.contains("prít") {
                                MOODLE_GREEN
                            } else if s_lower.contains("absent") || s_lower.contains("neprít") {
                                MOODLE_RED
                            } else if s_lower.contains("late") || s_lower.contains("excused") {
                                MOODLE_ORANGE
                            } else {
                                pal.text_muted
                            };
                            pill_badge(
                                ui,
                                &status_label,
                                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26),
                                col,
                            );
                            ui.label(RichText::new(remarks).size(12.0).color(pal.text_muted));
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
            }

            // 3. Rendered Moodle Mobile template from `tool_mobile_get_content`
            if let Some(mc) = &data.mobile_content {
                for tpl in &mc.templates {
                    let blocks = parse_mobile_template_blocks(&tpl.html);
                    if !blocks.is_empty() {
                        rendered_any = true;
                        for block in blocks {
                            match block {
                                HtmlBlock::Heading(t) => {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(t)
                                            .size(13.5)
                                            .strong()
                                            .color(pal.text_primary),
                                    );
                                }
                                HtmlBlock::Paragraph(t) => {
                                    ui.label(
                                        RichText::new(t).size(12.5).color(pal.text_secondary),
                                    );
                                }
                                HtmlBlock::Bullet(t) => {
                                    if let Some((label, value)) = t.split_once("  ·  ") {
                                        let row_w = ui.available_width();
                                        let (r, _) = ui.allocate_exact_size(
                                            Vec2::new(row_w, 26.0),
                                            Sense::hover(),
                                        );
                                        if ui.is_rect_visible(r) {
                                            let p = ui.painter();
                                            p.text(
                                                Pos2::new(r.left() + 4.0, r.center().y),
                                                Align2::LEFT_CENTER,
                                                label,
                                                FontId::proportional(12.5),
                                                pal.text_secondary,
                                            );
                                            p.text(
                                                Pos2::new(r.right() - 4.0, r.center().y),
                                                Align2::RIGHT_CENTER,
                                                value,
                                                FontId::proportional(13.0),
                                                pal.text_primary,
                                            );
                                            p.line_segment(
                                                [
                                                    Pos2::new(r.left(), r.bottom()),
                                                    Pos2::new(r.right(), r.bottom()),
                                                ],
                                                Stroke::new(1.0_f32, pal.border_subtle),
                                            );
                                        }
                                    } else {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new("•").color(MOODLE_ORANGE).strong(),
                                            );
                                            ui.label(
                                                RichText::new(t)
                                                    .size(12.5)
                                                    .color(pal.text_primary),
                                            );
                                        });
                                    }
                                }
                                HtmlBlock::Quote(t) => {
                                    ui.label(
                                        RichText::new(t)
                                            .italics()
                                            .size(12.0)
                                            .color(pal.text_muted),
                                    );
                                }
                                HtmlBlock::Link { label, href } => {
                                    if ui
                                        .link(RichText::new(label).color(MOODLE_BLUE))
                                        .clicked()
                                    {
                                        let _ = open::that(&href);
                                    }
                                }
                                HtmlBlock::CodeBlock { code, .. } => {
                                    ui.label(
                                        RichText::new(code)
                                            .font(FontId::monospace(12.0))
                                            .color(pal.text_primary),
                                    );
                                }
                                HtmlBlock::Table { headers, rows } => {
                                    if !headers.is_empty() {
                                        ui.label(
                                            RichText::new(headers.join("  ·  "))
                                                .size(12.0)
                                                .strong()
                                                .color(pal.text_primary),
                                        );
                                    }
                                    for row in rows {
                                        ui.label(
                                            RichText::new(row.join("  ·  "))
                                                .size(12.0)
                                                .color(pal.text_secondary),
                                        );
                                    }
                                }
                                HtmlBlock::Image { src, alt } => {
                                    let title = if alt.is_empty() {
                                        "Embedded image".to_string()
                                    } else {
                                        alt
                                    };
                                    if secondary_icon_button(ui, pal, Icon::Eye, &title).clicked() {
                                        request_image_preview(
                                            ui.ctx(),
                                            ImagePreviewRequest {
                                                title,
                                                source: ImagePreviewSource::RemoteUrl(src),
                                            },
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if !rendered_any {
                let msg = data.error.as_deref().unwrap_or(
                    "This activity does not expose detailed student data via Moodle Mobile Web Services.",
                );
                ui.label(RichText::new(msg).size(12.5).color(pal.text_muted));
            }

            if let Some(url) = &module.url {
                if !url.is_empty() {
                    ui.add_space(8.0);
                    if secondary_icon_button(ui, pal, Icon::ExternalLink, "Open Full View in Browser")
                        .clicked()
                    {
                        let _ = open::that(url);
                    }
                }
            }
        });
}

fn render_assignment_card(
    ui: &mut Ui,
    pal: &MoodlePalette,
    site_url: &str,
    assign: &Assignment,
    status: Option<&SubmissionStatusResponse>,
    state: &mut CoursesViewState,
) -> Option<CoursesAction> {
    let mut action = None;
    let is_selected = state.selected_assignment_id == Some(assign.id);
    let is_uploading = state.uploading_assignment_id == Some(assign.id);

    section_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(
                    RichText::new(decode_moodle_text(&assign.name))
                        .size(15.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.horizontal(|ui| {
                    let (rel, col) = format_relative_due(assign.duedate);
                    pill_badge(
                        ui,
                        &rel,
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26),
                        col,
                    );
                    if assign.duedate > 0 {
                        ui.label(
                            RichText::new(format!("Due: {}", format_timestamp(assign.duedate)))
                                .size(11.5)
                                .color(pal.text_muted),
                        );
                    }
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_only_button(ui, pal, Icon::ExternalLink, "Open in browser").clicked() {
                    let url = format!("{site_url}/mod/assign/view.php?id={}", assign.cmid);
                    let _ = open::that(url);
                }
                let btn_lbl = if is_selected {
                    "Hide Submission"
                } else {
                    "Submit / Status"
                };
                if primary_icon_button(ui, Icon::Upload, btn_lbl).clicked() {
                    if is_selected {
                        state.selected_assignment_id = None;
                    } else {
                        state.selected_assignment_id = Some(assign.id);
                        action = Some(CoursesAction::LoadAssignmentStatus(assign.id));
                    }
                }
            });
        });

        if !assign.intro.trim().is_empty() {
            ui.add_space(8.0);
            render_html(ui, pal, &assign.intro);
        }

        if !assign.introattachments.is_empty() {
            ui.add_space(8.0);
            for att in &assign.introattachments {
                ui.horizontal(|ui| {
                    paint_icon(ui, Icon::Paperclip, 14.0, pal.text_muted);
                    ui.label(
                        RichText::new(format!(
                            "{} ({})",
                            decode_moodle_text(&att.filename),
                            format_filesize(att.filesize)
                        ))
                        .size(12.5)
                        .color(pal.text_secondary),
                    );
                    if is_previewable_image(&att.filename, att.mimetype.as_deref())
                        && secondary_icon_button(ui, pal, Icon::Eye, "Preview").clicked()
                    {
                        request_image_preview(
                            ui.ctx(),
                            ImagePreviewRequest {
                                title: decode_moodle_text(&att.filename),
                                source: ImagePreviewSource::RemoteUrl(att.fileurl.clone()),
                            },
                        );
                    }
                    if secondary_icon_button(ui, pal, Icon::Download, "Open").clicked() {
                        action = Some(CoursesAction::DownloadFile {
                            url: att.fileurl.clone(),
                            filename: att.filename.clone(),
                            open_after: true,
                        });
                    }
                });
            }
        }

        if is_selected {
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(10.0);

            if let Some(st) = status {
                if let Some(attempt) = &st.lastattempt {
                    let sub_status = attempt
                        .submission
                        .as_ref()
                        .map(|s| s.status.as_str())
                        .unwrap_or("new");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Submission status:").size(12.5).strong());
                        let col = if sub_status == "submitted" {
                            MOODLE_GREEN
                        } else if sub_status == "draft" {
                            MOODLE_ORANGE
                        } else {
                            MOODLE_RED
                        };
                        pill_badge(
                            ui,
                            &format_moodle_status(sub_status),
                            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 28),
                            col,
                        );
                        ui.label(
                            RichText::new(format!(
                                "Grading: {}",
                                format_moodle_status(&attempt.gradingstatus)
                            ))
                            .size(12.0)
                            .color(pal.text_muted),
                        );
                        if let Some(sub) = &attempt.submission {
                            if sub.timemodified > 0 {
                                ui.label(
                                    RichText::new(format!(
                                        "· Updated: {}",
                                        format_timestamp(sub.timemodified)
                                    ))
                                    .size(11.5)
                                    .color(pal.text_muted),
                                );
                            }
                        }
                    });

                    // Already uploaded files on Moodle
                    if let Some(sub) = &attempt.submission {
                        let submitted_files: Vec<_> = sub
                            .plugins
                            .iter()
                            .filter(|p| p.plugin_type == "file")
                            .flat_map(|p| p.fileareas.iter())
                            .flat_map(|fa| fa.files.iter())
                            .collect();

                        if !submitted_files.is_empty() {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Your uploaded files")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(4.0);
                            for f in submitted_files {
                                Frame::NONE
                                    .fill(pal.bg_subtle)
                                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(12, 7))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            paint_icon(ui, Icon::File, 14.0, MOODLE_GREEN);
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} ({})",
                                                    decode_moodle_text(&f.filename),
                                                    format_filesize(f.filesize)
                                                ))
                                                .size(12.5)
                                                .color(pal.text_primary),
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if !f.fileurl.is_empty()
                                                        && secondary_icon_button(
                                                            ui,
                                                            pal,
                                                            Icon::Download,
                                                            "Open",
                                                        )
                                                        .clicked()
                                                    {
                                                        action =
                                                            Some(CoursesAction::DownloadFile {
                                                                url: f.fileurl.clone(),
                                                                filename: f.filename.clone(),
                                                                open_after: true,
                                                            });
                                                    }
                                                    if !f.fileurl.is_empty()
                                                        && is_previewable_image(&f.filename, None)
                                                        && secondary_icon_button(
                                                            ui,
                                                            pal,
                                                            Icon::Eye,
                                                            "Preview",
                                                        )
                                                        .clicked()
                                                    {
                                                        request_image_preview(
                                                            ui.ctx(),
                                                            ImagePreviewRequest {
                                                                title: decode_moodle_text(
                                                                    &f.filename,
                                                                ),
                                                                source:
                                                                    ImagePreviewSource::RemoteUrl(
                                                                        f.fileurl.clone(),
                                                                    ),
                                                            },
                                                        );
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    }

                    // FULL GRADED FEEDBACK CARD (Grade + Graded Date + Feedback Comments + Feedback Files / Annotated PDFs)
                    if let Some(fb) = &st.feedback {
                        let clean_grade = decode_moodle_text(&fb.gradefordisplay);
                        let comments: Vec<String> = fb
                            .plugins
                            .iter()
                            .flat_map(|p| p.editorfields.iter())
                            .map(|ef| ef.text.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();
                        let fb_files: Vec<_> = fb
                            .plugins
                            .iter()
                            .flat_map(|p| p.fileareas.iter())
                            .flat_map(|fa| fa.files.iter())
                            .collect();

                        if !clean_grade.is_empty() || !comments.is_empty() || !fb_files.is_empty() {
                            ui.add_space(10.0);
                            Frame::NONE
                                .fill(Color32::from_rgba_unmultiplied(46, 133, 64, 16))
                                .stroke(Stroke::new(1.0_f32, MOODLE_GREEN))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(Margin::symmetric(14, 12))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Feedback & Grade")
                                                .size(13.5)
                                                .strong()
                                                .color(pal.text_primary),
                                        );
                                        if !clean_grade.is_empty() {
                                            pill_badge(
                                                ui,
                                                &clean_grade,
                                                MOODLE_GREEN,
                                                Color32::WHITE,
                                            );
                                        }
                                        if fb.gradeddate > 0 {
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "Graded: {}",
                                                            format_timestamp(fb.gradeddate)
                                                        ))
                                                        .size(11.5)
                                                        .color(pal.text_muted),
                                                    );
                                                },
                                            );
                                        }
                                    });

                                    if !comments.is_empty() {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new("Feedback comments")
                                                .size(12.0)
                                                .strong()
                                                .color(pal.text_secondary),
                                        );
                                        ui.add_space(3.0);
                                        for c_html in &comments {
                                            render_html(ui, pal, c_html);
                                        }
                                    }

                                    if !fb_files.is_empty() {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new("Feedback files")
                                                .size(12.0)
                                                .strong()
                                                .color(pal.text_secondary),
                                        );
                                        ui.add_space(4.0);
                                        for f in fb_files {
                                            Frame::NONE
                                                .fill(pal.bg_card)
                                                .stroke(Stroke::new(1.0_f32, pal.border))
                                                .corner_radius(CornerRadius::same(7))
                                                .inner_margin(Margin::symmetric(10, 6))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(ui.available_width());
                                                    ui.horizontal(|ui| {
                                                        paint_icon(
                                                            ui,
                                                            Icon::Paperclip,
                                                            14.0,
                                                            MOODLE_GREEN,
                                                        );
                                                        ui.add_space(4.0);
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{} ({})",
                                                                decode_moodle_text(&f.filename),
                                                                format_filesize(f.filesize)
                                                            ))
                                                            .size(12.5)
                                                            .color(pal.text_primary),
                                                        );
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if !f.fileurl.is_empty()
                                                                    && primary_icon_button(
                                                                        ui,
                                                                        Icon::Download,
                                                                        "Open",
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    action = Some(
                                                                        CoursesAction::DownloadFile {
                                                                            url: f.fileurl.clone(),
                                                                            filename: f
                                                                                .filename
                                                                                .clone(),
                                                                            open_after: true,
                                                                        },
                                                                    );
                                                                }
                                                                if !f.fileurl.is_empty()
                                                                    && is_previewable_image(
                                                                        &f.filename,
                                                                        None,
                                                                    )
                                                                    && secondary_icon_button(
                                                                        ui,
                                                                        pal,
                                                                        Icon::Eye,
                                                                        "Preview",
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    request_image_preview(
                                                                        ui.ctx(),
                                                                        ImagePreviewRequest {
                                                                            title: decode_moodle_text(
                                                                                &f.filename,
                                                                            ),
                                                                            source: ImagePreviewSource::RemoteUrl(
                                                                                f.fileurl.clone(),
                                                                            ),
                                                                        },
                                                                    );
                                                                }
                                                            },
                                                        );
                                                    });
                                                });
                                            ui.add_space(4.0);
                                        }
                                    }
                                });
                        }
                    }

                    // Native File Upload & Submission Panel
                    if attempt.canedit || attempt.cansubmit || sub_status != "submitted" {
                        ui.add_space(12.0);
                        Frame::NONE
                            .fill(pal.bg_subtle)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(14, 12))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Upload & Submit Assignment")
                                            .size(13.5)
                                            .strong()
                                            .color(pal.text_primary),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.add_enabled_ui(!is_uploading, |ui| {
                                            if secondary_icon_button(
                                                ui,
                                                pal,
                                                Icon::Plus,
                                                "Choose File(s)...",
                                            )
                                            .clicked()
                                            {
                                                action =
                                                    Some(CoursesAction::PickFilesForAssignment(
                                                        assign.id,
                                                    ));
                                            }
                                        });
                                    });
                                });

                                ui.add_space(8.0);

                                let mut remove_idx: Option<usize> = None;
                                if let Some(files) = state.staged_files.get(&assign.id) {
                                    if files.is_empty() {
                                        ui.label(
                                            RichText::new("No files attached yet. Drag & drop files here or click \"Choose File(s)...\" to attach files from your PC.")
                                                .size(12.0)
                                                .color(pal.text_muted),
                                        );
                                    } else {
                                        for (idx, path) in files.iter().enumerate() {
                                            let fname = path
                                                .file_name()
                                                .and_then(|n| n.to_str())
                                                .unwrap_or("file");
                                            let fsize = std::fs::metadata(path)
                                                .map(|m| format_filesize(m.len() as i64))
                                                .unwrap_or_default();
                                            Frame::NONE
                                                .fill(pal.bg_card)
                                                .stroke(Stroke::new(1.0_f32, pal.border))
                                                .corner_radius(CornerRadius::same(7))
                                                .inner_margin(Margin::symmetric(12, 6))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(ui.available_width());
                                                    ui.horizontal(|ui| {
                                                        paint_icon(
                                                            ui,
                                                            Icon::Paperclip,
                                                            14.0,
                                                            MOODLE_ORANGE,
                                                        );
                                                        ui.add_space(4.0);
                                                        ui.label(
                                                            RichText::new(if fsize.is_empty() {
                                                                fname.to_string()
                                                            } else {
                                                                format!("{fname} ({fsize})")
                                                            })
                                                            .size(12.5)
                                                            .color(pal.text_primary),
                                                        );
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if icon_only_button(
                                                                    ui,
                                                                    pal,
                                                                    Icon::Close,
                                                                    "Remove file",
                                                                )
                                                                .clicked()
                                                                {
                                                                    remove_idx = Some(idx);
                                                                }
                                                                if is_previewable_image(fname, None)
                                                                    && secondary_icon_button(
                                                                        ui,
                                                                        pal,
                                                                        Icon::Eye,
                                                                        "Preview",
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    request_image_preview(
                                                                        ui.ctx(),
                                                                        ImagePreviewRequest {
                                                                            title: fname.to_string(),
                                                                            source: ImagePreviewSource::LocalFile(
                                                                                path.clone(),
                                                                            ),
                                                                        },
                                                                    );
                                                                }
                                                            },
                                                        );
                                                    });
                                                });
                                            ui.add_space(4.0);
                                        }
                                    }
                                } else {
                                    ui.label(
                                        RichText::new("No files attached yet. Drag & drop files here or click \"Choose File(s)...\" to attach files from your PC.")
                                            .size(12.0)
                                            .color(pal.text_muted),
                                    );
                                }
                                if let Some(idx) = remove_idx {
                                    if let Some(files) = state.staged_files.get_mut(&assign.id) {
                                        if idx < files.len() {
                                            files.remove(idx);
                                        }
                                    }
                                }

                                ui.add_space(8.0);
                                let draft_text =
                                    state.online_text_drafts.entry(assign.id).or_default();
                                ui.add_sized(
                                    [ui.available_width(), 56.0],
                                    TextEdit::multiline(draft_text)
                                        .hint_text("Optional online text / submission comment..."),
                                );

                                ui.add_space(10.0);
                                let staged_vec = state
                                    .staged_files
                                    .get(&assign.id)
                                    .cloned()
                                    .unwrap_or_default();
                                let text_val = state
                                    .online_text_drafts
                                    .get(&assign.id)
                                    .cloned()
                                    .unwrap_or_default();
                                let can_upload = !is_uploading
                                    && (!staged_vec.is_empty() || !text_val.trim().is_empty());

                                ui.horizontal(|ui| {
                                    ui.add_enabled_ui(can_upload, |ui| {
                                        if primary_icon_button(
                                            ui,
                                            Icon::Upload,
                                            if is_uploading {
                                                "Uploading..."
                                            } else {
                                                "Upload & Save Submission"
                                            },
                                        )
                                        .clicked()
                                        {
                                            action = Some(
                                                CoursesAction::UploadAndSubmitAssignment {
                                                    assign_id: assign.id,
                                                    files: staged_vec,
                                                    online_text: text_val,
                                                },
                                            );
                                        }
                                    });

                                    if attempt.cansubmit && sub_status == "draft" && !is_uploading {
                                        if secondary_icon_button(
                                            ui,
                                            pal,
                                            Icon::Check,
                                            "Finalize for Grading",
                                        )
                                        .clicked()
                                        {
                                            action = Some(
                                                CoursesAction::FinalizeAssignmentSubmission(
                                                    assign.id,
                                                ),
                                            );
                                        }
                                    }

                                    if is_uploading {
                                        ui.spinner();
                                    }
                                });
                            });
                    }
                }
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Loading submission status...");
                });
            }
        }
    });

    action
}

fn render_forums_tab(
    ui: &mut Ui,
    pal: &MoodlePalette,
    forums: Option<&[Forum]>,
    forum_discussions: &HashMap<i64, Vec<ForumDiscussion>>,
    discussion_posts: &HashMap<i64, Vec<ForumPost>>,
    state: &mut CoursesViewState,
) -> Option<CoursesAction> {
    let mut action = None;

    let Some(forums) = forums else {
        ui.label(RichText::new("Loading forums...").color(pal.text_muted));
        return None;
    };

    if forums.is_empty() {
        section_card_frame(pal).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("No forums in this course.").color(pal.text_muted));
        });
        return None;
    }

    if let Some(disc_id) = state.selected_discussion_id {
        if secondary_icon_button(ui, pal, Icon::ArrowLeft, "Discussions").clicked() {
            state.selected_discussion_id = None;
            return None;
        }
        ui.add_space(10.0);
        if let Some(posts) = discussion_posts.get(&disc_id) {
            for post in posts {
                section_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(decode_moodle_text(&post.subject))
                                .size(14.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format_timestamp(post.timecreated))
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                        });
                    });
                    if let Some(author) = &post.author {
                        ui.label(
                            RichText::new(decode_moodle_text(&author.fullname))
                                .size(12.0)
                                .color(MOODLE_ORANGE),
                        );
                    }
                    ui.add_space(6.0);
                    render_html(ui, pal, &post.message);
                });
                ui.add_space(8.0);
            }

            if let Some(first_post) = posts.first() {
                ui.add_space(4.0);
                section_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Post a Reply")
                            .size(14.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    if state.reply_subject.is_empty() {
                        state.reply_subject =
                            format!("Re: {}", decode_moodle_text(&first_post.subject));
                    }
                    ui.add_sized(
                        [ui.available_width(), 32.0],
                        TextEdit::singleline(&mut state.reply_subject).hint_text("Subject"),
                    );
                    ui.add_sized(
                        [ui.available_width(), 72.0],
                        TextEdit::multiline(&mut state.reply_body)
                            .hint_text("Write your reply..."),
                    );
                    ui.add_enabled_ui(!state.reply_body.trim().is_empty(), |ui| {
                        if primary_icon_button(ui, Icon::Send, "Send Reply").clicked() {
                            action = Some(CoursesAction::ReplyToForumPost {
                                discussion_id: disc_id,
                                post_id: first_post.id,
                                subject: state.reply_subject.clone(),
                                message: state.reply_body.clone(),
                            });
                            state.reply_body.clear();
                        }
                    });
                });
            }
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading posts...");
            });
        }
        return action;
    }

    ui.horizontal_wrapped(|ui| {
        for f in forums {
            let selected = state.selected_forum_id == Some(f.id);
            let label = decode_moodle_text(&f.name);
            let btn = if selected {
                primary_button(&label)
            } else {
                secondary_button(&label, pal)
            };
            if ui.add(btn).clicked() {
                state.selected_forum_id = Some(f.id);
                action = Some(CoursesAction::LoadForumDiscussions(f.id));
            }
        }
    });

    ui.add_space(10.0);

    let active_forum_id = state.selected_forum_id.or_else(|| forums.first().map(|f| f.id));
    if let Some(fid) = active_forum_id {
        if let Some(discs) = forum_discussions.get(&fid) {
            if discs.is_empty() {
                section_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("No discussions in this forum yet.").color(pal.text_muted),
                    );
                });
            } else {
                for d in discs {
                    let disc_id = if d.discussion > 0 { d.discussion } else { d.id };
                    section_card_frame(pal).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                let title = decode_moodle_text(if d.name.is_empty() {
                                    &d.subject
                                } else {
                                    &d.name
                                });
                                ui.label(
                                    RichText::new(title)
                                        .size(14.0)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {} · {} replies",
                                        decode_moodle_text(&d.userfullname),
                                        format_timestamp(d.timemodified),
                                        d.numreplies
                                    ))
                                    .size(11.5)
                                    .color(pal.text_muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add(secondary_button("Open", pal)).clicked() {
                                    state.selected_discussion_id = Some(disc_id);
                                    state.reply_subject.clear();
                                    action = Some(CoursesAction::LoadDiscussionPosts(disc_id));
                                }
                            });
                        });
                    });
                    ui.add_space(8.0);
                }
            }
        } else if ui.add(primary_button("Load Discussions")).clicked() {
            state.selected_forum_id = Some(fid);
            action = Some(CoursesAction::LoadForumDiscussions(fid));
        }
    }

    action
}

fn render_grades_tab(ui: &mut Ui, pal: &MoodlePalette, grades: Option<&[GradeItem]>) {
    let Some(items) = grades else {
        ui.label(RichText::new("Loading grades...").color(pal.text_muted));
        return;
    };

    if items.is_empty() {
        section_card_frame(pal).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("No grades recorded for this course yet.").color(pal.text_muted),
            );
        });
        return;
    }

    section_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        // Custom full-width padded gradebook table (consistent 16px horizontal padding & crisp alignment)
        let table_w = ui.available_width();
        let col_x = [
            0.0,
            table_w * 0.48,
            table_w * 0.62,
            table_w * 0.76,
            table_w * 0.88,
        ];
        let pad_x = 14.0;

        // Table Header Row
        let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(table_w, 30.0), Sense::hover());
        if ui.is_rect_visible(hdr_rect) {
            let p = ui.painter();
            let headers = ["Grade item", "Grade", "Percentage", "Range", "Weight"];
            for (i, title) in headers.iter().enumerate() {
                p.text(
                    Pos2::new(hdr_rect.left() + col_x[i] + pad_x, hdr_rect.center().y),
                    Align2::LEFT_CENTER,
                    *title,
                    FontId::proportional(12.0),
                    pal.text_muted,
                );
            }
            p.line_segment(
                [
                    Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
                    Pos2::new(hdr_rect.right(), hdr_rect.bottom()),
                ],
                Stroke::new(1.0_f32, pal.border),
            );
        }

        ui.add_space(4.0);

        // Table Data Rows
        for (idx, g) in items.iter().enumerate() {
            let raw_name = g
                .itemname
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if g.itemtype == "course" {
                    "Course Total"
                } else {
                    "Item"
                });
            let name = decode_moodle_text(raw_name);
            let grade_str = g
                .gradeformatted
                .as_deref()
                .map(decode_moodle_text)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "-".into());
            let pct_str = g
                .percentageformatted
                .as_deref()
                .map(decode_moodle_text)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "-".into());
            let weight_str = g
                .weightformatted
                .as_deref()
                .map(decode_moodle_text)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "-".into());
            let range = match (g.grademin, g.grademax) {
                (Some(min), Some(max)) => format!("{min:.0} – {max:.0}"),
                _ => "-".into(),
            };

            let is_total = g.itemtype == "course";
            let row_h = 38.0;
            let (row_rect, _) = ui.allocate_exact_size(Vec2::new(table_w, row_h), Sense::hover());

            if ui.is_rect_visible(row_rect) {
                let p = ui.painter();
                if is_total {
                    p.rect_filled(row_rect, CornerRadius::same(7), pal.orange_soft);
                } else if idx % 2 == 0 {
                    p.rect_filled(row_rect, CornerRadius::same(7), pal.bg_subtle);
                }

                let max_name_chars = ((col_x[1] - pad_x * 2.0) / 7.2).max(16.0) as usize;
                p.text(
                    Pos2::new(row_rect.left() + col_x[0] + pad_x, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    truncate_ellipsis(&name, max_name_chars),
                    FontId::proportional(if is_total { 13.5 } else { 13.0 }),
                    if is_total {
                        MOODLE_ORANGE
                    } else {
                        pal.text_primary
                    },
                );
                p.text(
                    Pos2::new(row_rect.left() + col_x[1] + pad_x, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    &grade_str,
                    FontId::proportional(13.0),
                    if grade_str == "-" {
                        pal.text_muted
                    } else {
                        pal.text_primary
                    },
                );
                p.text(
                    Pos2::new(row_rect.left() + col_x[2] + pad_x, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    &pct_str,
                    FontId::proportional(13.0),
                    if pct_str == "-" {
                        pal.text_muted
                    } else {
                        MOODLE_BLUE
                    },
                );
                p.text(
                    Pos2::new(row_rect.left() + col_x[3] + pad_x, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    &range,
                    FontId::proportional(12.5),
                    pal.text_muted,
                );
                p.text(
                    Pos2::new(row_rect.left() + col_x[4] + pad_x, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    &weight_str,
                    FontId::proportional(12.5),
                    pal.text_muted,
                );
            }
            ui.add_space(3.0);
        }

        let feedbacks: Vec<(String, String)> = items
            .iter()
            .filter_map(|g| {
                let fb = g.feedback.as_deref().map(decode_moodle_text)?;
                if fb.is_empty() {
                    return None;
                }
                let title = g
                    .itemname
                    .as_deref()
                    .map(decode_moodle_text)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Course Total".into());
                Some((title, fb))
            })
            .collect();

        if !feedbacks.is_empty() {
            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);
            ui.label(
                RichText::new("Teacher Feedback")
                    .size(13.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(6.0);
            for (title, fb) in feedbacks {
                Frame::NONE
                    .fill(pal.bg_subtle)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new(title).size(12.5).strong().color(MOODLE_ORANGE));
                        ui.add_space(2.0);
                        ui.label(RichText::new(fb).size(13.0).color(pal.text_secondary));
                    });
                ui.add_space(6.0);
            }
        }
    });
}
