use chrono::{Local, TimeZone, Utc};
use egui::{
    Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Layout, Margin, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2,
};

use crate::core::html::{parse_html_blocks, HtmlBlock};

use super::icons::{paint_icon, paint_icon_in_rect, Icon};

pub const MOODLE_ORANGE: Color32 = Color32::from_rgb(249, 128, 18);
pub const MOODLE_ORANGE_HOVER: Color32 = Color32::from_rgb(232, 114, 10);
pub const MOODLE_BLUE: Color32 = Color32::from_rgb(15, 108, 191);
pub const MOODLE_GREEN: Color32 = Color32::from_rgb(46, 133, 64);
pub const MOODLE_RED: Color32 = Color32::from_rgb(202, 49, 32);
pub const MOODLE_PURPLE: Color32 = Color32::from_rgb(112, 62, 168);

#[derive(Debug, Clone, Copy)]
pub struct MoodlePalette {
    pub bg_canvas: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub bg_subtle: Color32,
    pub bg_input: Color32,
    pub orange_soft: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
}

impl MoodlePalette {
    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                bg_canvas: Color32::from_rgb(15, 18, 23),
                bg_sidebar: Color32::from_rgb(20, 24, 31),
                bg_card: Color32::from_rgb(25, 30, 38),
                bg_card_hover: Color32::from_rgb(33, 39, 49),
                bg_subtle: Color32::from_rgb(31, 37, 46),
                bg_input: Color32::from_rgb(21, 25, 32),
                orange_soft: Color32::from_rgb(56, 33, 14),
                border: Color32::from_rgb(45, 53, 66),
                border_subtle: Color32::from_rgb(36, 42, 53),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(196, 205, 217),
                text_muted: Color32::from_rgb(138, 150, 166),
            }
        } else {
            Self {
                bg_canvas: Color32::from_rgb(245, 247, 250),
                bg_sidebar: Color32::from_rgb(255, 255, 255),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_card_hover: Color32::from_rgb(248, 250, 252),
                bg_subtle: Color32::from_rgb(239, 243, 248),
                bg_input: Color32::from_rgb(255, 255, 255),
                orange_soft: Color32::from_rgb(255, 244, 234),
                border: Color32::from_rgb(226, 232, 240),
                border_subtle: Color32::from_rgb(236, 240, 245),
                text_primary: Color32::from_rgb(24, 29, 36),
                text_secondary: Color32::from_rgb(71, 82, 96),
                text_muted: Color32::from_rgb(112, 124, 138),
            }
        }
    }
}

/// Loads native OS UI font (Segoe UI on Windows) for crisp modern rendering and full diacritics.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];

    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("system_ui".to_owned(), FontData::from_owned(bytes).into());
            if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
                family.insert(0, "system_ui".to_owned());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);
}

pub fn apply_moodle_theme(ctx: &egui::Context, dark: bool) -> MoodlePalette {
    let pal = MoodlePalette::from_dark(dark);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = pal.bg_canvas;
    visuals.window_fill = pal.bg_card;
    visuals.extreme_bg_color = pal.bg_input;
    visuals.faint_bg_color = pal.bg_subtle;
    visuals.selection.bg_fill = MOODLE_ORANGE;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.hyperlink_color = MOODLE_BLUE;

    visuals.widgets.noninteractive.bg_fill = pal.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.weak_bg_fill = pal.bg_input;
    visuals.widgets.inactive.bg_fill = pal.bg_input;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.weak_bg_fill = pal.bg_input;
    visuals.widgets.hovered.bg_fill = pal.bg_card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, MOODLE_ORANGE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.open.weak_bg_fill = pal.bg_input;
    visuals.widgets.open.bg_fill = pal.bg_input;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, MOODLE_ORANGE);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.weak_bg_fill = MOODLE_ORANGE;
    visuals.widgets.active.bg_fill = MOODLE_ORANGE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.window_corner_radius = CornerRadius::same(10);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.interact_size.y = 28.0;
    // Allow Shift+scroll (touchpad or wheel) to scroll vertical-only ScrollAreas while selecting text,
    // and ensure text labels across all views remain selectable for copying.
    style.always_scroll_the_only_direction = true;
    style.interaction.selectable_labels = true;
    ctx.set_style(style);

    pal
}

