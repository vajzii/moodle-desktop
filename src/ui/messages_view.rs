use std::collections::HashMap;

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, TextEdit, Ui, Vec2};

use crate::api::{Conversation, ConversationMessage};
use crate::core::html::html_to_plain_text;

use super::icons::{paint_icon, Icon};
use super::theme::{
    avatar_circle, compact_card_frame, format_short_date, icon_only_button, initials_from_name,
    pill_badge, primary_icon_button, secondary_icon_button, truncate_ellipsis, MoodlePalette,
    MOODLE_GREEN, MOODLE_ORANGE, MOODLE_RED,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessagesFilter {
    All,
    Starred,
    Private,
    Group,
}

#[derive(Debug, Default)]
pub struct MessagesViewState {
    pub filter: Option<MessagesFilter>,
    pub search: String,
    pub selected_conversation_id: Option<i64>,
    pub draft_message: String,
}

impl MessagesViewState {
    pub fn active_filter(&self) -> MessagesFilter {
        self.filter.unwrap_or(MessagesFilter::All)
    }
}

pub enum MessagesAction {
    RefreshList,
    SelectConversation(i64),
    SendMessage {
        conversation_id: i64,
        text: String,
    },
    MarkConversationRead(i64),
}

pub fn render_messages_view(
    ui: &mut Ui,
    pal: &MoodlePalette,
    current_user_id: i64,
    state: &mut MessagesViewState,
    conversations: &[Conversation],
    conversation_messages: &HashMap<i64, Vec<ConversationMessage>>,
    is_loading: bool,
) -> Option<MessagesAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Messages")
                .size(21.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(!is_loading, |ui| {
                if secondary_icon_button(ui, pal, Icon::Refresh, "Refresh").clicked() {
                    action = Some(MessagesAction::RefreshList);
                }
            });
            if is_loading {
                ui.spinner();
            }
        });
    });

    ui.add_space(10.0);

    let total_h = ui.available_height().max(320.0);
    let left_w = (ui.available_width() * 0.33).clamp(240.0, 320.0);
    let right_w = (ui.available_width() - left_w - 12.0).max(260.0);

    ui.horizontal_top(|ui| {
        // Left pane: conversations
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, total_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                compact_card_frame(pal).show(ui, |ui| {
                    ui.set_min_size(Vec2::new(left_w - 24.0, total_h - 20.0));

                    Frame::NONE
                        .fill(pal.bg_input)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                paint_icon(ui, Icon::Search, 14.0, pal.text_muted);
                                ui.add_sized(
                                    [ui.available_width(), 20.0],
                                    TextEdit::singleline(&mut state.search)
                                        .frame(false)
                                        .hint_text("Search..."),
                                );
                            });
                        });

                    ui.add_space(6.0);

                    let active_f = state.active_filter();
                    ui.horizontal(|ui| {
                        for (f, lbl) in [
                            (MessagesFilter::All, "All"),
                            (MessagesFilter::Starred, "Starred"),
                            (MessagesFilter::Private, "Private"),
                            (MessagesFilter::Group, "Group"),
                        ] {
                            let sel = active_f == f;
                            let btn = if sel {
                                egui::Button::new(
                                    RichText::new(lbl).color(Color32::WHITE).size(11.0).strong(),
                                )
                                .fill(MOODLE_ORANGE)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(11))
                                .min_size(Vec2::new(0.0, 22.0))
                            } else {
                                egui::Button::new(
                                    RichText::new(lbl).color(pal.text_secondary).size(11.0),
                                )
                                .fill(pal.bg_subtle)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(11))
                                .min_size(Vec2::new(0.0, 22.0))
                            };
                            if ui.add(btn).clicked() {
                                state.filter = Some(f);
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);

                    let q = state.search.trim().to_lowercase();
                    let filtered: Vec<&Conversation> = conversations
                        .iter()
                        .filter(|c| {
                            let match_filter = match active_f {
                                MessagesFilter::All => true,
                                MessagesFilter::Starred => c.isfavourite,
                                MessagesFilter::Private => c.conv_type == 1 || c.conv_type == 3,
                                MessagesFilter::Group => c.conv_type == 2,
                            };
                            let name = c.display_name(current_user_id).to_lowercase();
                            match_filter && (q.is_empty() || name.contains(&q))
                        })
                        .collect();

                    egui::ScrollArea::vertical()
                        .id_salt("conversations_list")
                        .show(ui, |ui| {
                            if filtered.is_empty() {
                                ui.label(
                                    RichText::new("No conversations found.")
                                        .size(12.5)
                                        .color(pal.text_muted),
                                );
                            }
                            for conv in filtered {
                                let name = conv.display_name(current_user_id);
                                let selected = state.selected_conversation_id == Some(conv.id);
                                let bg = if selected {
                                    pal.orange_soft
                                } else {
                                    pal.bg_subtle
                                };
                                let border = if selected {
                                    MOODLE_ORANGE
                                } else {
                                    pal.border_subtle
                                };

                                let resp = Frame::NONE
                                    .fill(bg)
                                    .stroke(Stroke::new(1.0_f32, border))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(9, 7))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            avatar_circle(
                                                ui,
                                                &initials_from_name(&name),
                                                if selected {
                                                    MOODLE_ORANGE
                                                } else {
                                                    Color32::from_rgb(86, 102, 122)
                                                },
                                                30.0,
                                            );
                                            ui.add_space(3.0);
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(truncate_ellipsis(&name, 22))
                                                            .size(12.5)
                                                            .strong()
                                                            .color(pal.text_primary),
                                                    );
                                                    if conv.unreadcount > 0 {
                                                        pill_badge(
                                                            ui,
                                                            &conv.unreadcount.to_string(),
                                                            MOODLE_RED,
                                                            Color32::WHITE,
                                                        );
                                                    }
                                                });
                                                if let Some(last) = conv.messages.first() {
                                                    let snippet = html_to_plain_text(&last.text);
                                                    ui.label(
                                                        RichText::new(truncate_ellipsis(
                                                            &snippet, 30,
                                                        ))
                                                        .size(11.0)
                                                        .color(pal.text_muted),
                                                    );
                                                }
                                            });
                                        });
                                    });

                                if resp.response.interact(Sense::click()).clicked() {
                                    state.selected_conversation_id = Some(conv.id);
                                    action = Some(MessagesAction::SelectConversation(conv.id));
                                }
                                ui.add_space(4.0);
                            }
                        });
                });
            },
        );

        ui.add_space(4.0);

        // Right pane: active chat
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, total_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                compact_card_frame(pal).show(ui, |ui| {
                    ui.set_min_size(Vec2::new(right_w - 24.0, total_h - 20.0));

                    let Some(conv_id) = state.selected_conversation_id else {
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                RichText::new("Select a conversation to read and send messages.")
                                    .size(13.5)
                                    .color(pal.text_muted),
                            );
                        });
                        return;
                    };

                    let conv = conversations.iter().find(|c| c.id == conv_id);
                    let title = conv
                        .map(|c| c.display_name(current_user_id))
                        .unwrap_or_else(|| format!("Conversation #{conv_id}"));
                    let online = conv
                        .map(|c| c.members.iter().any(|m| m.id != current_user_id && m.isonline))
                        .unwrap_or(false);

                    // Chat header
                    ui.horizontal(|ui| {
                        avatar_circle(ui, &initials_from_name(&title), MOODLE_ORANGE, 32.0);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(&title)
                                    .size(14.5)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            if online {
                                ui.label(
                                    RichText::new("Online")
                                        .size(11.0)
                                        .color(MOODLE_GREEN),
                                );
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_icon_button(ui, pal, Icon::Check, "Mark Read").clicked() {
                                action = Some(MessagesAction::MarkConversationRead(conv_id));
                            }
                            if icon_only_button(ui, pal, Icon::Refresh, "Reload thread").clicked() {
                                action = Some(MessagesAction::SelectConversation(conv_id));
                            }
                        });
                    });

                    ui.add_space(6.0);
                    ui.separator();

                    let chat_h = (ui.available_height() - 52.0).max(120.0);
                    egui::ScrollArea::vertical()
                        .id_salt(("chat_thread", conv_id))
                        .max_height(chat_h)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.add_space(6.0);
                            if let Some(msgs) = conversation_messages.get(&conv_id) {
                                if msgs.is_empty() {
                                    ui.label(
                                        RichText::new("No messages yet.")
                                            .size(12.5)
                                            .color(pal.text_muted),
                                    );
                                }
                                for m in msgs {
                                    let is_me = m.useridfrom == current_user_id;
                                    let text = html_to_plain_text(&m.text);
                                    let align = if is_me { Align::RIGHT } else { Align::LEFT };
                                    ui.with_layout(Layout::top_down(align), |ui| {
                                        let bubble_bg = if is_me {
                                            MOODLE_ORANGE
                                        } else {
                                            pal.bg_subtle
                                        };
                                        let text_col = if is_me {
                                            Color32::WHITE
                                        } else {
                                            pal.text_primary
                                        };
                                        Frame::NONE
                                            .fill(bubble_bg)
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(Margin::symmetric(11, 7))
                                            .show(ui, |ui| {
                                                ui.set_max_width(right_w * 0.70);
                                                ui.label(
                                                    RichText::new(text)
                                                        .size(13.0)
                                                        .color(text_col),
                                                );
                                            });
                                        ui.label(
                                            RichText::new(format_short_date(m.timecreated))
                                                .size(10.5)
                                                .color(pal.text_muted),
                                        );
                                    });
                                    ui.add_space(4.0);
                                }
                            } else {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label("Loading messages...");
                                });
                            }
                        });

                    ui.separator();
                    ui.add_space(6.0);

                    // Flush composer bar
                    ui.horizontal(|ui| {
                        let input_w = (ui.available_width() - 88.0).max(120.0);
                        let resp = ui.add_sized(
                            [input_w, 32.0],
                            TextEdit::singleline(&mut state.draft_message)
                                .hint_text("Write a message...")
                                .margin(Margin::symmetric(10, 6)),
                        );
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let can_send = !state.draft_message.trim().is_empty();
                        let mut do_send = enter && can_send;
                        ui.add_enabled_ui(can_send, |ui| {
                            if primary_icon_button(ui, Icon::Send, "Send").clicked() {
                                do_send = true;
                            }
                        });
                        if do_send {
                            action = Some(MessagesAction::SendMessage {
                                conversation_id: conv_id,
                                text: state.draft_message.trim().to_string(),
                            });
                            state.draft_message.clear();
                        }
                    });
                });
            },
        );
    });

    action
}
