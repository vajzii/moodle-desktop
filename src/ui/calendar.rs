use chrono::{Datelike, Local, NaiveDate, TimeZone};
use egui::{Align, Align2, Color32, CornerRadius, FontId, Layout, RichText, Sense, Stroke, Ui, Vec2};

use crate::api::CalendarEvent;
use crate::core::html::decode_moodle_text;

use super::icons::Icon;
use super::theme::{
    compact_card_frame, format_relative_due, format_short_date, icon_only_button, pill_badge,
    secondary_button, secondary_icon_button, MoodlePalette, MOODLE_ORANGE,
};

#[derive(Debug)]
pub struct CalendarViewState {
    pub year: i32,
    pub month: u32,
    pub selected_day: Option<NaiveDate>,
}

impl Default for CalendarViewState {
    fn default() -> Self {
        let today = Local::now().date_naive();
        Self {
            year: today.year(),
            month: today.month(),
            selected_day: None,
        }
    }
}

pub enum CalendarAction {
    OpenCourse(i64),
    Refresh,
}

pub fn render_calendar_view(
    ui: &mut Ui,
    pal: &MoodlePalette,
    state: &mut CalendarViewState,
    events: &[CalendarEvent],
) -> Option<CalendarAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Calendar")
                .size(21.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if secondary_icon_button(ui, pal, Icon::Refresh, "Refresh").clicked() {
                action = Some(CalendarAction::Refresh);
            }
            if ui.add(secondary_button("Today", pal)).clicked() {
                let today = Local::now().date_naive();
                state.year = today.year();
                state.month = today.month();
                state.selected_day = None;
            }
        });
    });

    ui.add_space(10.0);

    let avail_w = ui.available_width();
    let side_by_side = avail_w >= 760.0;

    if side_by_side {
        let cal_w = 356.0;
        let list_w = (avail_w - cal_w - 14.0).max(260.0);
        let avail_h = ui.available_height().max(320.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(cal_w, avail_h),
                Layout::top_down(Align::LEFT),
                |ui| {
                    render_month_grid(ui, pal, state, events);
                },
            );
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(
                Vec2::new(list_w, avail_h),
                Layout::top_down(Align::LEFT),
                |ui| {
                    if let Some(a) = render_event_list(ui, pal, state, events) {
                        action = Some(a);
                    }
                },
            );
        });
    } else {
        egui::ScrollArea::vertical().show(ui, |ui| {
            render_month_grid(ui, pal, state, events);
            ui.add_space(12.0);
            if let Some(a) = render_event_list(ui, pal, state, events) {
                action = Some(a);
            }
        });
    }

    action
}

fn render_month_grid(
    ui: &mut Ui,
    pal: &MoodlePalette,
    state: &mut CalendarViewState,
    events: &[CalendarEvent],
) {
    compact_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        // Month header
        ui.horizontal(|ui| {
            if icon_only_button(ui, pal, Icon::ChevronLeft, "Previous month").clicked() {
                if state.month == 1 {
                    state.month = 12;
                    state.year -= 1;
                } else {
                    state.month -= 1;
                }
                state.selected_day = None;
            }
            ui.with_layout(Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                ui.label(
                    RichText::new(format!("{} {}", month_label(state.month), state.year))
                        .size(14.5)
                        .strong()
                        .color(pal.text_primary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_only_button(ui, pal, Icon::ChevronRight, "Next month").clicked() {
                    if state.month == 12 {
                        state.month = 1;
                        state.year += 1;
                    } else {
                        state.month += 1;
                    }
                    state.selected_day = None;
                }
            });
        });

        ui.add_space(10.0);

        let first_day = NaiveDate::from_ymd_opt(state.year, state.month, 1).unwrap();
        let days_in_month = days_in(state.year, state.month);
        let leading_blanks = first_day.weekday().num_days_from_monday();
        let today = Local::now().date_naive();

        let cell_w = ((ui.available_width() - 24.0) / 7.0).clamp(34.0, 52.0);
        let cell_h = 38.0;

        egui::Grid::new("calendar_month_grid")
            .num_columns(7)
            .spacing([4.0, 4.0])
            .show(ui, |ui| {
                for wd in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(cell_w, 20.0), Sense::hover());
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        wd,
                        FontId::proportional(11.0),
                        pal.text_muted,
                    );
                }
                ui.end_row();

                let total_cells = leading_blanks + days_in_month;
                let rows = total_cells.div_ceil(7);

                for r in 0..rows {
                    for c in 0..7 {
                        let idx = r * 7 + c;
                        if idx < leading_blanks || idx >= leading_blanks + days_in_month {
                            ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::hover());
                        } else {
                            let day_num = idx - leading_blanks + 1;
                            let date =
                                NaiveDate::from_ymd_opt(state.year, state.month, day_num).unwrap();
                            let event_count = events
                                .iter()
                                .filter(|e| event_date(e) == Some(date))
                                .count();
                            let is_today = date == today;
                            let is_selected = state.selected_day == Some(date);

                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());

                            let bg = if is_selected {
                                MOODLE_ORANGE
                            } else if is_today {
                                pal.orange_soft
                            } else if resp.hovered() {
                                pal.bg_card_hover
                            } else {
                                pal.bg_subtle
                            };
                            let fg = if is_selected {
                                Color32::WHITE
                            } else {
                                pal.text_primary
                            };

                            ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
                            if is_today && !is_selected {
                                ui.painter().rect_stroke(
                                    rect,
                                    CornerRadius::same(7),
                                    Stroke::new(1.2_f32, MOODLE_ORANGE),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            ui.painter().text(
                                rect.center() + Vec2::new(0.0, if event_count > 0 { -4.0 } else { 0.0 }),
                                Align2::CENTER_CENTER,
                                day_num.to_string(),
                                FontId::proportional(12.5),
                                fg,
                            );
                            if event_count > 0 {
                                let dot_color = if is_selected {
                                    Color32::WHITE
                                } else {
                                    MOODLE_ORANGE
                                };
                                ui.painter().circle_filled(
                                    rect.center_bottom() + Vec2::new(0.0, -7.0),
                                    2.8,
                                    dot_color,
                                );
                            }
                            if resp.clicked() {
                                state.selected_day = if is_selected { None } else { Some(date) };
                            }
                        }
                    }
                    ui.end_row();
                }
            });
    });
}