pub fn card_frame(pal: &MoodlePalette) -> Frame {
    Frame::NONE
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

pub fn compact_card_frame(pal: &MoodlePalette) -> Frame {
    Frame::NONE
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
}

pub fn highlighted_card_frame(pal: &MoodlePalette) -> Frame {
    Frame::NONE
        .fill(pal.orange_soft)
        .stroke(Stroke::new(1.0_f32, MOODLE_ORANGE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
}

pub fn primary_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).size(12.5).color(Color32::WHITE).strong())
        .fill(MOODLE_ORANGE)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 30.0))
}

pub fn secondary_button<'a>(label: &'a str, pal: &MoodlePalette) -> egui::Button<'a> {
    egui::Button::new(RichText::new(label).size(12.5).color(pal.text_primary))
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 30.0))
}

/// Perfectly vertically aligned custom button with a crisp vector icon + text.
pub fn action_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    bg: Color32,
    hover_bg: Color32,
    fg: Color32,
    border: Option<Color32>,
    height: f32,
) -> Response {
    let font_id = FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, fg);
    let icon_size = 14.0;
    let gap = if label.is_empty() { 0.0 } else { 6.0 };
    let pad_x = if label.is_empty() { 7.0 } else { 10.0 };
    let width = pad_x * 2.0 + icon_size + gap + galley.size().x;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() { hover_bg } else { bg };
        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
        if let Some(bcol) = border {
            let bcol = if resp.hovered() { MOODLE_ORANGE } else { bcol };
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(7),
                Stroke::new(1.0_f32, bcol),
                egui::StrokeKind::Inside,
            );
        }

        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + pad_x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        );
        paint_icon_in_rect(ui.painter(), icon, icon_rect, fg);

        if !label.is_empty() {
            let text_pos = Pos2::new(
                icon_rect.right() + gap,
                rect.center().y - galley.size().y * 0.5,
            );
            ui.painter().galley(text_pos, galley, fg);
        }
    }
    resp
}

pub fn primary_icon_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    action_button(
        ui,
        icon,
        label,
        MOODLE_ORANGE,
        MOODLE_ORANGE_HOVER,
        Color32::WHITE,
        None,
        30.0,
    )
}

pub fn secondary_icon_button(ui: &mut Ui, pal: &MoodlePalette, icon: Icon, label: &str) -> Response {
    action_button(
        ui,
        icon,
        label,
        pal.bg_card,
        pal.bg_card_hover,
        pal.text_primary,
        Some(pal.border),
        30.0,
    )
}

pub fn icon_only_button(
    ui: &mut Ui,
    pal: &MoodlePalette,
    icon: Icon,
    tooltip: &str,
) -> Response {
    let resp = action_button(
        ui,
        icon,
        "",
        pal.bg_card,
        pal.bg_card_hover,
        pal.text_secondary,
        Some(pal.border),
        28.0,
    );
    resp.on_hover_text(tooltip)
}

pub fn moodle_logo_badge(ui: &mut Ui, logo: Option<&egui::TextureHandle>, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if let Some(tex) = logo {
        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
    } else {
        let radius = (size * 0.24).round() as u8;
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius), MOODLE_ORANGE);
        let icon_rect = rect.shrink(size * 0.18);
        paint_icon_in_rect(ui.painter(), Icon::Cap, icon_rect, Color32::WHITE);
    }
}

/// Paints a compact, vertically centered 20px pill badge with exact text centering.
pub fn pill_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    let font_id = egui::FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id, fg);
    let size = Vec2::new((galley.size().x + 14.0).ceil(), 20.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), bg);
    let text_pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, fg);
}

/// Renders a modern circular checkbox with a small, cleanly inset checkmark
/// that fits comfortably inside the circle without touching the border.
/// Measures wrapped label text cleanly so it works in narrow panels, full-width rows,
/// and right-to-left toolbars without horizontal offset or clipping.
pub fn moodle_checkbox(ui: &mut Ui, pal: &MoodlePalette, checked: &mut bool, label: &str) -> bool {
    let mut changed = false;
    let avail_w = ui.available_width().max(80.0);
    let circle_size = 18.0;
    let gap = 8.0;
    let label_max_w = (avail_w - circle_size - gap).max(40.0);

    let galley = ui.painter().layout(
        label.to_string(),
        FontId::proportional(12.5),
        pal.text_primary,
        label_max_w,
    );
    let text_size = galley.size();
    let row_h = text_size.y.max(circle_size).ceil() + 2.0;
    let row_w = (circle_size + gap + text_size.x).min(avail_w);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
    if ui.is_rect_visible(rect) {
        let r = circle_size * 0.5;
        let c = Pos2::new(rect.left() + r, rect.center().y);

        if *checked {
            ui.painter().circle_filled(c, r, MOODLE_ORANGE);
            let tick_stroke = Stroke::new(1.7_f32, Color32::WHITE);
            let p0 = Pos2::new(c.x - 3.6, c.y + 0.2);
            let p1 = Pos2::new(c.x - 1.0, c.y + 2.8);
            let p2 = Pos2::new(c.x + 3.8, c.y - 2.6);
            ui.painter().line_segment([p0, p1], tick_stroke);
            ui.painter().line_segment([p1, p2], tick_stroke);
        } else {
            ui.painter().circle_filled(c, r, pal.bg_input);
            let border_col = if resp.hovered() {
                MOODLE_ORANGE
            } else {
                pal.border
            };
            ui.painter()
                .circle_stroke(c, r - 0.5, Stroke::new(1.2_f32, border_col));
        }

        let text_pos = Pos2::new(
            rect.left() + circle_size + gap,
            rect.center().y - text_size.y * 0.5,
        );
        ui.painter().galley(text_pos, galley, pal.text_primary);
    }

    if resp.clicked() {
        *checked = !*checked;
        changed = true;
    }
    changed
}

