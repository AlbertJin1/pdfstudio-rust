//! Photo Editing tab: crop, rotate, flip, resize, colour adjustments, text watermark and metadata-free export.

use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, CornerRadius, Frame, Margin, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use image::DynamicImage;

use super::app::{App, ToastKind};
use super::icons::Icon;
use super::jobs::Apply;
use super::theme::{self, pal};
use super::widgets::{self, Kind};
use crate::imaging::{PhotoFormat, PhotoSettings, WatermarkPosition};

const PREVIEW_MAX: u32 = 1400;

struct Photo {
    path: PathBuf,
    name: String,
    source: Arc<DynamicImage>,
    preview_src: DynamicImage,
    settings: PhotoSettings,
    gps: bool,
    thumb: Option<TextureHandle>,
    saved: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Aspect {
    Free,
    Original,
    Square,
    R4x3,
    R3x2,
    R16x9,
    R2x3,
    R9x16,
}

impl Aspect {
    const ALL: [(Aspect, &'static str); 8] = [
        (Aspect::Free, "Free"),
        (Aspect::Original, "Original"),
        (Aspect::Square, "1:1"),
        (Aspect::R4x3, "4:3"),
        (Aspect::R3x2, "3:2"),
        (Aspect::R16x9, "16:9"),
        (Aspect::R2x3, "2:3"),
        (Aspect::R9x16, "9:16"),
    ];
    fn ratio(self, w: f32, h: f32) -> Option<f32> {
        match self {
            Aspect::Free => None,
            Aspect::Original => Some(w / h),
            Aspect::Square => Some(1.0),
            Aspect::R4x3 => Some(4.0 / 3.0),
            Aspect::R3x2 => Some(1.5),
            Aspect::R16x9 => Some(16.0 / 9.0),
            Aspect::R2x3 => Some(2.0 / 3.0),
            Aspect::R9x16 => Some(9.0 / 16.0),
        }
    }
}

enum CropDrag {
    Move { start: egui::Pos2, crop0: [f32; 4] },
    Corner { corner: usize, crop0: [f32; 4] },
}

pub struct PhotoEditor {
    photos: Vec<Photo>,
    current: usize,
    preview: Option<(PhotoSettings, usize, TextureHandle)>,
    source_texture: Option<(usize, TextureHandle)>,
    crop_mode: bool,
    aspect: Aspect,
    crop_drag: Option<CropDrag>,
    errors: Vec<String>,
}

impl Default for PhotoEditor {
    fn default() -> Self {
        Self { photos: Vec::new(), current: 0, preview: None, source_texture: None, crop_mode: false, aspect: Aspect::Free, crop_drag: None, errors: Vec::new() }
    }
}

impl PhotoEditor {
    pub fn has_photos(&self) -> bool {
        !self.photos.is_empty()
    }

    pub fn add_paths(&mut self, paths: &[PathBuf]) {
        for path in paths {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let ext = crate::util::extension(&name);
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp" | "heic" | "heif" | "gif" | "tif" | "tiff") {
                continue;
            }
            match std::fs::read(path).map_err(|e| anyhow::anyhow!(e)).and_then(|b| crate::imaging::decode(&b, &name).map(|i| (b, i))) {
                Ok((bytes, image)) => {
                    let preview_src = image.thumbnail(PREVIEW_MAX, PREVIEW_MAX);
                    self.photos.push(Photo {
                        path: path.clone(),
                        name,
                        gps: crate::imaging::has_location(&bytes),
                        source: Arc::new(image),
                        preview_src,
                        settings: PhotoSettings::default(),
                        thumb: None,
                        saved: None,
                    });
                    self.current = self.photos.len() - 1;
                    self.preview = None;
                }
                Err(e) => self.errors.push(format!("{e}")),
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        for e in self.errors.drain(..) {
            app.notify(e, ToastKind::Error);
        }
        let ctx = ui.ctx().clone();
        self.list_panel(ui);
        if !self.photos.is_empty() {
            self.settings_panel(ui, app);
        }
        egui::CentralPanel::default().frame(Frame::new().fill(p.canvas).inner_margin(Margin::same(18))).show(ui, |ui| {
            if self.photos.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(560.0);
                    ui.add_space(40.0);
                    widgets::empty_state(
                        ui,
                        Icon::Crop,
                        "Photo Editing",
                        "Crop, rotate, flip and resize photos, adjust brightness, contrast and colour, add a text watermark, and export without hidden EXIF/GPS data. Originals are never changed.",
                    );
                    let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
                    if widgets::drop_zone(ui, Icon::Image, "Drop photos here", "or click to choose · JPG, PNG, WebP, BMP", 140.0, hovering).clicked() {
                        self.pick();
                    }
                });
                return;
            }
            self.canvas(ui, &ctx);
        });
    }

