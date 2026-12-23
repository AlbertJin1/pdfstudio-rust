//! Signature dialog: draw, type or upload a signature, and reuse saved ones.

use std::path::PathBuf;
use std::sync::Arc;

use ab_glyph::{Font, PxScale, ScaleFont};
use egui::{Color32, CornerRadius, Frame, Id, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Vec2, pos2, vec2};
use image::{Rgba, RgbaImage};

use super::icons::Icon;
use super::theme::{self, pal};
use super::widgets::{self, Kind};
use crate::pdf::edit::EmbeddedImage;

pub enum Outcome {
    Open,
    Cancel,
    Chosen(Arc<EmbeddedImage>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Saved,
    Draw,
    Type,
    Upload,
}

struct Saved {
    path: PathBuf,
    image: Arc<EmbeddedImage>,
    texture: Option<TextureHandle>,
}

pub struct SignatureDialog {
    tab: Tab,
    strokes: Vec<Vec<Pos2>>,
    typed: String,
    color: [u8; 3],
    uploaded: Option<RgbaImage>,
    upload_texture: Option<TextureHandle>,
    saved: Vec<Saved>,
    remember: bool,
    error: String,
    script_font: Option<ab_glyph::FontVec>,
}

fn folder() -> PathBuf {
    crate::paths::data_dir().join("signatures")
}

/// A handwriting-style font when Windows has one.
pub fn script_font() -> Option<ab_glyph::FontVec> {
    let fonts = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("Fonts");
    ["segoesc.ttf", "LHANDW.TTF", "BRUSHSCI.TTF", "Inkfree.ttf"].iter().find_map(|f| std::fs::read(fonts.join(f)).ok()).and_then(|b| ab_glyph::FontVec::try_from_vec(b).ok())
}

impl SignatureDialog {
    pub fn new() -> Self {
        let mut saved = Vec::new();
        if let Ok(entries) = std::fs::read_dir(folder()) {
            let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "png").unwrap_or(false)).collect();
            paths.sort();
            for path in paths {
                if let Ok(image) = std::fs::read(&path).map_err(|e| anyhow::anyhow!(e)).and_then(EmbeddedImage::from_bytes) {
                    saved.push(Saved { path, image, texture: None });
                }
            }
        }
        Self {
            tab: if saved.is_empty() { Tab::Draw } else { Tab::Saved },
            strokes: Vec::new(),
            typed: String::new(),
            color: [0x1a, 0x23, 0x7e],
            uploaded: None,
            upload_texture: None,
            saved,
            remember: true,
            error: String::new(),
            script_font: script_font(),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Outcome {
        let p = pal();
        let mut outcome = Outcome::Open;
        let frame = Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(22));
        let id = Id::unique("signature-dialog");
        let response = egui::Modal::new(id).area(super::modals::modal_area(ctx, id)).frame(frame).backdrop_color(super::modals::backdrop(ctx, id, if p.dark { 150 } else { 90 })).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                widgets::title(ui, "Signature", 19.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::Close, "Close", true).clicked() {
                        outcome = Outcome::Cancel;
                    }
                });
            });
            ui.add_space(6.0);
            let mut tabs = vec![(Tab::Draw, "Draw"), (Tab::Type, "Type"), (Tab::Upload, "Upload")];
            if !self.saved.is_empty() {
                tabs.insert(0, (Tab::Saved, "Saved"));
            }
            widgets::segmented(ui, &mut self.tab, &tabs);
            ui.add_space(8.0);
            match self.tab {
                Tab::Saved => {
                    let mut chosen = None;
                    let mut delete = None;
                    ui.horizontal_wrapped(|ui| {
                        for (i, s) in self.saved.iter_mut().enumerate() {
                            let texture = s.texture.get_or_insert_with(|| {
                                let img = image::load_from_memory(&s.image.bytes).map(|i| i.to_rgba8()).unwrap_or_default();
                                ctx.load_texture(
                                    format!("sig-{i}"),
                                    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()),
                                    egui::TextureOptions::LINEAR,
                                )
                            });
                            Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                ui.vertical(|ui| {
                                    let size = texture.size_vec2();
                                    let k = (160.0 / size.x).min(60.0 / size.y);
                                    if ui.add(egui::Image::new(&*texture).fit_to_exact_size(size * k).sense(Sense::click())).on_hover_text("Use this signature").clicked() {
                                        chosen = Some(s.image.clone());
                                    }
                                    if widgets::icon_button_sized(ui, Icon::Trash, "Delete this signature", true, false, 26.0).clicked() {
                                        delete = Some(i);
                                    }
                                });
                            });
                        }
                    });
                    if let Some(image) = chosen {
                        outcome = Outcome::Chosen(image);
                    }
                    if let Some(i) = delete {
                        let _ = std::fs::remove_file(&self.saved[i].path);
                        self.saved.remove(i);
                        if self.saved.is_empty() {
                            self.tab = Tab::Draw;
                        }
                    }
                }
                Tab::Draw => {
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 180.0), Sense::drag());
                    ui.painter().rect(rect, CornerRadius::same(10), Color32::WHITE, Stroke::new(1.0, p.border), StrokeKind::Inside);
                    ui.painter().line_segment([pos2(rect.left() + 30.0, rect.bottom() - 40.0), pos2(rect.right() - 30.0, rect.bottom() - 40.0)], Stroke::new(1.0, Color32::from_gray(210)));
                    if response.drag_started() {
                        self.strokes.push(Vec::new());
                    }
                    if response.dragged() {
                        if let (Some(pos), Some(stroke)) = (response.interact_pointer_pos(), self.strokes.last_mut()) {
                            if rect.contains(pos) {
                                stroke.push(pos - rect.min.to_vec2());
                            }
                        }
                    }
                    let color = Color32::from_rgb(self.color[0], self.color[1], self.color[2]);
                    for stroke in &self.strokes {
                        let pts: Vec<Pos2> = stroke.iter().map(|p| *p + rect.min.to_vec2()).collect();
                        ui.painter().add(egui::Shape::line(pts, Stroke::new(2.6, color)));
                    }
                    if self.strokes.is_empty() {
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Sign here with your mouse, pen or finger", egui::FontId::proportional(14.0), Color32::from_gray(160));
                    }
                    ui.horizontal(|ui| {
                        if widgets::button_ex(ui, Some(Icon::Eraser), "Clear", Kind::Secondary, !self.strokes.is_empty()).clicked() {
                            self.strokes.clear();
                        }
                        color_choices(ui, &mut self.color);
                    });
                }
                Tab::Type => {
                    widgets::text_input(ui, &mut self.typed, "Type your name", ui.available_width());
                    ui.add_space(6.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
                    ui.painter().rect(rect, CornerRadius::same(10), Color32::WHITE, Stroke::new(1.0, p.border), StrokeKind::Inside);
                    if !self.typed.trim().is_empty() {
                        let preview = self.render_typed();
                        let texture = ctx.load_texture(
                            "sig-typed",
                            egui::ColorImage::from_rgba_unmultiplied([preview.width() as usize, preview.height() as usize], preview.as_raw()),
                            egui::TextureOptions::LINEAR,
                        );
                        let size = texture.size_vec2();
                        let k = ((rect.width() - 20.0) / size.x).min((rect.height() - 20.0) / size.y).min(1.0);
                        ui.painter().image(texture.id(), Rect::from_center_size(rect.center(), size * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    color_choices(ui, &mut self.color);
                }
                Tab::Upload => {
                    if widgets::drop_zone(ui, Icon::Image, "Choose a picture of your signature", "PNG or JPG · a white background is made transparent", 110.0, false).clicked() {
                        if let Some(path) = crate::ui::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"]).pick_file() {
                            match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| image::load_from_memory(&b).map_err(|e| e.to_string())) {
                                Ok(img) => {
                                    let cleaned = trim(knock_out_white(img.thumbnail(1400, 1400).to_rgba8()));
                                    self.upload_texture = Some(ctx.load_texture(
                                        "sig-upload",
                                        egui::ColorImage::from_rgba_unmultiplied([cleaned.width() as usize, cleaned.height() as usize], cleaned.as_raw()),
                                        egui::TextureOptions::LINEAR,
                                    ));
                                    self.uploaded = Some(cleaned);
                                    self.error.clear();
                                }
                                Err(e) => self.error = e,
                            }
                        }
                    }
                    if let Some(t) = &self.upload_texture {
                        let size = t.size_vec2();
                        let k = (400.0 / size.x).min(120.0 / size.y).min(1.0);
                        ui.add(egui::Image::new(t).fit_to_exact_size(size * k));
                    }
                }
            }
            if !self.error.is_empty() {
                ui.label(RichText::new(&self.error).color(p.danger));
            }
            if self.tab != Tab::Saved {
                ui.add_space(4.0);
                widgets::check_row(ui, &mut self.remember, "Save for next time", "Stored only on this computer.");
                widgets::footer(ui, |ui| {
                    let ready = match self.tab {
                        Tab::Draw => self.strokes.iter().any(|s| s.len() > 1),
                        Tab::Type => !self.typed.trim().is_empty(),
                        Tab::Upload => self.uploaded.is_some(),
                        Tab::Saved => false,
                    };
                    if widgets::button_ex(ui, Some(Icon::Check), "Use signature", Kind::Primary, ready).clicked() {
                        let image = match self.tab {
                            Tab::Draw => self.render_drawn(),
                            Tab::Type => self.render_typed(),
                            _ => self.uploaded.clone().unwrap_or_default(),
                        };
                        let embedded = EmbeddedImage::from_rgba(&image);
                        if self.remember {
                            let _ = std::fs::create_dir_all(folder());
                            let _ = std::fs::write(folder().join(format!("signature-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S"))), &embedded.bytes);
                        }
                        outcome = Outcome::Chosen(embedded);
                    }
                    if widgets::plain(ui, "Cancel").clicked() {
                        outcome = Outcome::Cancel;
                    }
                });
            }
        });
        super::modals::remember_height(ctx, id, &response.response);
        if super::modals::dismissed(ctx, id, &response) && matches!(outcome, Outcome::Open) {
            outcome = Outcome::Cancel;
        }
        outcome
    }

    fn render_drawn(&self) -> RgbaImage {
        let scale = 3.0;
        let w = 560.0 * scale;
        let h = 180.0 * scale;
        let mut img = RgbaImage::from_pixel(w as u32, h as u32, Rgba([0, 0, 0, 0]));
        let color = Rgba([self.color[0], self.color[1], self.color[2], 255]);
        let radius = 1.35 * scale;
        for stroke in &self.strokes {
            for pair in stroke.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let steps = ((b - a).length() * scale / 0.8).ceil().max(1.0) as usize;
                for s in 0..=steps {
                    let t = s as f32 / steps as f32;
                    let c = a + (b - a) * t;
                    stamp(&mut img, c.x * scale, c.y * scale, radius, color);
                }
            }
        }
        trim(img)
    }

    fn render_typed(&self) -> RgbaImage {
        let text = self.typed.trim();
        let size = 110.0;
        let color = [self.color[0], self.color[1], self.color[2]];
        match &self.script_font {
            Some(font) => rasterize(font, text, size, color),
            None => rasterize(crate::fonts::font_ref(false, false, true), text, size, color),
        }
    }
}

