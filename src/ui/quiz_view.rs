//! Native interactive Moodle Quiz Runner and Attempt Review views.

use std::collections::HashMap;

use chrono::Utc;
use egui::{Align, Color32, ComboBox, CornerRadius, Frame, Layout, Margin, RichText, Stroke, TextEdit, Ui};

use crate::api::{
    QuizAccessInfo, QuizAttempt, QuizAttemptReviewResponse, QuizModule, QuizQuestion,
};
use crate::core::html::{decode_moodle_text, format_moodle_status};
use crate::core::quiz_parser::{
    collect_question_submission_data, parse_quiz_question_html, ParsedQuizQuestion, QuizInputKind,
};

use super::icons::{paint_icon, Icon};
use super::theme::{
    action_button, compact_card_frame, format_timestamp, moodle_checkbox, pill_badge,
    primary_icon_button, secondary_button, secondary_icon_button, MoodlePalette, MOODLE_BLUE,
    MOODLE_GREEN, MOODLE_ORANGE, MOODLE_RED,
};

/// Cached overview (access rules & attempt history) for a quiz inside a course.
#[derive(Debug, Clone, Default)]
pub struct QuizOverviewData {
    pub loading: bool,
    pub access_info: Option<QuizAccessInfo>,
    pub attempts: Vec<QuizAttempt>,
    pub error: Option<String>,
}

/// Active interactive quiz-taking session rendered inside the Courses view.
#[derive(Debug, Clone)]
pub struct ActiveQuizSession {
    pub quiz: QuizModule,
    pub web_url: Option<String>,
    pub attempt: QuizAttempt,
    pub current_page: i64,
    pub next_page: i64,
    pub questions: Vec<QuizQuestion>,
    pub parsed_questions: Vec<ParsedQuizQuestion>,
    pub answers: HashMap<String, String>,
    pub checked_boxes: HashMap<String, bool>,
    pub busy: bool,
    pub confirm_finish: bool,
    pub error: Option<String>,
}

impl ActiveQuizSession {
    pub fn new(
        quiz: QuizModule,
        web_url: Option<String>,
        attempt: QuizAttempt,
        page: i64,
        next_page: i64,
        questions: Vec<QuizQuestion>,
    ) -> Self {
        let mut session = Self {
            quiz,
            web_url,
            attempt,
            current_page: page,
            next_page,
            questions: Vec::new(),
            parsed_questions: Vec::new(),
            answers: HashMap::new(),
            checked_boxes: HashMap::new(),
            busy: false,
            confirm_finish: false,
            error: None,
        };
        session.load_page(page, next_page, questions);
        session
    }

    pub fn load_page(&mut self, page: i64, next_page: i64, questions: Vec<QuizQuestion>) {
        self.current_page = page;
        self.next_page = next_page;
        self.parsed_questions = questions
            .iter()
            .map(|q| parse_quiz_question_html(&q.html, &q.question_type))
            .collect();

        // Seed answer maps with Moodle's saved initial values if not already edited locally
        for pq in &self.parsed_questions {
            match &pq.input {
                QuizInputKind::SingleChoice {
                    field_name,
                    initial_value,
                    ..
                } => {
                    if let Some(val) = initial_value {
                        self.answers
                            .entry(field_name.clone())
                            .or_insert_with(|| val.clone());
                    }
                }
                QuizInputKind::MultiChoice { options } => {
                    for opt in options {
                        self.checked_boxes
                            .entry(opt.field_name.clone())
                            .or_insert(opt.initial_checked);
                    }
                }
                QuizInputKind::TextInput {
                    field_name,
                    initial_value,
                    ..
                } => {
                    self.answers
                        .entry(field_name.clone())
                        .or_insert_with(|| initial_value.clone());
                }
                QuizInputKind::Matching { rows } => {
                    for row in rows {
                        self.answers
                            .entry(row.field_name.clone())
                            .or_insert_with(|| row.initial_value.clone());
                    }
                }
                QuizInputKind::InfoOnly | QuizInputKind::Unsupported(_) => {}
            }
        }
        self.questions = questions;
        self.busy = false;
        self.confirm_finish = false;
        self.error = None;
    }

