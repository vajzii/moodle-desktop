//! In-app image preview lightbox for course attachments, embedded HTML images, and staged uploads.

use egui::{
    Align, Color32, CornerRadius, Frame, Key, Layout, Margin, Order, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2,
};

use super::icons::{paint_icon, Icon};
use super::theme::{
    icon_only_button, pill_badge, secondary_button, secondary_icon_button, truncate_ellipsis,
    ImagePreviewRequest, ImagePreviewSource, MoodlePalette, MOODLE_ORANGE, MOODLE_RED,
};

pub enum ImageViewerAction {
    Close,
    DownloadRemote { url: String, filename: String },
}

pub enum ImageViewerContent {
    Loading,
    Ready {
        texture: TextureHandle,
        size: [usize; 2],
    },
    Error(String),
}

/// Active state for the in-app image preview overlay.
pub struct ImageViewerState {
    pub request_id: u64,
    pub title: String,
    pub source: ImagePreviewSource,
    pub content: ImageViewerContent,
    /// `None` means auto-fit to modal viewport; `Some(z)` is an explicit zoom multiplier.
    pub zoom: Option<f32>,
}

impl ImageViewerState {
    pub fn loading(request_id: u64, req: ImagePreviewRequest) -> Self {
        Self {
            request_id,
            title: req.title,
            source: req.source,
            content: ImageViewerContent::Loading,
            zoom: None,
        }
    }

    pub fn set_decoded_image(
        &mut self,
        ctx: &egui::Context,
        rgba: Vec<u8>,
        width: usize,
        height: usize,
    ) {
        let color_img = egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
        let tex = ctx.load_texture(
            format!("moodle_img_preview_{}", self.request_id),
            color_img,
            TextureOptions::LINEAR,
        );
        self.content = ImageViewerContent::Ready {
            texture: tex,
            size: [width, height],
        };
    }
}

/// Decodes raw PNG/JPEG/GIF/WebP bytes into RGBA8 pixels + dimensions.
pub fn decode_image_bytes(bytes: &[u8]) -> Result<(Vec<u8>, usize, usize), String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("Could not decode image: {e}"))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err("Image has zero dimensions".into());
    }
    Ok((img.into_raw(), w as usize, h as usize))
}