fn render_event_list(
    ui: &mut Ui,
    pal: &MoodlePalette,
    state: &mut CalendarViewState,
    events: &[CalendarEvent],
) -> Option<CalendarAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        let heading = match state.selected_day {
            Some(d) => format!("Events · {}", d.format("%d %b %Y")),
            None => "Upcoming Events".to_string(),
        };
        ui.label(
            RichText::new(heading)
                .size(15.0)
                .strong()
                .color(pal.text_primary),
        );
        if state.selected_day.is_some() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(secondary_button("Show All", pal)).clicked() {
                    state.selected_day = None;
                }
            });
        }
    });
    ui.add_space(6.0);

    let visible: Vec<&CalendarEvent> = events
        .iter()
        .filter(|ev| match state.selected_day {
            Some(d) => event_date(ev) == Some(d),
            None => true,
        })
        .collect();

    egui::ScrollArea::vertical()
        .id_salt("calendar_events_scroll")
        .show(ui, |ui| {
            if visible.is_empty() {
                compact_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("No events scheduled for this selection.")
                            .size(13.0)
                            .color(pal.text_muted),
                    );
                });
                return;
            }

            for ev in visible {
                let due = if ev.timesort > 0 {
                    ev.timesort
                } else {
                    ev.timestart
                };
                let (rel, col) = format_relative_due(due);
                compact_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.horizontal(|ui| {
                                pill_badge(
                                    ui,
                                    &rel,
                                    Color32::from_rgba_unmultiplied(
                                        col.r(),
                                        col.g(),
                                        col.b(),
                                        26,
                                    ),
                                    col,
                                );
                                ui.label(
                                    RichText::new(format_short_date(due))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                );
                            });
                            ui.label(
                                RichText::new(decode_moodle_text(&ev.name))
                                    .size(13.5)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            if let Some(c) = &ev.course {
                                ui.label(
                                    RichText::new(decode_moodle_text(&c.fullname))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                );
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(url) = &ev.url {
                                if !url.is_empty()
                                    && icon_only_button(
                                        ui,
                                        pal,
                                        Icon::ExternalLink,
                                        "Open in browser",
                                    )
                                    .clicked()
                                {
                                    let _ = open::that(url);
                                }
                            }
                            if let Some(c) = &ev.course {
                                if ui.add(secondary_button("Course", pal)).clicked() {
                                    action = Some(CalendarAction::OpenCourse(c.id));
                                }
                            }
                        });
                    });
                });
                ui.add_space(5.0);
            }
        });

    action
}

fn event_date(ev: &CalendarEvent) -> Option<NaiveDate> {
    let ts = if ev.timesort > 0 {
        ev.timesort
    } else {
        ev.timestart
    };
    Local.timestamp_opt(ts, 0).single().map(|dt| dt.date_naive())
}

fn days_in(year: i32, month: u32) -> u32 {
    let (next_y, next_m) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next_first = NaiveDate::from_ymd_opt(next_y, next_m, 1).unwrap();
    let this_first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    (next_first - this_first).num_days() as u32
}

fn month_label(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}
