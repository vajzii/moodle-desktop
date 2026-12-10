use chrono::Utc;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui,
    Vec2,
};

use crate::api::{CalendarEvent, Course, PopupNotification, SiteInfo};
use crate::core::html::decode_moodle_text;

use super::icons::{paint_icon_in_rect, Icon};
use super::theme::{
    compact_card_frame, course_banner_color, format_relative_due, format_short_date,
    icon_only_button, pill_badge, secondary_button, secondary_icon_button, truncate_ellipsis,
    MoodlePalette, MOODLE_BLUE, MOODLE_GREEN, MOODLE_ORANGE, MOODLE_PURPLE, MOODLE_RED,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineFilter {
    Next7Days,
    Next30Days,
    All,
}

pub enum HomeAction {
    OpenCourse(i64),
    OpenNotifications,
    OpenMessages,
    OpenCoursesTab,
    RefreshAll,
}

#[allow(clippy::too_many_arguments)]
pub fn render_home(
    ui: &mut Ui,
    pal: &MoodlePalette,
    site_info: &SiteInfo,
    recent_courses: &[Course],
    all_courses: &[Course],
    timeline_events: &[CalendarEvent],
    notifications: &[PopupNotification],
    unread_notifications: i64,
    unread_messages: i64,
    timeline_filter: &mut TimelineFilter,
    is_syncing: bool,
) -> Option<HomeAction> {
    let mut action = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        // Header bar
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let first = if !site_info.firstname.is_empty() {
                    decode_moodle_text(&site_info.firstname)
                } else if !site_info.fullname.is_empty() {
                    decode_moodle_text(&site_info.fullname)
                } else {
                    "Welcome".into()
                };
                ui.label(
                    RichText::new(format!("Hi, {first}"))
                        .size(22.0)
                        .strong()
                        .color(pal.text_primary),
                );
                let site_label = if site_info.sitename.is_empty() {
                    site_info.siteurl.clone()
                } else {
                    decode_moodle_text(&site_info.sitename)
                };
                ui.label(
                    RichText::new(format!("{site_label} · Dashboard"))
                        .size(12.5)
                        .color(pal.text_muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!is_syncing, |ui| {
                    if secondary_icon_button(
                        ui,
                        pal,
                        Icon::Refresh,
                        if is_syncing { "Syncing..." } else { "Sync" },
                    )
                    .clicked()
                    {
                        action = Some(HomeAction::RefreshAll);
                    }
                });
                if is_syncing {
                    ui.spinner();
                }
            });
        });

        ui.add_space(14.0);

        // 4 equal-width stat cards
        let stats = [
            (
                Icon::Book,
                "Enrolled Courses",
                all_courses.len().to_string(),
                MOODLE_ORANGE,
                Some(HomeAction::OpenCoursesTab),
            ),
            (
                Icon::Calendar,
                "Upcoming Deadlines",
                timeline_events.len().to_string(),
                MOODLE_BLUE,
                None,
            ),
            (
                Icon::Bell,
                "Unread Alerts",
                unread_notifications.to_string(),
                if unread_notifications > 0 {
                    MOODLE_RED
                } else {
                    MOODLE_GREEN
                },
                Some(HomeAction::OpenNotifications),
            ),
            (
                Icon::Message,
                "Unread Chats",
                unread_messages.to_string(),
                MOODLE_PURPLE,
                Some(HomeAction::OpenMessages),
            ),
        ];

        ui.columns(4, |cols| {
            for (i, (icon, label, value, accent, on_click)) in stats.into_iter().enumerate() {
                let clicked = stat_card(&mut cols[i], pal, icon, label, &value, accent);
                if clicked {
                    if let Some(act) = on_click {
                        action = Some(act);
                    }
                }
            }
        });

        ui.add_space(18.0);

        // Recently accessed courses
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Recently accessed courses")
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .link(RichText::new("View all courses").size(12.5).color(MOODLE_BLUE))
                    .clicked()
                {
                    action = Some(HomeAction::OpenCoursesTab);
                }
            });
        });
        ui.add_space(8.0);

        let display_recent: Vec<&Course> = if !recent_courses.is_empty() {
            recent_courses.iter().take(8).collect()
        } else {
            all_courses.iter().take(8).collect()
        };

        if display_recent.is_empty() {
            compact_card_frame(pal)
                .inner_margin(egui::Margin::symmetric(14, 11))
                .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("No enrolled courses loaded yet.")
                        .size(13.0)
                        .color(pal.text_muted),
                );
            });
        } else {
            egui::ScrollArea::horizontal()
                .id_salt("recent_courses_strip")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for course in display_recent {
                            if mini_course_card(ui, pal, course) {
                                action = Some(HomeAction::OpenCourse(course.id));
                            }
                        }
                    });
                });
        }

        ui.add_space(20.0);

        // Lower dashboard: 2-column Timeline + Recent Notifications on wide screens
        let avail_w = ui.available_width();
        if avail_w >= 780.0 {
            let left_w = (avail_w * 0.62).floor();
            let right_w = (avail_w - left_w - 14.0).max(240.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        if let Some(a) = render_timeline_panel(ui, pal, timeline_events, timeline_filter) {
                            action = Some(a);
                        }
                    },
                );
                ui.add_space(6.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        if let Some(a) = render_recent_alerts_panel(ui, pal, notifications) {
                            action = Some(a);
                        }
                    },
                );
            });
        } else {
            if let Some(a) = render_timeline_panel(ui, pal, timeline_events, timeline_filter) {
                action = Some(a);
            }
            ui.add_space(16.0);
            if let Some(a) = render_recent_alerts_panel(ui, pal, notifications) {
                action = Some(a);
            }
        }
    });

    action
}