/// Renders the dimmed backdrop and centered image lightbox modal.
pub fn render_image_viewer(
    ctx: &egui::Context,
    pal: &MoodlePalette,
    viewer: &mut ImageViewerState,
) -> Option<ImageViewerAction> {
    let mut action = None;

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        return Some(ImageViewerAction::Close);
    }

    let screen = ctx.screen_rect();

    // Dimmed click-to-dismiss backdrop
    egui::Area::new(egui::Id::new("moodle_image_lightbox_backdrop"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_black_alpha(178));
            if resp.clicked() {
                action = Some(ImageViewerAction::Close);
            }
        });

    let modal_w = (screen.width() - 80.0).clamp(420.0, 1060.0);
    let modal_h = (screen.height() - 72.0).clamp(320.0, 740.0);
    let modal_pos = egui::pos2(
        screen.center().x - modal_w * 0.5,
        screen.center().y - modal_h * 0.5,
    );

    egui::Area::new(egui::Id::new("moodle_image_lightbox_card"))
        .order(Order::Foreground)
        .fixed_pos(modal_pos)
        .show(ctx, |ui| {
            Frame::NONE
                .fill(pal.bg_card)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(12))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_black_alpha(90),
                })
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new(modal_w - 28.0, modal_h - 28.0));
                    ui.set_max_size(Vec2::new(modal_w - 28.0, modal_h - 28.0));

                    // Header bar
                    ui.horizontal(|ui| {
                        paint_icon(ui, Icon::Image, 16.0, MOODLE_ORANGE);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(truncate_ellipsis(&viewer.title, 48))
                                .size(14.0)
                                .strong()
                                .color(pal.text_primary),
                        );

                        if let ImageViewerContent::Ready { size, .. } = &viewer.content {
                            pill_badge(
                                ui,
                                &format!("{} × {}", size[0], size[1]),
                                pal.bg_subtle,
                                pal.text_muted,
                            );
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_only_button(ui, pal, Icon::Close, "Close (Esc)").clicked() {
                                action = Some(ImageViewerAction::Close);
                            }

                            if let ImagePreviewSource::RemoteUrl(url) = &viewer.source {
                                if secondary_icon_button(ui, pal, Icon::Download, "Save").clicked()
                                {
                                    action = Some(ImageViewerAction::DownloadRemote {
                                        url: url.clone(),
                                        filename: viewer.title.clone(),
                                    });
                                }
                            }

                            if matches!(viewer.content, ImageViewerContent::Ready { .. }) {
                                if ui.add(secondary_button("+", pal)).clicked() {
                                    let cur = viewer.zoom.unwrap_or(1.0);
                                    viewer.zoom = Some((cur * 1.25).min(4.0));
                                }
                                if ui.add(secondary_button("100%", pal)).clicked() {
                                    viewer.zoom = Some(1.0);
                                }
                                if ui.add(secondary_button("Fit", pal)).clicked() {
                                    viewer.zoom = None;
                                }
                                if ui.add(secondary_button("−", pal)).clicked() {
                                    let cur = viewer.zoom.unwrap_or(1.0);
                                    viewer.zoom = Some((cur / 1.25).max(0.25));
                                }
                            }
                        });
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);

                    let avail = ui.available_size();
                    let canvas_bg = if ui.visuals().dark_mode {
                        Color32::from_rgb(15, 18, 24)
                    } else {
                        Color32::from_rgb(241, 244, 248)
                    };

                    Frame::NONE
                        .fill(canvas_bg)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .corner_radius(CornerRadius::same(8))
                        .show(ui, |ui| {
                            ui.set_min_size(avail);
                            ui.set_max_size(avail);
                            match &viewer.content {
                                ImageViewerContent::Loading => {
                                    ui.centered_and_justified(|ui| {
                                        ui.vertical_centered(|ui| {
                                            ui.add_space(avail.y * 0.40);
                                            ui.spinner();
                                            ui.add_space(8.0);
                                            ui.label(
                                                RichText::new("Loading image preview...")
                                                    .size(13.0)
                                                    .color(pal.text_muted),
                                            );
                                        });
                                    });
                                }
                                ImageViewerContent::Error(err) => {
                                    ui.centered_and_justified(|ui| {
                                        ui.label(
                                            RichText::new(err)
                                                .size(13.0)
                                                .color(MOODLE_RED),
                                        );
                                    });
                                }
                                ImageViewerContent::Ready { texture, size } => {
                                    let nat = Vec2::new(size[0] as f32, size[1] as f32);
                                    let inner_pad = Vec2::splat(20.0);
                                    let fit_bounds = (avail - inner_pad).max(Vec2::splat(64.0));
                                    let display_size = match viewer.zoom {
                                        None => {
                                            let scale = (fit_bounds.x / nat.x)
                                                .min(fit_bounds.y / nat.y)
                                                .min(1.0);
                                            nat * scale
                                        }
                                        Some(z) => nat * z,
                                    };

                                    egui::ScrollArea::both()
                                        .id_salt(("image_viewer_scroll", viewer.request_id))
                                        .show(ui, |ui| {
                                            let pad_x =
                                                ((avail.x - display_size.x) * 0.5).max(10.0);
                                            let pad_y =
                                                ((avail.y - display_size.y) * 0.5).max(10.0);
                                            ui.add_space(pad_y);
                                            ui.horizontal(|ui| {
                                                ui.add_space(pad_x);
                                                ui.add(
                                                    egui::Image::from_texture((
                                                        texture.id(),
                                                        display_size,
                                                    ))
                                                    .corner_radius(CornerRadius::same(4)),
                                                );
                                                ui.add_space(pad_x);
                                            });
                                            ui.add_space(pad_y);
                                        });
                                }
                            }
                        });
                });
        });

    action
}