    fn pick(&mut self) {
        if let Some(files) = crate::ui::FileDialog::new().add_filter("Photos", &["jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff"]).pick_files() {
            self.add_paths(&files);
        }
    }

    fn list_panel(&mut self, ui: &mut Ui) {
        let p = pal();
        let ctx = ui.ctx().clone();
        egui::Panel::left("photo-list").exact_size(200.0).resizable(false).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::same(12))).show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::section_label(ui, &format!("Photos ({})", self.photos.len()));
                widgets::right_row(ui, |ui| {
                    if widgets::icon_button(ui, Icon::Plus, "Add photos", true).clicked() {
                        self.pick();
                    }
                });
            });
            let mut remove = None;
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (i, photo) in self.photos.iter_mut().enumerate() {
                    let texture = photo.thumb.get_or_insert_with(|| {
                        let t = photo.preview_src.thumbnail(320, 320).to_rgba8();
                        ctx.load_texture(
                            format!("photo-thumb-{i}-{}", photo.name),
                            egui::ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw()),
                            egui::TextureOptions::LINEAR,
                        )
                    });
                    let active = i == self.current;
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 128.0), Sense::click());
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(10),
                        if active { p.accent_soft } else { p.surface },
                        Stroke::new(if active { 1.5 } else { 1.0 }, if active { p.accent } else { p.border }),
                        StrokeKind::Inside,
                    );
                    let area = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 86.0));
                    let size = texture.size_vec2();
                    let k = (area.width() / size.x).min(area.height() / size.y);
                    ui.painter().image(texture.id(), Rect::from_center_size(area.center(), size * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    let name: String = photo.name.chars().take(22).collect();
                    ui.painter().text(pos2(rect.left() + 10.0, rect.bottom() - 26.0), egui::Align2::LEFT_TOP, name, theme::bold(11.5), p.text);
                    let status = if photo.saved.is_some() {
                        "Saved"
                    } else if !photo.settings.is_default() {
                        "Edited"
                    } else {
                        ""
                    };
                    if !status.is_empty() {
                        ui.painter().text(
                            pos2(rect.right() - 10.0, rect.bottom() - 26.0),
                            egui::Align2::RIGHT_TOP,
                            status,
                            theme::bold(10.5),
                            if status == "Saved" { p.success } else { p.accent_text },
                        );
                    }
                    if response.clicked() {
                        self.current = i;
                        self.crop_mode = false;
                    }
                    response.context_menu(|ui| {
                        if ui.button("Remove from list").clicked() {
                            remove = Some(i);
                            ui.close();
                        }
                    });
                    ui.add_space(6.0);
                }
            });
            if let Some(i) = remove {
                self.photos.remove(i);
                self.current = self.current.min(self.photos.len().saturating_sub(1));
                self.preview = None;
                self.source_texture = None;
            }
        });
    }

    fn settings_panel(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        let count = self.photos.len();
        egui::Panel::right("photo-settings").exact_size(300.0).resizable(false).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::same(14))).show(ui, |ui| {
            let current = self.current;
            let (name, gps) = (self.photos[current].name.clone(), self.photos[current].gps);
            let (sw, sh) = (self.photos[current].source.width() as f32, self.photos[current].source.height() as f32);
            let mut settings = self.photos[current].settings.clone();
            let s = &mut settings;
            let mut apply_all = false;
            let mut save_one = false;
            let mut save_all = false;
            ui.spacing_mut().slider_width = 112.0;
            egui::Panel::bottom("photo-actions").show_separator_line(true).frame(Frame::new().inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 0 })).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if widgets::secondary(ui, Icon::Undo, "Reset").clicked() {
                        *s = PhotoSettings::default();
                    }
                    if count > 1 && widgets::button_ex(ui, Some(Icon::Copy), "Apply to all", Kind::Secondary, true).on_hover_text("Copy these settings (except crop) to every photo").clicked() {
                        apply_all = true;
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if widgets::primary(ui, Icon::Save, "Save photo").clicked() {
                        save_one = true;
                    }
                    if count > 1 && widgets::button_ex(ui, Some(Icon::Download), &format!("Save all {count}"), Kind::Secondary, true).clicked() {
                        save_all = true;
                    }
                });
            });
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(272.0);
                widgets::title(ui, &name, 14.5);
                widgets::small(ui, format!("{} × {} px{}", sw as u32, sh as u32, if gps { " · contains GPS location (removed on export)" } else { "" }));
                ui.add_space(8.0);

                widgets::section_label(ui, "Crop & rotate");
                ui.horizontal(|ui| {
                    if widgets::icon_toggle(ui, Icon::Crop, "Crop", self.crop_mode).clicked() {
                        self.crop_mode = !self.crop_mode;
                        if self.crop_mode && s.crop.is_none() {
                            s.crop = Some([0.0, 0.0, 1.0, 1.0]);
                        }
                    }
                    if widgets::icon_button(ui, Icon::RotateCcw, "Rotate left", true).clicked() {
                        s.rotation = (s.rotation - 90).rem_euclid(360);
                    }
                    if widgets::icon_button(ui, Icon::RotateCw, "Rotate right", true).clicked() {
                        s.rotation = (s.rotation + 90).rem_euclid(360);
                    }
                    if widgets::icon_toggle(ui, Icon::FlipH, "Flip horizontally", s.flip_h).clicked() {
                        s.flip_h = !s.flip_h;
                    }
                    if widgets::icon_toggle(ui, Icon::FlipV, "Flip vertically", s.flip_v).clicked() {
                        s.flip_v = !s.flip_v;
                    }
                });
                if self.crop_mode {
                    ui.horizontal_wrapped(|ui| {
                        for (aspect, label) in Aspect::ALL {
                            if ui.selectable_label(self.aspect == aspect, label).clicked() {
                                self.aspect = aspect;
                                if let (Some(ratio), Some(crop)) = (aspect.ratio(sw, sh), s.crop.as_mut()) {
                                    *crop = fit_aspect(*crop, ratio, sw, sh);
                                }
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Reset crop").clicked() {
                            s.crop = Some([0.0, 0.0, 1.0, 1.0]);
                        }
                        if ui.button("Done").clicked() {
                            self.crop_mode = false;
                        }
                    });
                    widgets::small(ui, "Drag the frame or its corners on the photo.");
                }
                if let Some(c) = s.crop {
                    if !self.crop_mode && (c[2] < 0.999 || c[3] < 0.999) {
                        ui.horizontal(|ui| {
                            widgets::small(ui, format!("Cropped to {} × {} px", (c[2] * sw) as u32, (c[3] * sh) as u32));
                            if ui.small_button("Remove crop").clicked() {
                                s.crop = None;
                            }
                        });
                    }
                }

                ui.add_space(6.0);
                widgets::section_label(ui, "Resize");
                ui.horizontal(|ui| {
                    ui.label("Max width");
                    ui.add(egui::DragValue::new(&mut s.max_width).range(0..=16384).custom_formatter(|v, _| if v == 0.0 { "Original".into() } else { format!("{v:.0} px") }));
                });
                ui.horizontal(|ui| {
                    ui.label("Max height");
                    ui.add(egui::DragValue::new(&mut s.max_height).range(0..=16384).custom_formatter(|v, _| if v == 0.0 { "Original".into() } else { format!("{v:.0} px") }));
                });
                ui.horizontal_wrapped(|ui| {
                    for (label, w) in [("Original", 0u32), ("3840", 3840), ("1920", 1920), ("1280", 1280), ("800", 800)] {
                        if ui.small_button(label).clicked() {
                            s.max_width = w;
                            s.max_height = w;
                        }
                    }
                });

                ui.add_space(6.0);
                widgets::section_label(ui, "Adjust");
                slider(ui, "Brightness", &mut s.brightness, 10.0..=250.0, 100.0);
                slider(ui, "Contrast", &mut s.contrast, 10.0..=250.0, 100.0);
                slider(ui, "Saturation", &mut s.saturation, 0.0..=250.0, 100.0);
                slider(ui, "Blur", &mut s.blur, 0.0..=8.0, 0.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut s.grayscale, "Black & white");
                    ui.checkbox(&mut s.sepia, "Sepia");
                });

                ui.add_space(6.0);
                widgets::section_label(ui, "Watermark");
                widgets::text_input(ui, &mut s.watermark, "e.g. © Robinsons CDO", ui.available_width());
                if !s.watermark.trim().is_empty() {
                    let positions: Vec<(WatermarkPosition, String)> = WatermarkPosition::ALL.iter().map(|p| (*p, p.label().to_string())).collect();
                    widgets::select(ui, "wm-pos", &mut s.watermark_position, &positions, 200.0);
                    slider(ui, "Size", &mut s.watermark_size, 1.0..=15.0, 4.0);
                    slider(ui, "Opacity", &mut s.watermark_opacity, 5.0..=100.0, 70.0);
                    ui.horizontal(|ui| {
                        ui.label("Colour");
                        widgets::color_edit(ui, &mut s.watermark_color);
                    });
                }

                ui.add_space(6.0);
                widgets::section_label(ui, "Export");
                widgets::segmented(ui, &mut s.format, &[(PhotoFormat::Source, "Same"), (PhotoFormat::Jpg, "JPG"), (PhotoFormat::Png, "PNG"), (PhotoFormat::Webp, "WebP")]);
                if crate::imaging::photo_output(&name, s.format) == crate::imaging::OutFormat::Jpg {
                    slider_u8(ui, "Quality", &mut s.quality, 40..=100);
                }
                widgets::small(ui, "EXIF and GPS location data are never written to exported photos.");
            });
            self.photos[current].settings = settings.clone();
            if apply_all {
                for (i, other) in self.photos.iter_mut().enumerate() {
                    if i != current {
                        let crop = other.settings.crop;
                        other.settings = PhotoSettings { crop, ..settings.clone() };
                    }
                }
                app.notify("Settings applied to all photos.", ToastKind::Success);
            }
            if save_one {
                self.save_one(&ctx, app);
            }
            if save_all {
                self.save_all(&ctx, app);
            }
        });
    }

    fn canvas(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let p = pal();
        let index = self.current;
        let avail = ui.available_rect_before_wrap();
        if self.crop_mode {
            if self.source_texture.as_ref().map(|(i, _)| *i != index).unwrap_or(true) {
                let img = self.photos[index].preview_src.to_rgba8();
                self.source_texture = Some((
                    index,
                    ctx.load_texture("photo-source", egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()), egui::TextureOptions::LINEAR),
                ));
            }
            let texture = self.source_texture.as_ref().unwrap().1.clone();
            let size = texture.size_vec2();
            let k = ((avail.width() - 20.0) / size.x).min((avail.height() - 40.0) / size.y);
            let rect = Rect::from_center_size(avail.center(), size * k);
            let (_, response) = ui.allocate_exact_size(avail.size(), Sense::click_and_drag());
            ui.painter().image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let photo = &mut self.photos[index];
            let (sw, sh) = (photo.source.width() as f32, photo.source.height() as f32);
            let crop = photo.settings.crop.get_or_insert([0.0, 0.0, 1.0, 1.0]);
            let crop_rect = Rect::from_min_size(rect.min + vec2(crop[0] * rect.width(), crop[1] * rect.height()), vec2(crop[2] * rect.width(), crop[3] * rect.height()));
            // Dim outside.
            let dim = Color32::from_black_alpha(140);
            for r in [
                Rect::from_min_max(rect.min, pos2(rect.right(), crop_rect.top())),
                Rect::from_min_max(pos2(rect.left(), crop_rect.bottom()), rect.max),
                Rect::from_min_max(pos2(rect.left(), crop_rect.top()), pos2(crop_rect.left(), crop_rect.bottom())),
                Rect::from_min_max(pos2(crop_rect.right(), crop_rect.top()), pos2(rect.right(), crop_rect.bottom())),
            ] {
                ui.painter().rect_filled(r, CornerRadius::ZERO, dim);
            }
            ui.painter().rect_stroke(crop_rect, CornerRadius::ZERO, Stroke::new(2.0, Color32::WHITE), StrokeKind::Outside);
            for i in 1..3 {
                let x = crop_rect.left() + crop_rect.width() * i as f32 / 3.0;
                let y = crop_rect.top() + crop_rect.height() * i as f32 / 3.0;
                ui.painter().line_segment([pos2(x, crop_rect.top()), pos2(x, crop_rect.bottom())], Stroke::new(0.8, Color32::from_white_alpha(120)));
                ui.painter().line_segment([pos2(crop_rect.left(), y), pos2(crop_rect.right(), y)], Stroke::new(0.8, Color32::from_white_alpha(120)));
            }
            let corners = [crop_rect.left_top(), crop_rect.right_top(), crop_rect.right_bottom(), crop_rect.left_bottom()];
            for c in corners {
                ui.painter().rect_filled(Rect::from_center_size(c, Vec2::splat(12.0)), CornerRadius::same(2), Color32::WHITE);
            }
            let ratio = self.aspect.ratio(sw, sh);
            if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    if let Some(corner) = corners.iter().position(|c| c.distance(pos) < 14.0) {
                        self.crop_drag = Some(CropDrag::Corner { corner, crop0: *crop });
                    } else if crop_rect.contains(pos) {
                        self.crop_drag = Some(CropDrag::Move { start: pos, crop0: *crop });
                    }
                }
            }
            if response.dragged() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let nx = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                    let ny = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                    match &self.crop_drag {
                        Some(CropDrag::Move { start, crop0 }) => {
                            let dx = (pos.x - start.x) / rect.width();
                            let dy = (pos.y - start.y) / rect.height();
                            crop[0] = (crop0[0] + dx).clamp(0.0, 1.0 - crop0[2]);
                            crop[1] = (crop0[1] + dy).clamp(0.0, 1.0 - crop0[3]);
                        }
                        Some(CropDrag::Corner { corner, crop0 }) => {
                            let (mut x0, mut y0, mut x1, mut y1) = (crop0[0], crop0[1], crop0[0] + crop0[2], crop0[1] + crop0[3]);
                            match corner {
                                0 => {
                                    x0 = nx.min(x1 - 0.02);
                                    y0 = ny.min(y1 - 0.02);
                                }
                                1 => {
                                    x1 = nx.max(x0 + 0.02);
                                    y0 = ny.min(y1 - 0.02);
                                }
                                2 => {
                                    x1 = nx.max(x0 + 0.02);
                                    y1 = ny.max(y0 + 0.02);
                                }
                                _ => {
                                    x0 = nx.min(x1 - 0.02);
                                    y1 = ny.max(y0 + 0.02);
                                }
                            }
                            let mut next = [x0, y0, x1 - x0, y1 - y0];
                            if let Some(ratio) = ratio {
                                // Keep the requested aspect in pixels: w_px / h_px = ratio.
                                let h_norm = next[2] * sw / ratio / sh;
                                if matches!(corner, 0 | 1) {
                                    next[1] = (y1 - h_norm).max(0.0);
                                }
                                next[3] = h_norm.min(1.0 - next[1]);
                            }
                            *crop = next;
                        }
                        None => {}
                    }
                }
            }
            if response.drag_stopped() {
                self.crop_drag = None;
            }
            ui.painter().text(
                pos2(avail.center().x, avail.bottom() - 12.0),
                egui::Align2::CENTER_CENTER,
                format!("Crop: {} × {} px", (crop[2] * sw) as u32, (crop[3] * sh) as u32),
                theme::bold(12.0),
                p.text,
            );
            return;
        }
        // Rendered preview.
        let settings = self.photos[index].settings.clone();
        let fresh = self.preview.as_ref().map(|(s, i, _)| *s == settings && *i == index).unwrap_or(false);
        if !fresh {
            let photo = &self.photos[index];
            let k = photo.preview_src.width() as f32 / photo.source.width() as f32;
            let mut preview_settings = settings.clone();
            if preview_settings.max_width > 0 {
                preview_settings.max_width = ((preview_settings.max_width as f32) * k).max(1.0) as u32;
            }
            if preview_settings.max_height > 0 {
                preview_settings.max_height = ((preview_settings.max_height as f32) * k).max(1.0) as u32;
            }
            let img = crate::imaging::render_photo(&photo.preview_src, &preview_settings, 1.0);
            self.preview = Some((
                settings.clone(),
                index,
                ctx.load_texture("photo-preview", egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()), egui::TextureOptions::LINEAR),
            ));
        }
        let texture = self.preview.as_ref().unwrap().2.clone();
        let size = texture.size_vec2();
        let k = ((avail.width() - 20.0) / size.x).min((avail.height() - 40.0) / size.y).min(3.0);
        let rect = Rect::from_center_size(avail.center() - vec2(0.0, 10.0), size * k);
        // Checkerboard behind transparent PNGs.
        ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_gray(235));
        ui.painter().image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let photo = &self.photos[index];
        let out = output_size(photo, &settings);
        ui.painter().text(
            pos2(avail.center().x, avail.bottom() - 12.0),
            egui::Align2::CENTER_CENTER,
            format!("Output {} × {} px · {}", out.0, out.1, crate::imaging::photo_output(&photo.name, settings.format).label()),
            theme::bold(12.0),
            p.text,
        );
    }

    fn save_one(&mut self, ctx: &egui::Context, app: &mut App) {
        let photo = &self.photos[self.current];
        let format = crate::imaging::photo_output(&photo.name, photo.settings.format);
        let name = format!("{}-edited.{}", crate::util::clean_stem(&crate::util::file_stem(&photo.name), "photo"), format.ext());
        let dir = photo.path.parent().map(|d| d.to_path_buf()).unwrap_or_else(crate::paths::documents_dir);
        let Some(target) = crate::ui::FileDialog::new().set_directory(dir).set_file_name(&name).add_filter(format.label(), &[format.ext()]).save_file() else { return };
        let target = if target.extension().is_none() { target.with_extension(format.ext()) } else { target };
        if target == photo.path {
            app.notify("Choose a new file name — the original photo is never overwritten.", ToastKind::Info);
            return;
        }
        let source = photo.source.clone();
        let settings = photo.settings.clone();
        let index = self.current;
        app.spawn(ctx, "Saving photo", move |progress| {
            progress.set("Applying edits at full resolution");
            let rendered = crate::imaging::render_photo(&source, &settings, 1.0);
            let bytes = crate::imaging::encode(&DynamicImage::ImageRgba8(rendered), format, settings.quality)?;
            std::fs::write(&target, &bytes)?;
            Ok(Box::new(move |app: &mut App| {
                if let Some(editor) = app.photo.as_mut() {
                    if let Some(photo) = editor.photos.get_mut(index) {
                        photo.saved = Some(target.clone());
                    }
                }
                app.history.add("Photo edit", &target);
                app.notify_saved(format!("Saved {} ({}).", target.display(), crate::util::format_bytes(bytes.len() as u64)), target.clone());
            }) as Apply)
        });
    }

    fn save_all(&mut self, ctx: &egui::Context, app: &mut App) {
        let dir = self.photos[0].path.parent().map(|d| d.to_path_buf()).unwrap_or_else(crate::paths::documents_dir);
        let Some(folder) = crate::ui::FileDialog::new().set_title("Choose where to save the edited photos").set_directory(dir).pick_folder() else { return };
        let jobs: Vec<(usize, String, Arc<DynamicImage>, PhotoSettings)> = self.photos.iter().enumerate().map(|(i, p)| (i, p.name.clone(), p.source.clone(), p.settings.clone())).collect();
        app.spawn(ctx, "Saving photos", move |progress| {
            let mut saved = Vec::new();
            for (n, (index, name, source, settings)) in jobs.iter().enumerate() {
                progress.step(format!("Saving {name}"), n, jobs.len());
                let format = crate::imaging::photo_output(name, settings.format);
                let rendered = crate::imaging::render_photo(source, settings, 1.0);
                let bytes = crate::imaging::encode(&DynamicImage::ImageRgba8(rendered), format, settings.quality)?;
                let target = crate::util::unique_path(&folder, &format!("{}-edited.{}", crate::util::clean_stem(&crate::util::file_stem(name), "photo"), format.ext()));
                std::fs::write(&target, &bytes)?;
                saved.push((*index, target));
            }
            Ok(Box::new(move |app: &mut App| {
                let n = saved.len();
                if let Some(editor) = app.photo.as_mut() {
                    for (index, target) in &saved {
                        if let Some(photo) = editor.photos.get_mut(*index) {
                            photo.saved = Some(target.clone());
                        }
                    }
                }
                if let Some((_, first)) = saved.first() {
                    app.history.add("Photo edit", first);
                }
                app.notify_saved(format!("Saved {n} photos to {}.", folder.display()), folder.clone());
            }) as Apply)
        });
    }
}

