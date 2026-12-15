use std::collections::HashMap;

use egui::{Align, Color32, Layout, RichText, Sense, Ui};

use crate::api::{Course, CourseSection, PopupNotification};
use crate::core::html::{decode_moodle_text, html_to_plain_text};
use crate::core::notifications::{
    parse_moodle_activity_url, resolve_notification_activity, MoodleActivityLink,
};

use super::icons::Icon;
use super::theme::{
    compact_card_frame, format_timestamp, highlighted_card_frame, icon_only_button,
    moodle_checkbox, pill_badge, primary_icon_button, render_html_in_app, secondary_button,
    secondary_icon_button, MoodlePalette, MOODLE_ORANGE, MOODLE_RED,
};

#[derive(Debug, Default)]
pub struct NotificationsViewState {
    pub unread_only: bool,
    pub expanded_id: Option<i64>,
}

pub enum NotificationsAction {
    Refresh,
    MarkRead(i64),
    MarkAllRead,
    OpenNotification {
        notification_id: i64,
        link: MoodleActivityLink,
    },
}

#[allow(clippy::too_many_arguments)]
pub fn render_notifications_view(
    ui: &mut Ui,
    pal: &MoodlePalette,
    state: &mut NotificationsViewState,
    notifications: &[PopupNotification],
    courses: &[Course],
    course_sections: &HashMap<i64, Vec<CourseSection>>,
    unread_count: i64,
    is_loading: bool,
) -> Option<NotificationsAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Notifications")
                .size(21.0)
                .strong()
                .color(pal.text_primary),
        );
        if unread_count > 0 {
            pill_badge(
                ui,
                &format!("{unread_count} unread"),
                MOODLE_RED,
                Color32::WHITE,
            );
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(!is_loading, |ui| {
                if secondary_icon_button(ui, pal, Icon::Refresh, "Refresh").clicked() {
                    action = Some(NotificationsAction::Refresh);
                }
            });
            if unread_count > 0 && primary_icon_button(ui, Icon::Check, "Mark all read").clicked() {
                action = Some(NotificationsAction::MarkAllRead);
            }
            ui.allocate_ui(egui::Vec2::new(112.0, 24.0), |ui| {
                moodle_checkbox(ui, pal, &mut state.unread_only, "Unread only");
            });
            if is_loading {
                ui.spinner();
            }
        });
    });

    ui.add_space(10.0);

    let filtered: Vec<&PopupNotification> = notifications
        .iter()
        .filter(|n| !state.unread_only || !n.read)
        .collect();

    egui::ScrollArea::vertical().show(ui, |ui| {
        if filtered.is_empty() {
            compact_card_frame(pal).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(
                        RichText::new(if state.unread_only {
                            "You are all caught up. No unread notifications."
                        } else {
                            "No notifications yet."
                        })
                        .size(13.5)
                        .color(pal.text_muted),
                    );
                    ui.add_space(20.0);
                });
            });
            return;
        }

        for notif in filtered {
            let frame = if !notif.read {
                highlighted_card_frame(pal)
            } else {
                compact_card_frame(pal)
            };

            let is_expanded = state.expanded_id == Some(notif.id);
            let link = resolve_notification_activity(notif, courses, course_sections);
            let open_label = if link.modname.as_deref() == Some("messages") {
                "Open Messages"
            } else if link.cmid.is_some()
                || link.discussion_id.is_some()
                || link.modname.is_some()
            {
                "Go to Activity"
            } else {
                "Open Course"
            };

            frame.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let header_resp = ui
                        .vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal_wrapped(|ui| {
                                if !notif.read {
                                    pill_badge(ui, "NEW", MOODLE_ORANGE, Color32::WHITE);
                                }
                                let subject = if !notif.subject.trim().is_empty() {
                                    decode_moodle_text(&notif.subject)
                                } else {
                                    "Moodle Notification".into()
                                };
                                ui.label(
                                    RichText::new(subject)
                                        .size(13.5)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                            });

                            let time_label = notif
                                .timecreatedpretty
                                .clone()
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| format_timestamp(notif.timecreated));
                            let meta = match &notif.userfromfullname {
                                Some(from) if !from.is_empty() => format!("{from} · {time_label}"),
                                _ => time_label,
                            };
                            ui.label(RichText::new(meta).size(11.5).color(pal.text_muted));
                        })
                        .response
                        .interact(Sense::click());

                    if header_resp.clicked() {
                        if link.has_target() {
                            action = Some(NotificationsAction::OpenNotification {
                                notification_id: notif.id,
                                link: link.clone(),
                            });
                        } else {
                            state.expanded_id = if is_expanded { None } else { Some(notif.id) };
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if link.has_target()
                            && primary_icon_button(ui, Icon::ChevronRight, open_label).clicked()
                        {
                            action = Some(NotificationsAction::OpenNotification {
                                notification_id: notif.id,
                                link: link.clone(),
                            });
                        }
                        if !notif.read
                            && icon_only_button(ui, pal, Icon::Check, "Mark as read").clicked()
                        {
                            action = Some(NotificationsAction::MarkRead(notif.id));
                        }
                        let toggle = if is_expanded { "Less" } else { "Details" };
                        if ui.add(secondary_button(toggle, pal)).clicked() {
                            state.expanded_id = if is_expanded { None } else { Some(notif.id) };
                        }
                    });
                });

                ui.add_space(5.0);
                if is_expanded {
                    let body = if !notif.fullmessagehtml.trim().is_empty() {
                        &notif.fullmessagehtml
                    } else if !notif.fullmessage.trim().is_empty() {
                        &notif.fullmessage
                    } else {
                        &notif.text
                    };
                    if let Some(clicked_href) = render_html_in_app(ui, pal, body) {
                        let mut target =
                            parse_moodle_activity_url(&clicked_href).unwrap_or_else(|| link.clone());
                        if target.course_id.is_none() {
                            target.course_id = link.course_id;
                        }
                        if target.has_target() {
                            action = Some(NotificationsAction::OpenNotification {
                                notification_id: notif.id,
                                link: target,
                            });
                        }
                    }
                } else {
                    let preview_raw = if !notif.smallmessage.trim().is_empty() {
                        &notif.smallmessage
                    } else {
                        &notif.text
                    };
                    let preview = html_to_plain_text(preview_raw);
                    if !preview.is_empty() {
                        ui.label(
                            RichText::new(preview)
                                .size(12.5)
                                .color(pal.text_secondary),
                        );
                    }
                }
            });

            ui.add_space(6.0);
        }
    });

    action
}