/// Vertically centered, cleanly padded single-line text input box (exact 30px height, flush with buttons).
pub fn styled_text_input(
    ui: &mut Ui,
    pal: &MoodlePalette,
    value: &mut String,
    hint: &str,
    width: f32,
) -> Response {
    let mut inner_resp = None;
    Frame::NONE
        .fill(pal.bg_input)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.set_height(28.0);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let resp = ui.add_sized(
                    [(width - 16.0).max(80.0), 22.0],
                    egui::TextEdit::singleline(value)
                        .frame(false)
                        .vertical_align(egui::Align::Center)
                        .margin(Margin::ZERO)
                        .hint_text(hint),
                );
                inner_resp = Some(resp);
            });
        });
    inner_resp.unwrap()
}

pub fn truncate_ellipsis(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}...")
    } else {
        head
    }
}

/// Deterministic Moodle course banner accent color.
pub fn course_banner_color(course_id: i64) -> Color32 {
    const COLORS: [Color32; 7] = [
        Color32::from_rgb(235, 118, 16), // Moodle Orange
        Color32::from_rgb(18, 106, 184), // Moodle Blue
        Color32::from_rgb(42, 128, 94),  // Emerald
        Color32::from_rgb(108, 66, 166), // Indigo
        Color32::from_rgb(186, 60, 76),  // Crimson
        Color32::from_rgb(22, 126, 142), // Teal
        Color32::from_rgb(76, 92, 112),  // Slate
    ];
    let idx = (course_id.unsigned_abs() as usize) % COLORS.len();
    COLORS[idx]
}

/// Moodle 4.x activity type color, icon, & human label.
pub fn module_badge_style(modname: &str) -> (Icon, Color32, &'static str) {
    match modname {
        "assign" => (Icon::File, Color32::from_rgb(219, 77, 138), "Assignment"),
        "quiz" => (Icon::Check, Color32::from_rgb(219, 77, 138), "Quiz"),
        "forum" => (Icon::Message, Color32::from_rgb(232, 86, 64), "Forum"),
        "resource" => (Icon::Download, Color32::from_rgb(40, 138, 214), "File"),
        "folder" => (Icon::Folder, Color32::from_rgb(40, 138, 214), "Folder"),
        "url" => (Icon::Link, Color32::from_rgb(40, 138, 214), "External Link"),
        "page" | "book" => (Icon::Book, Color32::from_rgb(40, 138, 214), "Page"),
        "label" => (Icon::File, Color32::from_rgb(120, 132, 148), "Note"),
        "choice" | "feedback" | "survey" => {
            (Icon::Check, Color32::from_rgb(22, 152, 108), "Feedback")
        }
        "lesson" | "scorm" | "h5pactivity" => {
            (Icon::Cap, Color32::from_rgb(235, 118, 16), "Interactive")
        }
        "chat" | "bigbluebuttonbn" => (Icon::Message, Color32::from_rgb(232, 86, 64), "Live"),
        "attendance" => (Icon::Calendar, Color32::from_rgb(46, 133, 64), "Attendance"),
        _ => (Icon::Globe, Color32::from_rgb(100, 112, 128), "Activity"),
    }
}

pub fn format_timestamp(ts: i64) -> String {
    if ts <= 0 {
        return "-".into();
    }
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => dt.format("%d %b %Y, %H:%M").to_string(),
        None => "-".into(),
    }
}