fn color_choices(ui: &mut egui::Ui, color: &mut [u8; 3]) {
    ui.horizontal(|ui| {
        ui.label("Ink");
        for c in [[0x1a, 0x23, 0x7e], [0x10, 0x10, 0x10], [0x0b, 0x5c, 0xc4]] {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
            ui.painter().circle(rect.center(), 8.0, Color32::from_rgb(c[0], c[1], c[2]), Stroke::new(if *color == c { 2.5 } else { 1.0 }, pal().accent));
            if response.clicked() {
                *color = c;
            }
        }
    });
    let _ = theme::BOLD;
}

fn stamp(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: Rgba<u8>) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let ri = r.ceil() as i32 + 1;
    for y in (cy as i32 - ri)..=(cy as i32 + ri) {
        for x in (cx as i32 - ri)..=(cx as i32 + ri) {
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let a = (r + 0.5 - d).clamp(0.0, 1.0);
            if a > 0.0 {
                let p = img.get_pixel_mut(x as u32, y as u32);
                let alpha = (p[3] as f32 / 255.0).max(a);
                *p = Rgba([color[0], color[1], color[2], (alpha * 255.0) as u8]);
            }
        }
    }
}

fn rasterize<F: Font>(font: &F, text: &str, size: f32, color: [u8; 3]) -> RgbaImage {
    let scaled = font.as_scaled(PxScale::from(size));
    let width: f32 = text.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum::<f32>() + size;
    let height = (scaled.ascent() - scaled.descent()) + size * 0.4;
    let mut img = RgbaImage::from_pixel(width.ceil() as u32, height.ceil() as u32, Rgba([0, 0, 0, 0]));
    let mut caret = size * 0.3;
    let baseline = scaled.ascent() + size * 0.2;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        let glyph = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(caret, baseline));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let b = outlined.px_bounds();
            outlined.draw(|x, y, c| {
                let px = b.min.x as i32 + x as i32;
                let py = b.min.y as i32 + y as i32;
                if px >= 0 && py >= 0 && (px as u32) < img.width() && (py as u32) < img.height() {
                    let p = img.get_pixel_mut(px as u32, py as u32);
                    let a = (p[3] as f32 / 255.0).max(c);
                    *p = Rgba([color[0], color[1], color[2], (a * 255.0) as u8]);
                }
            });
        }
        caret += scaled.h_advance(id);
    }
    trim(img)
}

fn knock_out_white(mut img: RgbaImage) -> RgbaImage {
    for p in img.pixels_mut() {
        let lum = (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) / 255.0;
        // Smooth ramp: near-white becomes transparent, ink stays opaque.
        let alpha = ((0.92 - lum) / 0.25).clamp(0.0, 1.0);
        p[3] = (p[3] as f32 * alpha) as u8;
    }
    img
}

/// Crops to the visible content with a small margin.
fn trim(img: RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] > 8 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 < x0 || y1 < y0 {
        return img;
    }
    let m = 6;
    let (x0, y0) = (x0.saturating_sub(m), y0.saturating_sub(m));
    let (x1, y1) = ((x1 + m).min(w - 1), (y1 + m).min(h - 1));
    image::imageops::crop_imm(&img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
}