    pub fn collect_current_page_payload(&self) -> Vec<(String, String)> {
        let mut payload = Vec::new();
        for pq in &self.parsed_questions {
            payload.extend(collect_question_submission_data(
                pq,
                &self.answers,
                &self.checked_boxes,
            ));
        }
        payload
    }
}

/// Completed quiz attempt review session.
#[derive(Debug, Clone)]
pub struct QuizReviewSession {
    pub quiz_name: String,
    pub web_url: Option<String>,
    pub review: QuizAttemptReviewResponse,
    pub parsed_questions: Vec<ParsedQuizQuestion>,
}

impl QuizReviewSession {
    pub fn new(
        quiz_name: String,
        web_url: Option<String>,
        review: QuizAttemptReviewResponse,
    ) -> Self {
        let parsed_questions = review
            .questions
            .iter()
            .map(|q| parse_quiz_question_html(&q.html, &q.question_type))
            .collect();
        Self {
            quiz_name,
            web_url,
            review,
            parsed_questions,
        }
    }
}

pub enum QuizRunnerAction {
    Close,
    SaveAndGoToPage {
        attempt_id: i64,
        data: Vec<(String, String)>,
        target_page: i64,
    },
    SaveCurrentPage {
        attempt_id: i64,
        data: Vec<(String, String)>,
        current_page: i64,
    },
    SubmitAndFinish {
        attempt_id: i64,
        quiz_id: i64,
        data: Vec<(String, String)>,
    },
}