pub fn format_short_date(ts: i64) -> String {
    if ts <= 0 {
        return "-".into();
    }
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => dt.format("%d %b %H:%M").to_string(),
        None => "-".into(),
    }
}

pub fn format_relative_due(ts: i64) -> (String, Color32) {
    if ts <= 0 {
        return ("No due date".into(), Color32::from_rgb(120, 130, 140));
    }
    let diff = ts - Utc::now().timestamp();
    if diff < 0 {
        let hours = (-diff) / 3600;
        let label = if hours < 24 {
            format!("Overdue {}h", hours.max(1))
        } else {
            format!("Overdue {}d", hours / 24)
        };
        (label, MOODLE_RED)
    } else if diff < 3600 {
        (format!("Due in {}m", (diff / 60).max(1)), MOODLE_RED)
    } else if diff < 86400 {
        (format!("Due in {}h", diff / 3600), MOODLE_ORANGE)
    } else {
        let days = diff / 86400;
        (
            format!("Due in {days}d"),
            if days <= 3 { MOODLE_ORANGE } else { MOODLE_BLUE },
        )
    }
}

pub fn format_filesize(bytes: i64) -> String {
    if bytes <= 0 {
        return String::new();
    }
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Source for the in-app image preview lightbox.
#[derive(Debug, Clone)]
pub enum ImagePreviewSource {
    RemoteUrl(String),
    LocalFile(std::path::PathBuf),
}

/// Request queued from any view (HTML `<img>`, attachments, course files, or staged uploads)
/// to open the in-app image lightbox.
#[derive(Debug, Clone)]
pub struct ImagePreviewRequest {
    pub title: String,
    pub source: ImagePreviewSource,
}

fn image_preview_slot_id() -> egui::Id {
    egui::Id::new("moodle_pending_image_preview")
}

/// Queues an image preview request to be picked up by the top-level app lightbox.
pub fn request_image_preview(ctx: &egui::Context, req: ImagePreviewRequest) {
    ctx.data_mut(|d| {
        d.insert_temp(image_preview_slot_id(), req);
    });
}

/// Takes any pending image preview request queued during the current UI pass.
pub fn take_pending_image_preview(ctx: &egui::Context) -> Option<ImagePreviewRequest> {
    ctx.data_mut(|d| {
        let req = d.get_temp::<ImagePreviewRequest>(image_preview_slot_id());
        if req.is_some() {
            d.remove::<ImagePreviewRequest>(image_preview_slot_id());
        }
        req
    })
}

pub fn render_html(ui: &mut Ui, pal: &MoodlePalette, html: &str) {
    let _ = render_html_with_link_handler(ui, pal, html, false);
}

/// Renders HTML blocks and intercepts internal Moodle activity/course links (such as
/// `"Go to activity"` inside notifications) instead of opening them in an external browser.
/// Returns `Some(href)` when an internal Moodle link was clicked.
pub fn render_html_in_app(ui: &mut Ui, pal: &MoodlePalette, html: &str) -> Option<String> {
    render_html_with_link_handler(ui, pal, html, true)
}

fn render_html_with_link_handler(
    ui: &mut Ui,
    pal: &MoodlePalette,
    html: &str,
    intercept_moodle_links: bool,
) -> Option<String> {
    let mut clicked_internal_href: Option<String> = None;
    let blocks = parse_html_blocks(html);
    for (block_idx, block) in blocks.into_iter().enumerate() {
        match block {
            HtmlBlock::Heading(text) => {
                ui.add_space(3.0);
                ui.label(
                    RichText::new(text)
                        .size(14.0)
                        .strong()
                        .color(pal.text_primary),
                );
            }
            HtmlBlock::Paragraph(text) => {
                ui.label(RichText::new(text).size(13.0).color(pal.text_secondary));
            }
            HtmlBlock::Bullet(text) => {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("-").color(MOODLE_ORANGE).strong());
                    ui.label(RichText::new(text).size(13.0).color(pal.text_secondary));
                });
            }
            HtmlBlock::Quote(text) => {
                Frame::NONE
                    .fill(pal.bg_subtle)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(text)
                                .italics()
                                .size(12.5)
                                .color(pal.text_secondary),
                        );
                    });
            }
            HtmlBlock::CodeBlock { language, code } => {
                ui.add_space(4.0);
                let code_bg = if ui.visuals().dark_mode {
                    Color32::from_rgb(18, 22, 29)
                } else {
                    Color32::from_rgb(245, 247, 250)
                };
                Frame::NONE
                    .fill(code_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if let Some(lang) = &language {
                                pill_badge(ui, lang, pal.bg_card, pal.text_muted);
                            } else {
                                ui.label(
                                    RichText::new("Code")
                                        .size(11.0)
                                        .strong()
                                        .color(pal.text_muted),
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Copy")
                                                .size(11.0)
                                                .color(pal.text_secondary),
                                        )
                                        .fill(pal.bg_card)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(5)),
                                    )
                                    .clicked()
                                {
                                    ui.ctx().copy_text(code.clone());
                                }
                            });
                        });
                        ui.add_space(6.0);
                        egui::ScrollArea::horizontal()
                            .id_salt(("html_code", block_idx, code.len()))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&code)
                                        .font(FontId::monospace(12.0))
                                        .color(pal.text_primary),
                                );
                            });
                    });
                ui.add_space(4.0);
            }
            HtmlBlock::Table { headers, rows } => {
                ui.add_space(4.0);
                let col_count = headers
                    .len()
                    .max(rows.iter().map(Vec::len).max().unwrap_or(0));
                if col_count > 0 {
                    Frame::NONE
                        .fill(pal.bg_card)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt(("html_table", block_idx, col_count, rows.len()))
                                .show(ui, |ui| {
                                    egui::Grid::new(("html_table_grid", block_idx, col_count))
                                        .striped(true)
                                        .spacing([14.0, 6.0])
                                        .min_col_width(60.0)
                                        .show(ui, |ui| {
                                            if !headers.is_empty() {
                                                for col_idx in 0..col_count {
                                                    let cell = headers
                                                        .get(col_idx)
                                                        .map(String::as_str)
                                                        .unwrap_or("");
                                                    ui.label(
                                                        RichText::new(cell)
                                                            .size(12.5)
                                                            .strong()
                                                            .color(pal.text_primary),
                                                    );
                                                }
                                                ui.end_row();
                                            }
                                            for row in &rows {
                                                for col_idx in 0..col_count {
                                                    let cell = row
                                                        .get(col_idx)
                                                        .map(String::as_str)
                                                        .unwrap_or("");
                                                    ui.label(
                                                        RichText::new(cell)
                                                            .size(12.5)
                                                            .color(pal.text_secondary),
                                                    );
                                                }
                                                ui.end_row();
                                            }
                                        });
                                });
                        });
                }
                ui.add_space(4.0);
            }
            HtmlBlock::Image { src, alt } => {
                ui.add_space(4.0);
                let label = if !alt.is_empty() {
                    alt.clone()
                } else {
                    src.rsplit('/')
                        .next()
                        .and_then(|s| s.split('?').next())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Embedded image")
                        .to_string()
                };
                Frame::NONE
                    .fill(pal.bg_subtle)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            paint_icon(ui, Icon::Image, 15.0, MOODLE_ORANGE);
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(truncate_ellipsis(&label, 52))
                                    .size(12.5)
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if secondary_icon_button(ui, pal, Icon::Eye, "Preview")
                                    .on_hover_text(&src)
                                    .clicked()
                                {
                                    request_image_preview(
                                        ui.ctx(),
                                        ImagePreviewRequest {
                                            title: label.clone(),
                                            source: ImagePreviewSource::RemoteUrl(src.clone()),
                                        },
                                    );
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
            HtmlBlock::Link { label, href } => {
                let is_moodle_link = intercept_moodle_links
                    && crate::core::notifications::parse_moodle_activity_url(&href).is_some();
                ui.horizontal(|ui| {
                    if is_moodle_link {
                        if primary_icon_button(
                            ui,
                            Icon::ChevronRight,
                            &truncate_ellipsis(&label, 48),
                        )
                        .clicked()
                        {
                            clicked_internal_href = Some(href.clone());
                        }
                    } else if secondary_icon_button(
                        ui,
                        pal,
                        Icon::ExternalLink,
                        &truncate_ellipsis(&label, 48),
                    )
                    .on_hover_text(&href)
                    .clicked()
                    {
                        let _ = open::that(&href);
                    }
                });
            }
        }
    }
    clicked_internal_href
}

pub fn avatar_circle(ui: &mut Ui, initials: &str, bg: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size * 0.5, bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        initials,
        FontId::proportional(size * 0.40),
        Color32::WHITE,
    );
}

pub fn initials_from_name(name: &str) -> String {
    let mut chars = String::new();
    for part in name.split_whitespace().take(2) {
        if let Some(c) = part.chars().next() {
            chars.push(c.to_ascii_uppercase());
        }
    }
    if chars.is_empty() {
        "M".into()
    } else {
        chars
    }
}
