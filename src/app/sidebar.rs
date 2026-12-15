//! Left navigation rail component modeled after Moodle Mobile's primary tabs.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Ui, Vec2};

use crate::core::{AppIdentity, SavedAccount};
use crate::ui::icons::{paint_icon_in_rect, Icon};
use crate::ui::theme::{
    initials_from_name, moodle_logo_badge, truncate_ellipsis, MoodlePalette, MOODLE_GREEN,
    MOODLE_ORANGE, MOODLE_RED,
};

/// Top-level workspace sections matching Moodle Mobile's navigation hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Home,
    Courses,
    Calendar,
    Notifications,
    Messages,
    More,
}

/// Actions emitted by [`SidebarView`].
pub enum SidebarAction {
    SelectTab(NavTab),
    SwitchEnvironment,
}

/// Encapsulates rendering of the left navigation sidebar.
pub struct SidebarView;

impl SidebarView {
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        ui: &mut Ui,
        pal: &MoodlePalette,
        logo: &egui::TextureHandle,
        active_account: Option<&SavedAccount>,
        active_tab: NavTab,
        unread_notifications: i64,
        unread_messages: i64,
        alerts_enabled: bool,
    ) -> Option<SidebarAction> {
        let mut action = None;
        ui.add_space(4.0);

        // Active Moodle environment header card
        if let Some(acc) = active_account {
            egui::Frame::NONE
                .fill(pal.orange_soft)
                .stroke(egui::Stroke::new(1.0_f32, MOODLE_ORANGE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        moodle_logo_badge(ui, Some(logo), 32.0);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(truncate_ellipsis(&acc.site_name, 16))
                                    .size(13.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            let host = acc
                                .site_url
                                .trim_start_matches("https://")
                                .trim_start_matches("http://");
                            ui.label(
                                RichText::new(truncate_ellipsis(host, 20))
                                    .size(10.5)
                                    .color(pal.text_muted),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    let btn_w = ui.available_width();
                    let (btn_rect, btn_resp) =
                        ui.allocate_exact_size(Vec2::new(btn_w, 28.0), Sense::click());
                    if ui.is_rect_visible(btn_rect) {
                        let p = ui.painter();
                        let fill = if btn_resp.hovered() {
                            pal.bg_card_hover
                        } else {
                            pal.bg_card
                        };
                        let border = if btn_resp.hovered() {
                            MOODLE_ORANGE
                        } else {
                            pal.border
                        };
                        p.rect_filled(btn_rect, CornerRadius::same(7), fill);
                        p.rect_stroke(
                            btn_rect,
                            CornerRadius::same(7),
                            egui::Stroke::new(1.0_f32, border),
                            egui::StrokeKind::Inside,
                        );
                        let label = "Switch Site";
                        let galley = p.layout_no_wrap(
                            label.to_string(),
                            FontId::proportional(12.0),
                            pal.text_primary,
                        );
                        let icon_s = 13.0;
                        let total_w = icon_s + 6.0 + galley.size().x;
                        let start_x = btn_rect.center().x - total_w * 0.5;
                        let icon_rect = Rect::from_center_size(
                            Pos2::new(start_x + icon_s * 0.5, btn_rect.center().y),
                            Vec2::splat(icon_s),
                        );
                        paint_icon_in_rect(p, Icon::Switch, icon_rect, pal.text_primary);
                        p.galley(
                            Pos2::new(
                                icon_rect.right() + 6.0,
                                btn_rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            pal.text_primary,
                        );
                    }
                    if btn_resp.clicked() {
                        action = Some(SidebarAction::SwitchEnvironment);
                    }
                });
        }

        ui.add_space(12.0);

        let nav_items = [
            (NavTab::Home, Icon::Home, "Home", 0),
            (NavTab::Courses, Icon::Book, "My Courses", 0),
            (NavTab::Calendar, Icon::Calendar, "Calendar", 0),
            (NavTab::Notifications, Icon::Bell, "Notifications", unread_notifications),
            (NavTab::Messages, Icon::Message, "Messages", unread_messages),
            (NavTab::More, Icon::Settings, "More", 0),
        ];

        for (tab, icon, label, badge) in nav_items {
            let selected = active_tab == tab;
            let row_w = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 34.0), Sense::click());

            if ui.is_rect_visible(rect) {
                let p = ui.painter();
                let bg = if selected {
                    MOODLE_ORANGE
                } else if resp.hovered() {
                    pal.bg_subtle
                } else {
                    Color32::TRANSPARENT
                };
                let fg = if selected {
                    Color32::WHITE
                } else {
                    pal.text_primary
                };
                let icon_col = if selected {
                    Color32::WHITE
                } else {
                    pal.text_secondary
                };

                p.rect_filled(rect, CornerRadius::same(8), bg);

                let icon_rect = Rect::from_center_size(
                    Pos2::new(rect.left() + 20.0, rect.center().y),
                    Vec2::splat(16.0),
                );
                paint_icon_in_rect(p, icon, icon_rect, icon_col);

                p.text(
                    Pos2::new(rect.left() + 36.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(13.0),
                    fg,
                );

                if badge > 0 {
                    let badge_str = if badge > 99 {
                        "99+".to_string()
                    } else {
                        badge.to_string()
                    };
                    let badge_bg = if selected { Color32::WHITE } else { MOODLE_RED };
                    let badge_fg = if selected { MOODLE_ORANGE } else { Color32::WHITE };
                    let badge_w = (badge_str.len() as f32 * 7.0 + 12.0).max(20.0);
                    let badge_rect = Rect::from_center_size(
                        Pos2::new(rect.right() - 10.0 - badge_w * 0.5, rect.center().y),
                        Vec2::new(badge_w, 18.0),
                    );
                    p.rect_filled(badge_rect, CornerRadius::same(9), badge_bg);
                    p.text(
                        badge_rect.center(),
                        Align2::CENTER_CENTER,
                        badge_str,
                        FontId::proportional(10.5),
                        badge_fg,
                    );
                }
            }

            if resp.clicked() {
                action = Some(SidebarAction::SelectTab(tab));
            }
            ui.add_space(2.0);
        }

        // Fixed-height bottom user status card + build version footer (guaranteed inside visible bounds)
        if let Some(acc) = active_account {
            let card_h = 52.0;
            let ver_h = 16.0;
            let remaining = (ui.available_height() - card_h - ver_h - 8.0).max(8.0);
            ui.add_space(remaining);

            let row_w = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(Vec2::new(row_w, card_h), Sense::hover());
            if ui.is_rect_visible(rect) {
                let p = ui.painter();
                p.rect_filled(rect, CornerRadius::same(9), pal.bg_subtle);
                p.rect_stroke(
                    rect,
                    CornerRadius::same(9),
                    egui::Stroke::new(1.0_f32, pal.border_subtle),
                    egui::StrokeKind::Inside,
                );

                let av_center = Pos2::new(rect.left() + 24.0, rect.center().y);
                p.circle_filled(av_center, 14.0, MOODLE_ORANGE);
                p.text(
                    av_center,
                    Align2::CENTER_CENTER,
                    initials_from_name(&acc.fullname),
                    FontId::proportional(11.5),
                    Color32::WHITE,
                );

                p.text(
                    Pos2::new(rect.left() + 46.0, rect.center().y - 7.0),
                    Align2::LEFT_CENTER,
                    truncate_ellipsis(&acc.fullname, 18),
                    FontId::proportional(12.0),
                    pal.text_primary,
                );

                let dot_col = if alerts_enabled {
                    MOODLE_GREEN
                } else {
                    pal.text_muted
                };
                let dot_center = Pos2::new(rect.left() + 50.0, rect.center().y + 8.0);
                p.circle_filled(dot_center, 3.2, dot_col);
                p.text(
                    Pos2::new(rect.left() + 58.0, rect.center().y + 8.0),
                    Align2::LEFT_CENTER,
                    if alerts_enabled {
                        "Alerts active"
                    } else {
                        "Alerts paused"
                    },
                    FontId::proportional(10.5),
                    pal.text_muted,
                );
            }

            ui.add_space(4.0);
            let (ver_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, ver_h), Sense::hover());
            if ui.is_rect_visible(ver_rect) {
                ui.painter().text(
                    ver_rect.center(),
                    Align2::CENTER_CENTER,
                    AppIdentity::current().version_badge(),
                    FontId::proportional(10.0),
                    pal.text_muted,
                );
            }
        }

        action
    }
}