fn render_timeline_panel(
    ui: &mut Ui,
    pal: &MoodlePalette,
    timeline_events: &[CalendarEvent],
    timeline_filter: &mut TimelineFilter,
) -> Option<HomeAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Timeline")
                .size(15.5)
                .strong()
                .color(pal.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (label, variant) in [
                ("All", TimelineFilter::All),
                ("30 days", TimelineFilter::Next30Days),
                ("7 days", TimelineFilter::Next7Days),
            ] {
                let selected = *timeline_filter == variant;
                let btn = if selected {
                    egui::Button::new(RichText::new(label).size(11.5).color(Color32::WHITE).strong())
                        .fill(MOODLE_ORANGE)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(12))
                        .min_size(Vec2::new(0.0, 24.0))
                } else {
                    egui::Button::new(RichText::new(label).size(11.5).color(pal.text_secondary))
                        .fill(pal.bg_card)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(12))
                        .min_size(Vec2::new(0.0, 24.0))
                };
                if ui.add(btn).clicked() {
                    *timeline_filter = variant;
                }
            }
        });
    });
    ui.add_space(8.0);

    let now = Utc::now().timestamp();
    let filtered: Vec<&CalendarEvent> = timeline_events
        .iter()
        .filter(|ev| {
            let ts = if ev.timesort > 0 {
                ev.timesort
            } else {
                ev.timestart
            };
            match *timeline_filter {
                TimelineFilter::Next7Days => ts <= now + 7 * 86400,
                TimelineFilter::Next30Days => ts <= now + 30 * 86400,
                TimelineFilter::All => true,
            }
        })
        .collect();

    if filtered.is_empty() {
        compact_card_frame(pal).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(18.0);
                ui.label(
                    RichText::new("No upcoming activities due in this period.")
                        .size(13.0)
                        .color(pal.text_muted),
                );
                ui.add_space(18.0);
            });
        });
    } else {
        for ev in filtered {
            let due = if ev.timesort > 0 {
                ev.timesort
            } else {
                ev.timestart
            };
            let (rel, color) = format_relative_due(due);
            compact_card_frame(pal)
                .inner_margin(egui::Margin::symmetric(14, 11))
                .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.horizontal(|ui| {
                            pill_badge(
                                ui,
                                &rel,
                                Color32::from_rgba_unmultiplied(
                                    color.r(),
                                    color.g(),
                                    color.b(),
                                    26,
                                ),
                                color,
                            );
                            if let Some(modname) = &ev.modulename {
                                pill_badge(
                                    ui,
                                    &modname.to_uppercase(),
                                    pal.bg_subtle,
                                    pal.text_secondary,
                                );
                            }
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
                                && icon_only_button(ui, pal, Icon::ExternalLink, "Open in browser")
                                    .clicked()
                            {
                                let _ = open::that(url);
                            }
                        }
                        if let Some(c) = &ev.course {
                            if ui.add(secondary_button("Course", pal)).clicked() {
                                action = Some(HomeAction::OpenCourse(c.id));
                            }
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
    }

    action
}

fn render_recent_alerts_panel(
    ui: &mut Ui,
    pal: &MoodlePalette,
    notifications: &[PopupNotification],
) -> Option<HomeAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Recent Alerts")
                .size(15.5)
                .strong()
                .color(pal.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .link(RichText::new("View all").size(12.0).color(MOODLE_BLUE))
                .clicked()
            {
                action = Some(HomeAction::OpenNotifications);
            }
        });
    });
    ui.add_space(8.0);

    compact_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        if notifications.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(18.0);
                ui.label(
                    RichText::new("No recent notifications.")
                        .size(13.0)
                        .color(pal.text_muted),
                );
                ui.add_space(18.0);
            });
            return;
        }

        for (idx, n) in notifications.iter().take(6).enumerate() {
            if idx > 0 {
                ui.add_space(5.0);
                ui.separator();
                ui.add_space(5.0);
            }
            let subj = if !n.subject.trim().is_empty() {
                decode_moodle_text(&n.subject)
            } else {
                "Moodle Notification".into()
            };
            let preview = if !n.smallmessage.trim().is_empty() {
                decode_moodle_text(&n.smallmessage)
            } else {
                decode_moodle_text(&n.text)
            };
            let time_str = n
                .timecreatedpretty
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format_short_date(n.timecreated));

            // Avoid repeating nearly identical subject & smallmessage lines
            let redundant = !preview.is_empty()
                && (preview.starts_with(&subj)
                    || subj.starts_with(&preview)
                    || preview.eq_ignore_ascii_case(&subj));
            let headline = if redundant && preview.len() >= subj.len() {
                &preview
            } else {
                &subj
            };
            let subline = if redundant || preview.is_empty() {
                time_str
            } else {
                format!("{} · {}", truncate_ellipsis(&preview, 54), time_str)
            };

            let resp = ui
                .vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        if !n.read {
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 3.2, MOODLE_ORANGE);
                        }
                        ui.label(
                            RichText::new(truncate_ellipsis(headline, 54))
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                    });
                    ui.label(
                        RichText::new(subline)
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                })
                .response
                .interact(Sense::click());

            if resp.clicked() {
                action = Some(HomeAction::OpenNotifications);
            }
        }
    });

    action
}

