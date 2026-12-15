use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// Crisp resolution-independent vector icons painted directly via `egui::Painter`.
/// Eliminates missing Unicode emoji glyphs (`☐`) on all platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Book,
    Calendar,
    Bell,
    Message,
    Settings,
    Refresh,
    Switch,
    ArrowLeft,
    ChevronRight,
    ChevronDown,
    ChevronLeft,
    Check,
    ExternalLink,
    Download,
    Upload,
    File,
    Folder,
    Link,
    Paperclip,
    Search,
    Star,
    Send,
    Globe,
    Close,
    Plus,
    Trash,
    Sun,
    Moon,
    Logout,
    Power,
    Eye,
    EyeOff,
    Image,
    Cap,
}

/// Allocates a square slot and paints the requested vector icon centered inside it.
pub fn paint_icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon_in_rect(ui.painter(), icon, rect, color);
    rect
}

/// Paints a vector icon centered inside `rect`.
pub fn paint_icon_in_rect(painter: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
    let s = rect.width().min(rect.height());
    let stroke_w = (s * 0.11).clamp(1.25_f32, 2.2_f32);
    let stroke = Stroke::new(stroke_w, color);

    // Helper mapping normalized 0..1 coordinates into `rect`
    let p = |nx: f32, ny: f32| -> Pos2 {
        Pos2::new(
            rect.center().x + (nx - 0.5) * s,
            rect.center().y + (ny - 0.5) * s,
        )
    };

    match icon {
        Icon::Home => {
            // Roof
            painter.line_segment([p(0.14, 0.50), p(0.50, 0.16)], stroke);
            painter.line_segment([p(0.50, 0.16), p(0.86, 0.50)], stroke);
            // Walls + base
            painter.line_segment([p(0.24, 0.44), p(0.24, 0.84)], stroke);
            painter.line_segment([p(0.76, 0.44), p(0.76, 0.84)], stroke);
            painter.line_segment([p(0.24, 0.84), p(0.76, 0.84)], stroke);
            // Door
            painter.line_segment([p(0.43, 0.84), p(0.43, 0.60)], stroke);
            painter.line_segment([p(0.57, 0.84), p(0.57, 0.60)], stroke);
            painter.line_segment([p(0.43, 0.60), p(0.57, 0.60)], stroke);
        }
        Icon::Book => {
            // Open book left & right pages
            let r_left = Rect::from_min_max(p(0.14, 0.22), p(0.50, 0.80));
            let r_right = Rect::from_min_max(p(0.50, 0.22), p(0.86, 0.80));
            painter.rect_stroke(r_left, 2.0, stroke, egui::StrokeKind::Middle);
            painter.rect_stroke(r_right, 2.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment([p(0.24, 0.40), p(0.41, 0.40)], stroke);
            painter.line_segment([p(0.24, 0.56), p(0.41, 0.56)], stroke);
            painter.line_segment([p(0.59, 0.40), p(0.76, 0.40)], stroke);
            painter.line_segment([p(0.59, 0.56), p(0.76, 0.56)], stroke);
        }
        Icon::Calendar => {
            let box_rect = Rect::from_min_max(p(0.16, 0.24), p(0.84, 0.84));
            painter.rect_stroke(box_rect, 2.5, stroke, egui::StrokeKind::Middle);
            painter.line_segment([p(0.16, 0.43), p(0.84, 0.43)], stroke);
            painter.line_segment([p(0.34, 0.14), p(0.34, 0.30)], stroke);
            painter.line_segment([p(0.66, 0.14), p(0.66, 0.30)], stroke);
            // Date dots
            painter.circle_filled(p(0.35, 0.58), s * 0.05, color);
            painter.circle_filled(p(0.50, 0.58), s * 0.05, color);
            painter.circle_filled(p(0.65, 0.58), s * 0.05, color);
            painter.circle_filled(p(0.35, 0.72), s * 0.05, color);
            painter.circle_filled(p(0.50, 0.72), s * 0.05, color);
        }
        Icon::Bell => {
            // Dome + bell body
            painter.line_segment([p(0.26, 0.68), p(0.28, 0.42)], stroke);
            painter.line_segment([p(0.74, 0.68), p(0.72, 0.42)], stroke);
            painter.line_segment([p(0.28, 0.42), p(0.36, 0.24)], stroke);
            painter.line_segment([p(0.36, 0.24), p(0.50, 0.18)], stroke);
            painter.line_segment([p(0.50, 0.18), p(0.64, 0.24)], stroke);
            painter.line_segment([p(0.64, 0.24), p(0.72, 0.42)], stroke);
            painter.line_segment([p(0.18, 0.68), p(0.82, 0.68)], stroke);
            // Clapper
            painter.circle_filled(p(0.50, 0.80), s * 0.075, color);
        }
        Icon::Message => {
            let bubble = Rect::from_min_max(p(0.15, 0.18), p(0.85, 0.70));
            painter.rect_stroke(bubble, 3.0, stroke, egui::StrokeKind::Middle);
            // Tail
            painter.line_segment([p(0.28, 0.70), p(0.22, 0.85)], stroke);
            painter.line_segment([p(0.22, 0.85), p(0.42, 0.70)], stroke);
            // Text lines
            painter.line_segment([p(0.30, 0.38), p(0.70, 0.38)], stroke);
            painter.line_segment([p(0.30, 0.53), p(0.58, 0.53)], stroke);
        }
        Icon::Settings => {
            // 3 sleek horizontal sliders (modern Settings/More icon)
            painter.line_segment([p(0.16, 0.26), p(0.84, 0.26)], stroke);
            painter.line_segment([p(0.16, 0.50), p(0.84, 0.50)], stroke);
            painter.line_segment([p(0.16, 0.74), p(0.84, 0.74)], stroke);
            painter.circle_filled(p(0.34, 0.26), s * 0.09, color);
            painter.circle_filled(p(0.66, 0.50), s * 0.09, color);
            painter.circle_filled(p(0.42, 0.74), s * 0.09, color);
        }
        Icon::Refresh => {
            // Circular arrows
            let r = s * 0.30;
            let c = rect.center();
            let steps = 14;
            for i in 0..steps {
                let a0 = -0.3 + (i as f32 / steps as f32) * 4.8;
                let a1 = -0.3 + ((i + 1) as f32 / steps as f32) * 4.8;
                let p0 = Pos2::new(c.x + r * a0.cos(), c.y + r * a0.sin());
                let p1 = Pos2::new(c.x + r * a1.cos(), c.y + r * a1.sin());
                painter.line_segment([p0, p1], stroke);
            }
            // Arrow head
            painter.line_segment([p(0.77, 0.18), p(0.80, 0.42)], stroke);
            painter.line_segment([p(0.58, 0.38), p(0.80, 0.42)], stroke);
        }
        Icon::Switch => {
            // Left-right swap arrows
            painter.line_segment([p(0.20, 0.35), p(0.80, 0.35)], stroke);
            painter.line_segment([p(0.65, 0.22), p(0.80, 0.35)], stroke);
            painter.line_segment([p(0.65, 0.48), p(0.80, 0.35)], stroke);

            painter.line_segment([p(0.80, 0.65), p(0.20, 0.65)], stroke);
            painter.line_segment([p(0.35, 0.52), p(0.20, 0.65)], stroke);
            painter.line_segment([p(0.35, 0.78), p(0.20, 0.65)], stroke);
        }
        Icon::ArrowLeft => {
            painter.line_segment([p(0.80, 0.50), p(0.22, 0.50)], stroke);
            painter.line_segment([p(0.45, 0.26), p(0.22, 0.50)], stroke);
            painter.line_segment([p(0.45, 0.74), p(0.22, 0.50)], stroke);
        }
        Icon::ChevronRight => {
            painter.line_segment([p(0.36, 0.24), p(0.64, 0.50)], stroke);
            painter.line_segment([p(0.64, 0.50), p(0.36, 0.76)], stroke);
        }
        Icon::ChevronLeft => {
            painter.line_segment([p(0.64, 0.24), p(0.36, 0.50)], stroke);
            painter.line_segment([p(0.36, 0.50), p(0.64, 0.76)], stroke);
        }
        Icon::ChevronDown => {
            painter.line_segment([p(0.24, 0.36), p(0.50, 0.64)], stroke);
            painter.line_segment([p(0.50, 0.64), p(0.76, 0.36)], stroke);
        }
        Icon::Check => {
            painter.line_segment([p(0.20, 0.52), p(0.42, 0.74)], stroke);
            painter.line_segment([p(0.42, 0.74), p(0.82, 0.28)], stroke);
        }
        Icon::ExternalLink => {
            // Open square + arrow top-right
            painter.line_segment([p(0.48, 0.22), p(0.20, 0.22)], stroke);
            painter.line_segment([p(0.20, 0.22), p(0.20, 0.80)], stroke);
            painter.line_segment([p(0.20, 0.80), p(0.78, 0.80)], stroke);
            painter.line_segment([p(0.78, 0.80), p(0.78, 0.52)], stroke);
            painter.line_segment([p(0.46, 0.54), p(0.82, 0.18)], stroke);
            painter.line_segment([p(0.60, 0.18), p(0.82, 0.18)], stroke);
            painter.line_segment([p(0.82, 0.18), p(0.82, 0.40)], stroke);
        }
        Icon::Download => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.64)], stroke);
            painter.line_segment([p(0.32, 0.48), p(0.50, 0.66)], stroke);
            painter.line_segment([p(0.68, 0.48), p(0.50, 0.66)], stroke);
            painter.line_segment([p(0.20, 0.70), p(0.20, 0.82)], stroke);
            painter.line_segment([p(0.20, 0.82), p(0.80, 0.82)], stroke);
            painter.line_segment([p(0.80, 0.82), p(0.80, 0.70)], stroke);
        }
        Icon::Upload => {
            painter.line_segment([p(0.50, 0.66), p(0.50, 0.20)], stroke);
            painter.line_segment([p(0.32, 0.36), p(0.50, 0.18)], stroke);
            painter.line_segment([p(0.68, 0.36), p(0.50, 0.18)], stroke);
            painter.line_segment([p(0.20, 0.70), p(0.20, 0.82)], stroke);
            painter.line_segment([p(0.20, 0.82), p(0.80, 0.82)], stroke);
            painter.line_segment([p(0.80, 0.82), p(0.80, 0.70)], stroke);
        }
        Icon::File => {
            painter.line_segment([p(0.24, 0.16), p(0.58, 0.16)], stroke);
            painter.line_segment([p(0.58, 0.16), p(0.76, 0.34)], stroke);
            painter.line_segment([p(0.76, 0.34), p(0.76, 0.84)], stroke);
            painter.line_segment([p(0.76, 0.84), p(0.24, 0.84)], stroke);
            painter.line_segment([p(0.24, 0.84), p(0.24, 0.16)], stroke);
            painter.line_segment([p(0.58, 0.16), p(0.58, 0.34)], stroke);
            painter.line_segment([p(0.58, 0.34), p(0.76, 0.34)], stroke);
        }
        Icon::Folder => {
            painter.line_segment([p(0.16, 0.24), p(0.42, 0.24)], stroke);
            painter.line_segment([p(0.42, 0.24), p(0.50, 0.34)], stroke);
            painter.line_segment([p(0.50, 0.34), p(0.84, 0.34)], stroke);
            painter.line_segment([p(0.84, 0.34), p(0.84, 0.78)], stroke);
            painter.line_segment([p(0.84, 0.78), p(0.16, 0.78)], stroke);
            painter.line_segment([p(0.16, 0.78), p(0.16, 0.24)], stroke);
        }
        Icon::Link => {
            let r1 = Rect::from_min_max(p(0.14, 0.36), p(0.54, 0.64));
            let r2 = Rect::from_min_max(p(0.46, 0.36), p(0.86, 0.64));
            painter.rect_stroke(r1, s * 0.14, stroke, egui::StrokeKind::Middle);
            painter.rect_stroke(r2, s * 0.14, stroke, egui::StrokeKind::Middle);
        }
        Icon::Paperclip => {
            painter.line_segment([p(0.32, 0.72), p(0.66, 0.38)], stroke);
            painter.line_segment([p(0.66, 0.38), p(0.56, 0.24)], stroke);
            painter.line_segment([p(0.56, 0.24), p(0.24, 0.56)], stroke);
            painter.line_segment([p(0.24, 0.56), p(0.38, 0.78)], stroke);
            painter.line_segment([p(0.38, 0.78), p(0.76, 0.40)], stroke);
        }
        Icon::Search => {
            painter.circle_stroke(p(0.44, 0.44), s * 0.25, stroke);
            painter.line_segment([p(0.62, 0.62), p(0.84, 0.84)], stroke);
        }
        Icon::Star => {
            let pts = [
                p(0.50, 0.14),
                p(0.61, 0.38),
                p(0.86, 0.41),
                p(0.67, 0.58),
                p(0.72, 0.84),
                p(0.50, 0.71),
                p(0.28, 0.84),
                p(0.33, 0.58),
                p(0.14, 0.41),
                p(0.39, 0.38),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], stroke);
            }
        }
        Icon::Send => {
            painter.line_segment([p(0.16, 0.22), p(0.84, 0.50)], stroke);
            painter.line_segment([p(0.84, 0.50), p(0.16, 0.78)], stroke);
            painter.line_segment([p(0.16, 0.78), p(0.30, 0.50)], stroke);
            painter.line_segment([p(0.30, 0.50), p(0.16, 0.22)], stroke);
            painter.line_segment([p(0.30, 0.50), p(0.66, 0.50)], stroke);
        }
        Icon::Globe => {
            painter.circle_stroke(p(0.50, 0.50), s * 0.34, stroke);
            painter.line_segment([p(0.16, 0.50), p(0.84, 0.50)], stroke);
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.84)], stroke);
            painter.line_segment([p(0.24, 0.33), p(0.76, 0.33)], stroke);
            painter.line_segment([p(0.24, 0.67), p(0.76, 0.67)], stroke);
        }
        Icon::Close => {
            painter.line_segment([p(0.24, 0.24), p(0.76, 0.76)], stroke);
            painter.line_segment([p(0.76, 0.24), p(0.24, 0.76)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([p(0.50, 0.20), p(0.50, 0.80)], stroke);
            painter.line_segment([p(0.20, 0.50), p(0.80, 0.50)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([p(0.20, 0.28), p(0.80, 0.28)], stroke);
            painter.line_segment([p(0.38, 0.20), p(0.62, 0.20)], stroke);
            painter.line_segment([p(0.28, 0.28), p(0.32, 0.82)], stroke);
            painter.line_segment([p(0.72, 0.28), p(0.68, 0.82)], stroke);
            painter.line_segment([p(0.32, 0.82), p(0.68, 0.82)], stroke);
            painter.line_segment([p(0.44, 0.42), p(0.44, 0.70)], stroke);
            painter.line_segment([p(0.56, 0.42), p(0.56, 0.70)], stroke);
        }
        Icon::Sun => {
            painter.circle_stroke(p(0.50, 0.50), s * 0.18, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p0 = Pos2::new(
                    rect.center().x + s * 0.27 * a.cos(),
                    rect.center().y + s * 0.27 * a.sin(),
                );
                let p1 = Pos2::new(
                    rect.center().x + s * 0.37 * a.cos(),
                    rect.center().y + s * 0.37 * a.sin(),
                );
                painter.line_segment([p0, p1], stroke);
            }
        }
        Icon::Moon => {
            painter.circle_stroke(p(0.48, 0.52), s * 0.28, stroke);
            painter.circle_filled(p(0.62, 0.38), s * 0.12, color);
        }
        Icon::Logout => {
            painter.line_segment([p(0.46, 0.20), p(0.22, 0.20)], stroke);
            painter.line_segment([p(0.22, 0.20), p(0.22, 0.80)], stroke);
            painter.line_segment([p(0.22, 0.80), p(0.46, 0.80)], stroke);
            painter.line_segment([p(0.42, 0.50), p(0.82, 0.50)], stroke);
            painter.line_segment([p(0.66, 0.34), p(0.82, 0.50)], stroke);
            painter.line_segment([p(0.66, 0.66), p(0.82, 0.50)], stroke);
        }
        Icon::Power => {
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.48)], stroke);
            let r = s * 0.28;
            let c = Pos2::new(rect.center().x, rect.center().y + s * 0.04);
            let steps = 14;
            for i in 0..steps {
                let a0 = -0.8 + (i as f32 / steps as f32) * 4.75;
                let a1 = -0.8 + ((i + 1) as f32 / steps as f32) * 4.75;
                let p0 = Pos2::new(c.x + r * a0.cos(), c.y + r * a0.sin());
                let p1 = Pos2::new(c.x + r * a1.cos(), c.y + r * a1.sin());
                painter.line_segment([p0, p1], stroke);
            }
        }
        Icon::Eye => {
            painter.line_segment([p(0.14, 0.50), p(0.32, 0.30)], stroke);
            painter.line_segment([p(0.32, 0.30), p(0.68, 0.30)], stroke);
            painter.line_segment([p(0.68, 0.30), p(0.86, 0.50)], stroke);
            painter.line_segment([p(0.86, 0.50), p(0.68, 0.70)], stroke);
            painter.line_segment([p(0.68, 0.70), p(0.32, 0.70)], stroke);
            painter.line_segment([p(0.32, 0.70), p(0.14, 0.50)], stroke);
            painter.circle_filled(p(0.50, 0.50), s * 0.10, color);
        }
        Icon::EyeOff => {
            painter.line_segment([p(0.18, 0.18), p(0.82, 0.82)], stroke);
            painter.line_segment([p(0.16, 0.50), p(0.36, 0.32)], stroke);
            painter.line_segment([p(0.64, 0.68), p(0.84, 0.50)], stroke);
        }
        Icon::Image => {
            let box_rect = Rect::from_min_max(p(0.14, 0.20), p(0.86, 0.80));
            painter.rect_stroke(box_rect, 2.5, stroke, egui::StrokeKind::Middle);
            painter.circle_filled(p(0.34, 0.38), s * 0.065, color);
            painter.line_segment([p(0.20, 0.74), p(0.44, 0.50)], stroke);
            painter.line_segment([p(0.44, 0.50), p(0.58, 0.64)], stroke);
            painter.line_segment([p(0.54, 0.60), p(0.68, 0.46)], stroke);
            painter.line_segment([p(0.68, 0.46), p(0.82, 0.74)], stroke);
        }
        Icon::Cap => {
            // Graduation cap (Moodle emblem!)
            let pts = [p(0.12, 0.44), p(0.50, 0.24), p(0.88, 0.44), p(0.50, 0.64)];
            for i in 0..4 {
                painter.line_segment([pts[i], pts[(i + 1) % 4]], stroke);
            }
            painter.line_segment([p(0.28, 0.54), p(0.28, 0.74)], stroke);
            painter.line_segment([p(0.72, 0.54), p(0.72, 0.74)], stroke);
            painter.line_segment([p(0.28, 0.74), p(0.50, 0.82)], stroke);
            painter.line_segment([p(0.50, 0.82), p(0.72, 0.74)], stroke);
            painter.line_segment([p(0.84, 0.46), p(0.84, 0.72)], stroke);
        }
    }
}