/// Renders the native interactive quiz-taking runner.
pub fn render_quiz_runner(
    ui: &mut Ui,
    pal: &MoodlePalette,
    session: &mut ActiveQuizSession,
) -> Option<QuizRunnerAction> {
    let mut action = None;
    let total_pages = session.attempt.total_pages().max(session.current_page + 1);

    // Header bar
    ui.horizontal(|ui| {
        if secondary_icon_button(ui, pal, Icon::ArrowLeft, "Back to Course").clicked() {
            action = Some(QuizRunnerAction::Close);
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(decode_moodle_text(&session.quiz.name))
                .size(18.0)
                .strong()
                .color(pal.text_primary),
        );
        pill_badge(
            ui,
            &format!("Attempt #{}", session.attempt.attempt.max(1)),
            pal.bg_subtle,
            pal.text_secondary,
        );
        pill_badge(
            ui,
            &format!("Page {} of {}", session.current_page + 1, total_pages),
            pal.orange_soft,
            MOODLE_ORANGE,
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(url) = &session.web_url {
                if secondary_icon_button(ui, pal, Icon::ExternalLink, "Open in Browser").clicked() {
                    let _ = open::that(url);
                }
            }
            if session.quiz.timelimit > 0 && session.attempt.timestart > 0 {
                let deadline = session.attempt.timestart + session.quiz.timelimit;
                let remaining = (deadline - Utc::now().timestamp()).max(0);
                let mins = remaining / 60;
                let secs = remaining % 60;
                let (bg, fg) = if remaining <= 120 {
                    (Color32::from_rgba_unmultiplied(202, 49, 32, 30), MOODLE_RED)
                } else {
                    (pal.bg_subtle, pal.text_primary)
                };
                pill_badge(ui, &format!("Time left: {mins:02}:{secs:02}"), bg, fg);
            }
        });
    });

    ui.add_space(10.0);

    if let Some(err) = &session.error {
        Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(202, 49, 32, 22))
            .stroke(Stroke::new(1.0_f32, MOODLE_RED))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(err).size(12.5).color(MOODLE_RED));
            });
        ui.add_space(8.0);
    }

    // Question list scroll area
    egui::ScrollArea::vertical()
        .id_salt("quiz_runner_scroll")
        .show(ui, |ui| {
            if session.questions.is_empty() {
                compact_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("No questions found on this page.")
                            .size(13.0)
                            .color(pal.text_muted),
                    );
                });
            }

            let count = session.questions.len().min(session.parsed_questions.len());
            for idx in 0..count {
                let q = &session.questions[idx];
                let pq = &session.parsed_questions[idx];

                compact_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let q_num = q
                            .number
                            .as_deref()
                            .filter(|s| !s.is_empty())
                            .map(|n| format!("Question {n}"))
                            .unwrap_or_else(|| format!("Question {}", q.slot));
                        ui.label(
                            RichText::new(q_num)
                                .size(13.5)
                                .strong()
                                .color(MOODLE_ORANGE),
                        );
                        if let Some(maxm) = q.maxmark {
                            pill_badge(
                                ui,
                                &format!("Marked out of {:.2}", maxm),
                                pal.bg_subtle,
                                pal.text_muted,
                            );
                        }
                        if let Some(st) = &q.status {
                            if !st.is_empty() {
                                pill_badge(ui, st, pal.bg_subtle, pal.text_secondary);
                            }
                        }
                    });
                    ui.add_space(6.0);

                    if !pq.prompt.is_empty() {
                        ui.label(
                            RichText::new(&pq.prompt)
                                .size(13.5)
                                .color(pal.text_primary),
                        );
                        ui.add_space(10.0);
                    }

                    match &pq.input {
                        QuizInputKind::SingleChoice {
                            field_name,
                            options,
                            ..
                        } => {
                            let current = session
                                .answers
                                .get(field_name)
                                .cloned()
                                .unwrap_or_default();
                            for opt in options {
                                let selected = current == opt.value;
                                if ui
                                    .radio(
                                        selected,
                                        RichText::new(&opt.label)
                                            .size(13.0)
                                            .color(pal.text_primary),
                                    )
                                    .clicked()
                                {
                                    session
                                        .answers
                                        .insert(field_name.clone(), opt.value.clone());
                                }
                                ui.add_space(3.0);
                            }
                        }
                        QuizInputKind::MultiChoice { options } => {
                            for opt in options {
                                let entry = session
                                    .checked_boxes
                                    .entry(opt.field_name.clone())
                                    .or_insert(opt.initial_checked);
                                moodle_checkbox(ui, pal, entry, &opt.label);
                                ui.add_space(3.0);
                            }
                        }
                        QuizInputKind::TextInput {
                            field_name,
                            multiline,
                            ..
                        } => {
                            let buf = session.answers.entry(field_name.clone()).or_default();
                            if *multiline {
                                ui.add(
                                    TextEdit::multiline(buf)
                                        .desired_rows(5)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("Type your response here..."),
                                );
                            } else {
                                ui.add(
                                    TextEdit::singleline(buf)
                                        .desired_width(360.0)
                                        .hint_text("Enter your answer..."),
                                );
                            }
                        }
                        QuizInputKind::Matching { rows } => {
                            for (r_idx, row) in rows.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&row.prompt)
                                            .size(13.0)
                                            .color(pal.text_primary),
                                    );
                                    ui.add_space(8.0);
                                    let current_val = session
                                        .answers
                                        .entry(row.field_name.clone())
                                        .or_insert_with(|| row.initial_value.clone());
                                    let current_lbl = row
                                        .options
                                        .iter()
                                        .find(|(v, _)| v == current_val)
                                        .map(|(_, l)| l.as_str())
                                        .unwrap_or("Choose...");
                                    ComboBox::from_id_salt((
                                        "quiz_match",
                                        q.slot,
                                        r_idx,
                                        &row.field_name,
                                    ))
                                    .selected_text(current_lbl)
                                    .show_ui(ui, |ui| {
                                        for (val, lbl) in &row.options {
                                            ui.selectable_value(
                                                current_val,
                                                val.clone(),
                                                lbl,
                                            );
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                            }
                        }
                        QuizInputKind::InfoOnly => {
                            ui.label(
                                RichText::new("Information item — no answer required.")
                                    .size(12.0)
                                    .italics()
                                    .color(pal.text_muted),
                            );
                        }
                        QuizInputKind::Unsupported(reason) => {
                            ui.label(RichText::new(reason).size(12.0).color(MOODLE_ORANGE));
                        }
                    }
                });
                ui.add_space(10.0);
            }

            // Navigation & submission controls card
            compact_card_frame(pal).show(ui, |ui| {
                ui.set_min_width(ui.available_width());

                if session.confirm_finish {
                    ui.horizontal_wrapped(|ui| {
                        paint_icon(ui, Icon::Bell, 15.0, MOODLE_ORANGE);
                        ui.label(
                            RichText::new(
                                "Submit all answers and finish this quiz attempt? You cannot change answers after submitting.",
                            )
                            .size(12.5)
                            .strong()
                            .color(pal.text_primary),
                        );
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!session.busy, secondary_button("Cancel", pal)).clicked()
                        {
                            session.confirm_finish = false;
                        }
                        if action_button(
                            ui,
                            Icon::Check,
                            if session.busy {
                                "Submitting..."
                            } else {
                                "Confirm Submit & Finish"
                            },
                            MOODLE_GREEN,
                            Color32::from_rgb(38, 112, 54),
                            Color32::WHITE,
                            None,
                            30.0,
                        )
                        .clicked()
                            && !session.busy
                        {
                            action = Some(QuizRunnerAction::SubmitAndFinish {
                                attempt_id: session.attempt.id,
                                quiz_id: session.quiz.id,
                                data: session.collect_current_page_payload(),
                            });
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        if session.current_page > 0
                            && ui
                                .add_enabled(!session.busy, secondary_button("Previous Page", pal))
                                .clicked()
                        {
                            action = Some(QuizRunnerAction::SaveAndGoToPage {
                                attempt_id: session.attempt.id,
                                data: session.collect_current_page_payload(),
                                target_page: session.current_page - 1,
                            });
                        }

                        if ui
                            .add_enabled(!session.busy, secondary_button("Save Progress", pal))
                            .clicked()
                        {
                            action = Some(QuizRunnerAction::SaveCurrentPage {
                                attempt_id: session.attempt.id,
                                data: session.collect_current_page_payload(),
                                current_page: session.current_page,
                            });
                        }

                        if session.busy {
                            ui.spinner();
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if session.next_page >= 0 {
                                if !session.busy
                                    && primary_icon_button(ui, Icon::ChevronRight, "Next Page")
                                        .clicked()
                                {
                                    action = Some(QuizRunnerAction::SaveAndGoToPage {
                                        attempt_id: session.attempt.id,
                                        data: session.collect_current_page_payload(),
                                        target_page: session.next_page,
                                    });
                                }
                            } else if action_button(
                                ui,
                                Icon::Check,
                                "Submit & Finish",
                                MOODLE_GREEN,
                                Color32::from_rgb(38, 112, 54),
                                Color32::WHITE,
                                None,
                                30.0,
                            )
                            .clicked()
                                && !session.busy
                            {
                                session.confirm_finish = true;
                            }
                        });
                    });
                }
            });
        });

    action
}