fn output_size(photo: &Photo, s: &PhotoSettings) -> (u32, u32) {
    let (mut w, mut h) = (photo.source.width() as f32, photo.source.height() as f32);
    if let Some(c) = s.crop {
        w *= c[2];
        h *= c[3];
    }
    if s.rotation % 180 != 0 {
        std::mem::swap(&mut w, &mut h);
    }
    let mut k = 1.0f32;
    if s.max_width > 0 {
        k = k.min(s.max_width as f32 / w);
    }
    if s.max_height > 0 {
        k = k.min(s.max_height as f32 / h);
    }
    ((w * k).round().max(1.0) as u32, (h * k).round().max(1.0) as u32)
}

fn fit_aspect(crop: [f32; 4], ratio: f32, sw: f32, sh: f32) -> [f32; 4] {
    // Largest rectangle with the ratio inside the current crop, centred.
    let (cw, ch) = (crop[2] * sw, crop[3] * sh);
    let (w, h) = if cw / ch > ratio { (ch * ratio, ch) } else { (cw, cw / ratio) };
    let x = crop[0] + (crop[2] - w / sw) / 2.0;
    let y = crop[1] + (crop[3] - h / sh) / 2.0;
    [x, y, w / sw, h / sh]
}

fn slider(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, default: f32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(70.0, 18.0), Sense::hover());
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(12.5), pal().text);
        ui.add(egui::Slider::new(value, range).show_value(true).max_decimals(1));
        if (*value - default).abs() > 0.01 && ui.small_button("↺").on_hover_text("Reset").clicked() {
            *value = default;
        }
    });
}

fn slider_u8(ui: &mut Ui, label: &str, value: &mut u8, range: std::ops::RangeInclusive<u8>) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(70.0, 18.0), Sense::hover());
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(12.5), pal().text);
        ui.add(egui::Slider::new(value, range));
    });
}