fn stat_card(
    ui: &mut Ui,
    pal: &MoodlePalette,
    icon: Icon,
    label: &str,
    value: &str,
    accent: Color32,
) -> bool {
    let resp = compact_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            let (icon_box, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            ui.painter().rect_filled(
                icon_box,
                CornerRadius::same(9),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26),
            );
            paint_icon_in_rect(ui.painter(), icon, icon_box.shrink(9.0), accent);

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new(value)
                        .size(20.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.label(RichText::new(label).size(11.5).color(pal.text_muted));
            });
        });
    });

    resp.response.interact(Sense::click()).clicked()
}

fn mini_course_card(ui: &mut Ui, pal: &MoodlePalette, course: &Course) -> bool {
    let card_w = 238.0;
    let card_h = 126.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let border = if resp.hovered() { MOODLE_ORANGE } else { pal.border };
        p.rect_filled(rect, CornerRadius::same(10), pal.bg_card);

        // Top color banner
        let banner_h = 38.0;
        let banner_rect = Rect::from_min_size(rect.min, Vec2::new(card_w, banner_h));
        let banner_color = course_banner_color(course.id);
        p.rect_filled(
            banner_rect,
            CornerRadius {
                nw: 10,
                ne: 10,
                sw: 0,
                se: 0,
            },
            banner_color,
        );
        let short = decode_moodle_text(if course.shortname.is_empty() {
            "COURSE"
        } else {
            &course.shortname
        });
        p.text(
            banner_rect.left_center() + Vec2::new(14.0, 0.0),
            Align2::LEFT_CENTER,
            truncate_ellipsis(&short, 28),
            FontId::proportional(11.5),
            Color32::WHITE,
        );

        // Course title with generous 14px side padding, vertically balanced in card body
        let clean_title = decode_moodle_text(course.title());
        let title_galley = p.layout(
            truncate_ellipsis(&clean_title, 58),
            FontId::proportional(13.5),
            pal.text_primary,
            card_w - 28.0,
        );
        p.galley(
            Pos2::new(rect.left() + 14.0, banner_rect.bottom() + 14.0),
            title_galley,
            pal.text_primary,
        );

        // Clean bottom footer (category on left, subtle Open cue on right)
        let cat = course
            .coursecategory
            .as_deref()
            .map(decode_moodle_text)
            .unwrap_or_default();
        if !cat.is_empty() {
            p.text(
                Pos2::new(rect.left() + 14.0, rect.bottom() - 14.0),
                Align2::LEFT_CENTER,
                truncate_ellipsis(&cat, 22),
                FontId::proportional(11.0),
                pal.text_muted,
            );
        }
        p.text(
            Pos2::new(rect.right() - 14.0, rect.bottom() - 14.0),
            Align2::RIGHT_CENTER,
            "Open",
            FontId::proportional(11.5),
            if resp.hovered() { MOODLE_ORANGE } else { pal.text_muted },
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