/// Renders a completed quiz attempt review with scores and question-level feedback.
pub fn render_quiz_review(
    ui: &mut Ui,
    pal: &MoodlePalette,
    session: &QuizReviewSession,
) -> bool {
    let mut close = false;

    ui.horizontal(|ui| {
        if secondary_icon_button(ui, pal, Icon::ArrowLeft, "Back to Course").clicked() {
            close = true;
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "Review: {}",
                decode_moodle_text(&session.quiz_name)
            ))
            .size(18.0)
            .strong()
            .color(pal.text_primary),
        );
        if let Some(grade) = &session.review.grade {
            if !grade.trim().is_empty() {
                pill_badge(
                    ui,
                    &format!("Grade: {}", decode_moodle_text(grade)),
                    Color32::from_rgba_unmultiplied(46, 133, 64, 30),
                    MOODLE_GREEN,
                );
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(url) = &session.web_url {
                if secondary_icon_button(ui, pal, Icon::ExternalLink, "Open in Browser").clicked() {
                    let _ = open::that(url);
                }
            }
        });
    });
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("quiz_review_scroll")
        .show(ui, |ui| {
            compact_card_frame(pal).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    pill_badge(
                        ui,
                        &format!("State: {}", format_moodle_status(&session.review.attempt.state)),
                        pal.bg_subtle,
                        pal.text_secondary,
                    );
                    if session.review.attempt.timestart > 0 {
                        pill_badge(
                            ui,
                            &format!(
                                "Started: {}",
                                format_timestamp(session.review.attempt.timestart)
                            ),
                            pal.bg_subtle,
                            pal.text_secondary,
                        );
                    }
                    if session.review.attempt.timefinish > 0 {
                        pill_badge(
                            ui,
                            &format!(
                                "Finished: {}",
                                format_timestamp(session.review.attempt.timefinish)
                            ),
                            pal.bg_subtle,
                            pal.text_secondary,
                        );
                    }
                });
                for item in &session.review.additionaldata {
                    let content = decode_moodle_text(&item.content);
                    if !content.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "{}: {}",
                                decode_moodle_text(&item.title),
                                content
                            ))
                            .size(12.5)
                            .color(pal.text_secondary),
                        );
                    }
                }
            });
            ui.add_space(10.0);

            let count = session
                .review
                .questions
                .len()
                .min(session.parsed_questions.len());
            for idx in 0..count {
                let q = &session.review.questions[idx];
                let pq = &session.parsed_questions[idx];

                compact_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let q_num = q
                            .number
                            .as_deref()
                            .filter(|s| !s.is_empty())
                            .map(|n| format!("Question {n}"))
                            .unwrap_or_else(|| format!("Question {}", q.slot));
                        ui.label(
                            RichText::new(q_num)
                                .size(13.5)
                                .strong()
                                .color(MOODLE_ORANGE),
                        );
                        if let Some(mark) = &q.mark {
                            let mark_lbl = match q.maxmark {
                                Some(maxm) => format!("Score: {mark} / {maxm:.2}"),
                                None => format!("Score: {mark}"),
                            };
                            pill_badge(
                                ui,
                                &mark_lbl,
                                Color32::from_rgba_unmultiplied(15, 108, 191, 24),
                                MOODLE_BLUE,
                            );
                        }
                        if let Some(st) = &q.status {
                            if !st.is_empty() {
                                let color = if st.to_ascii_lowercase().contains("correct")
                                    && !st.to_ascii_lowercase().contains("incorrect")
                                {
                                    MOODLE_GREEN
                                } else if st.to_ascii_lowercase().contains("incorrect") {
                                    MOODLE_RED
                                } else {
                                    pal.text_secondary
                                };
                                pill_badge(ui, st, pal.bg_subtle, color);
                            }
                        }
                    });
                    ui.add_space(6.0);
                    if !pq.prompt.is_empty() {
                        ui.label(
                            RichText::new(&pq.prompt)
                                .size(13.0)
                                .color(pal.text_primary),
                        );
                    }

                    if !pq.feedback.is_empty() {
                        ui.add_space(8.0);
                        Frame::NONE
                            .fill(pal.bg_subtle)
                            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                for line in &pq.feedback {
                                    ui.label(
                                        RichText::new(line)
                                            .size(12.0)
                                            .color(pal.text_secondary),
                                    );
                                }
                            });
                    }
                });
                ui.add_space(8.0);
            }
        });

    close
}
