//! Photo Editing tab: crop, rotate, flip, resize, colour adjustments, text watermark and metadata-free export.

use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use image::DynamicImage;

use super::app::{App, ToastKind};
use super::anim;
use super::dock::{self, Dock, Part, Side};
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
    undo: Vec<PhotoSettings>,
    redo: Vec<PhotoSettings>,
    /// The settings the history already knows about.
    known: PhotoSettings,
}

impl Photo {
    fn read(path: PathBuf) -> Result<Photo, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let bytes = std::fs::read(&path).map_err(|e| format!("{name}: {e}"))?;
        let image = crate::imaging::decode(&bytes, &name).map_err(|e| e.to_string())?;
        Ok(Photo {
            path,
            name,
            gps: crate::imaging::has_location(&bytes),
            preview_src: image.thumbnail(PREVIEW_MAX, PREVIEW_MAX),
            source: Arc::new(image),
            settings: PhotoSettings::default(),
            thumb: None,
            saved: None,
            undo: Vec::new(),
            redo: Vec::new(),
            known: PhotoSettings::default(),
        })
    }

    /// Adds a finished change to the history; while the mouse is down it is still being made.
    fn remember(&mut self, busy: bool) {
        let whole = |s: &PhotoSettings| PhotoSettings { crop: s.crop.filter(|c| *c != [0.0, 0.0, 1.0, 1.0]), ..s.clone() };
        if busy || whole(&self.settings) == whole(&self.known) {
            return;
        }
        self.undo.push(std::mem::replace(&mut self.known, self.settings.clone()));
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.saved = None;
    }

    fn step(&mut self, back: bool) {
        self.remember(false);
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(settings) = from.pop() {
            to.push(std::mem::replace(&mut self.settings, settings));
            self.known = self.settings.clone();
            self.saved = None;
        }
    }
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
    /// Showing the photo as it was, for comparison.
    comparing: bool,
    aspect: Aspect,
    crop_drag: Option<CropDrag>,
    errors: Vec<String>,
    /// Photos being read in the background, and how many are still to come.
    loading: Option<(std::sync::mpsc::Receiver<Result<Photo, String>>, usize)>,
}

impl Default for PhotoEditor {
    fn default() -> Self {
        Self { photos: Vec::new(), current: 0, preview: None, source_texture: None, crop_mode: false, comparing: false, aspect: Aspect::Free, crop_drag: None, errors: Vec::new(), loading: None }
    }
}

impl PhotoEditor {
    pub fn has_photos(&self) -> bool {
        !self.photos.is_empty()
    }

    pub fn add_paths(&mut self, paths: &[PathBuf]) {
        let usable = |p: &&PathBuf| matches!(crate::util::extension(&p.to_string_lossy()).as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp" | "heic" | "heif" | "gif" | "tif" | "tiff");
        let paths: Vec<PathBuf> = paths.iter().filter(usable).cloned().collect();
        if paths.is_empty() {
            return;
        }
        let count = paths.len();
        let (send, receive) = std::sync::mpsc::channel();
        let earlier = self.loading.take();
        let total = count + earlier.as_ref().map(|l| l.1).unwrap_or(0);
        std::thread::spawn(move || {
            // Photos that were already on their way come first.
            if let Some((rest, _)) = earlier {
                for photo in rest {
                    let _ = send.send(photo);
                }
            }
            for path in paths {
                if send.send(Photo::read(path)).is_err() {
                    return;
                }
            }
        });
        self.loading = Some((receive, total));
    }

    /// Takes in photos that have been read.
    fn poll(&mut self, ctx: &egui::Context) {
        let Some((receive, left)) = &mut self.loading else { return };
        while let Ok(result) = receive.try_recv() {
            *left = left.saturating_sub(1);
            match result {
                Ok(photo) => {
                    self.photos.push(photo);
                    self.current = self.photos.len() - 1;
                    self.crop_mode = false;
                    self.preview = None;
                }
                Err(e) => self.errors.push(e),
            }
        }
        if *left == 0 {
            self.loading = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        for e in self.errors.drain(..) {
            app.notify(e, ToastKind::Error);
        }
        if self.photos.is_empty() {
            egui::CentralPanel::default().frame(Frame::new().fill(p.canvas).inner_margin(Margin::same(18))).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(560.0);
                    ui.add_space(40.0);
                    widgets::empty_state(
                        ui,
                        Icon::Crop,
                        "Photo Editing",
                        "Crop, rotate, flip and resize photos, adjust brightness, contrast and colour, add a text watermark, and export without hidden EXIF/GPS data. Originals are never changed.",
                    );
                    if self.loading.is_some() {
                        ui.spinner();
                        return;
                    }
                    let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
                    if widgets::drop_zone(ui, Icon::Image, "Drop photos here", "or click to choose · JPG, PNG, WebP, BMP", 140.0, hovering).clicked() {
                        self.pick();
                    }
                });
            });
            return;
        }
        if app.modal.is_none() {
            self.keyboard(&ctx, app);
        }
        self.list_panel(ui, app);
        self.settings_panel(ui, app);
        self.toolbar(ui, app);
        egui::CentralPanel::default().frame(Frame::new().fill(p.canvas).inner_margin(Margin::same(18))).show(ui, |ui| self.canvas(ui, &ctx));
        let photo = &mut self.photos[self.current];
        if !self.crop_mode && photo.settings.crop == Some([0.0, 0.0, 1.0, 1.0]) {
            photo.settings.crop = None;
        }
        photo.remember(ctx.input(|i| i.pointer.any_down()));
    }

    fn keyboard(&mut self, ctx: &egui::Context, app: &mut App) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let pressed = |key: egui::Key, mods: egui::Modifiers| ctx.input_mut(|i| i.consume_key(mods, key));
        use egui::{Key, Modifiers};
        if pressed(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT) || pressed(Key::Y, Modifiers::COMMAND) {
            self.photos[self.current].step(false);
        }
        if pressed(Key::Z, Modifiers::COMMAND) {
            self.photos[self.current].step(true);
        }
        if pressed(Key::S, Modifiers::COMMAND) {
            self.save_one(ctx, app);
        }
        if pressed(Key::Escape, Modifiers::NONE) || pressed(Key::Enter, Modifiers::NONE) {
            self.crop_mode = false;
        }
        for (key, back) in [(Key::PageUp, true), (Key::PageDown, false)] {
            if pressed(key, Modifiers::NONE) {
                self.show_photo(if back { self.current.saturating_sub(1) } else { (self.current + 1).min(self.photos.len() - 1) });
            }
        }
    }

    fn show_photo(&mut self, i: usize) {
        if i != self.current {
            self.current = i;
            self.crop_mode = false;
        }
    }

    fn pick(&mut self) {
        if let Some(files) = crate::ui::FileDialog::new().add_filter("Photos", &["jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff"]).pick_files() {
            self.add_paths(&files);
        }
    }

    fn list_panel(&mut self, ui: &mut Ui, app: &mut App) {
        let dock = Dock { id: "photo-list", side: Side::Left, title: format!("Photos ({})", self.photos.len()), icon: Icon::Image, default: 210.0, min: 160.0, max: 460.0 };
        let was = dock.state(&app.prefs);
        let state = dock.show(ui, was, |ui, part| match part {
            Part::Actions => {
                if widgets::icon_button_sized(ui, Icon::Plus, "Add photos", true, false, 28.0).clicked() {
                    self.pick();
                }
            }
            Part::Body => self.photo_list(ui),
        });
        dock.keep(state, app);
    }

    fn photo_list(&mut self, ui: &mut Ui) {
        let p = pal();
        let ctx = ui.ctx().clone();
        let mut remove = None;
        let mut open = None;
        dock::scroll(ui, "photo-list-scroll", |ui| {
            // Wide panels show several photos side by side.
            const GAP: f32 = 8.0;
            let columns = (ui.available_width() / 180.0).floor().max(1.0);
            let width = ((ui.available_width() - GAP * (columns - 1.0)) / columns).floor();
            let height = (width * 0.62).round() + 34.0;
            let rows = (self.photos.len() as f32 / columns).ceil();
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows * (height + GAP)), Sense::hover());
            for (i, photo) in self.photos.iter_mut().enumerate() {
                let (column, row) = (i % columns as usize, i / columns as usize);
                let rect = Rect::from_min_size(area.min + vec2(column as f32 * (width + GAP), row as f32 * (height + GAP)), vec2(width, height));
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let texture = photo.thumb.get_or_insert_with(|| {
                    let t = photo.preview_src.thumbnail(320, 320).to_rgba8();
                    ctx.load_texture(
                        format!("photo-thumb-{i}-{}", photo.name),
                        egui::ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw()),
                        egui::TextureOptions::LINEAR,
                    )
                });
                let response = ui.interact(rect, ui.scope_id().with(("photo", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let hovered = response.contains_pointer();
                let t = anim::toggle(&ctx, response.id, hovered);
                let on = anim::toggle(&ctx, response.id.with("on"), i == self.current);
                let edge = theme::mix(theme::mix(p.border, p.accent_text, 0.5 * t), p.accent, on);
                ui.painter().rect(rect, CornerRadius::same(10), theme::mix(p.surface, p.accent_soft, on), Stroke::new(1.0 + 0.5 * on, edge), StrokeKind::Inside);
                let area = Rect::from_min_max(rect.min + vec2(7.0, 7.0), rect.max - vec2(7.0, 30.0));
                let size = texture.size_vec2();
                let k = (area.width() / size.x).min(area.height() / size.y);
                ui.painter().image(texture.id(), Rect::from_center_size(area.center(), size * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                let status = if photo.saved.is_some() {
                    Some(("Saved", p.success))
                } else if !photo.settings.is_default() {
                    Some(("Edited", p.accent_text))
                } else {
                    None
                };
                let line = rect.bottom() - 16.0;
                let mut room = width - 20.0;
                if let Some((status, ink)) = status {
                    let r = ui.painter().text(pos2(rect.right() - 10.0, line), egui::Align2::RIGHT_CENTER, status, theme::bold(10.5), ink);
                    room -= r.width() + 6.0;
                }
                let name = widgets::elided(ui, &photo.name, theme::bold(11.5), p.text, room);
                ui.painter().galley(pos2(rect.left() + 10.0, line - name.size().y / 2.0), name, p.text);
                let mut on_cross = false;
                if hovered {
                    let mut spot = ui.new_child(egui::UiBuilder::new().id_salt(("remove", i)).max_rect(Rect::from_min_size(pos2(rect.right() - 30.0, rect.top() + 6.0), vec2(24.0, 24.0))));
                    spot.painter().rect_filled(spot.max_rect(), CornerRadius::same(7), p.surface);
                    if widgets::icon_button_sized(&mut spot, Icon::Close, "Remove from the list (the file stays)", true, false, 24.0).clicked() {
                        remove = Some(i);
                        on_cross = true;
                    }
                }
                if response.clicked() && !on_cross {
                    open = Some(i);
                }
                response.on_hover_text(&photo.name).context_menu(|ui| {
                    widgets::menu_setup(ui, 180.0);
                    if widgets::command(ui, Icon::Close, "Remove from list", "", true) {
                        remove = Some(i);
                    }
                });
            }
        });
        if let Some(i) = open {
            self.show_photo(i);
        }
        if let Some(i) = remove {
            self.photos.remove(i);
            if i < self.current {
                self.current -= 1;
            }
            self.current = self.current.min(self.photos.len().saturating_sub(1));
            self.crop_mode = false;
            self.preview = None;
            self.source_texture = None;
        }
    }

    /// Bar above the photo with the tools that are used most.
    fn toolbar(&mut self, ui: &mut Ui, app: &mut App) {
        let Some(photo) = self.photos.get(self.current) else { return };
        let p = pal();
        let ctx = ui.ctx().clone();
        let (can_undo, can_redo) = (!photo.undo.is_empty(), !photo.redo.is_empty());
        let (name, edited) = (photo.name.clone(), !photo.settings.is_default());
        egui::Panel::top("photo-toolbar").exact_size(44.0).show_separator_line(false).frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(12, 0))).show(ui, |ui| {
            let rect = ui.max_rect().expand2(vec2(12.0, 0.0));
            ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if widgets::icon_button(ui, Icon::Undo, "Undo (Ctrl+Z)", can_undo).clicked() {
                    self.photos[self.current].step(true);
                }
                if widgets::icon_button(ui, Icon::Redo, "Redo (Ctrl+Y)", can_redo).clicked() {
                    self.photos[self.current].step(false);
                }
                ui.separator();
                if widgets::icon_toggle(ui, Icon::Crop, "Crop", self.crop_mode).clicked() {
                    self.toggle_crop();
                }
                self.turn_buttons(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::button_ex(ui, Some(Icon::Save), if rect.width() < 560.0 { "Save" } else { "Save photo" }, Kind::Primary, true).on_hover_text("Ctrl+S · saves a new file and leaves the original unchanged").clicked() {
                        self.save_one(&ctx, app);
                    }
                    let can = edited && !self.crop_mode;
                    let compare = if rect.width() < 520.0 { widgets::icon_button(ui, Icon::Eye, "Hold to see the photo as it was", can) } else { widgets::button_ex(ui, Some(Icon::Eye), "Original", Kind::Secondary, can).on_hover_text("Hold to see the photo as it was") };
                    self.comparing = compare.is_pointer_button_down_on();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(RichText::new(name).font(theme::bold(13.0)).color(p.soft)).truncate());
                    });
                });
            });
        });
    }

    fn toggle_crop(&mut self) {
        self.crop_mode = !self.crop_mode;
        let settings = &mut self.photos[self.current].settings;
        if self.crop_mode && settings.crop.is_none() {
            settings.crop = Some([0.0, 0.0, 1.0, 1.0]);
        }
    }

    fn turn_buttons(&mut self, ui: &mut Ui) {
        let (flip_h, flip_v) = { let s = &self.photos[self.current].settings; (s.flip_h, s.flip_v) };
        let clicked = [
            widgets::icon_button(ui, Icon::RotateCcw, "Rotate left", true).clicked(),
            widgets::icon_button(ui, Icon::RotateCw, "Rotate right", true).clicked(),
            widgets::icon_toggle(ui, Icon::FlipH, "Flip horizontally", flip_h).clicked(),
            widgets::icon_toggle(ui, Icon::FlipV, "Flip vertically", flip_v).clicked(),
        ];
        if let Some(i) = clicked.iter().position(|c| *c) {
            self.turn(i + 1);
        }
    }

    /// 1 and 2 rotate left and right, 3 and 4 mirror.
    fn turn(&mut self, button: usize) {
        let s = &mut self.photos[self.current].settings;
        match button {
            1 => s.rotation = (s.rotation - 90).rem_euclid(360),
            2 => s.rotation = (s.rotation + 90).rem_euclid(360),
            3 => s.flip_h = !s.flip_h,
            _ => s.flip_v = !s.flip_v,
        }
    }

    fn settings_panel(&mut self, ui: &mut Ui, app: &mut App) {
        if self.photos.is_empty() {
            return;
        }
        let dock = Dock { id: "photo-settings", side: Side::Right, title: "Adjustments".into(), icon: Icon::Sliders, default: 310.0, min: 260.0, max: 520.0 };
        let was = dock.state(&app.prefs);
        let state = dock.show(ui, was, |ui, part| {
            if part == Part::Body {
                self.settings_body(ui, app);
            }
        });
        dock.keep(state, app);
    }

    fn settings_body(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        let p = pal();
        let count = self.photos.len();
        let current = self.current;
        let photo = &self.photos[current];
        let (name, gps) = (photo.name.clone(), photo.gps);
        let (sw, sh) = (photo.source.width() as f32, photo.source.height() as f32);
        dock::foot(ui, "photo-actions", |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let edited = !self.photos[current].settings.is_default();
            if count > 1 {
                match widgets::button_row(ui, &[(Some(Icon::Undo), "Reset", Kind::Secondary, edited), (Some(Icon::Copy), "Apply to all", Kind::Secondary, true)]) {
                    Some(0) => self.photos[current].settings = PhotoSettings::default(),
                    Some(_) => self.apply_to_all(app),
                    None => {}
                }
                match widgets::button_row(ui, &[(Some(Icon::Download), &format!("Save all {count}"), Kind::Secondary, true), (Some(Icon::Save), "Save photo", Kind::Primary, true)]) {
                    Some(0) => self.save_all(&ctx, app),
                    Some(_) => self.save_one(&ctx, app),
                    None => {}
                }
            } else {
                match widgets::button_row(ui, &[(Some(Icon::Undo), "Reset", Kind::Secondary, edited), (Some(Icon::Save), "Save photo", Kind::Primary, true)]) {
                    Some(0) => self.photos[current].settings = PhotoSettings::default(),
                    Some(_) => self.save_one(&ctx, app),
                    None => {}
                }
            }
        });
        dock::scroll(ui, "photo-settings-scroll", |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add(egui::Label::new(RichText::new(&name).font(theme::bold(14.0)).color(p.text)).truncate());
            widgets::small(ui, format!("{} × {} px", sw as u32, sh as u32));
            if gps {
                widgets::note(ui, Icon::Shield, "Contains the place it was taken. This is removed when you save.", p.warning);
            }
            ui.add_space(4.0);
            widgets::fold(ui, "Crop & rotate", |ui| {
                let (flip_h, flip_v) = { let s = &self.photos[self.current].settings; (s.flip_h, s.flip_v) };
                let buttons = [
                    (Icon::Crop, "Crop", self.crop_mode),
                    (Icon::RotateCcw, "Rotate left", false),
                    (Icon::RotateCw, "Rotate right", false),
                    (Icon::FlipH, "Flip horizontally", flip_h),
                    (Icon::FlipV, "Flip vertically", flip_v),
                ];
                match widgets::icon_row(ui, &buttons) {
                    Some(0) => self.toggle_crop(),
                    Some(button) => self.turn(button),
                    None => {}
                }
                let s = &mut self.photos[current].settings;
                if self.crop_mode {
                    if let Some(i) = widgets::chips(ui, Aspect::ALL.iter().map(|(a, label)| (label.to_string(), self.aspect == *a))) {
                        self.aspect = Aspect::ALL[i].0;
                        if let (Some(ratio), Some(crop)) = (self.aspect.ratio(sw, sh), s.crop.as_mut()) {
                            *crop = fit_aspect(*crop, ratio, sw, sh);
                        }
                    }
                    widgets::small(ui, "Drag the frame or its handles on the photo. Enter when done.");
                    match widgets::button_row(ui, &[(None, "Whole photo", Kind::Secondary, true), (Some(Icon::Check), "Done", Kind::Primary, true)]) {
                        Some(0) => {
                            s.crop = Some([0.0, 0.0, 1.0, 1.0]);
                            self.aspect = Aspect::Free;
                        }
                        Some(_) => self.crop_mode = false,
                        None => {}
                    }
                } else if let Some(c) = s.crop
                    && (c[2] < 0.999 || c[3] < 0.999)
                {
                    ui.horizontal(|ui| {
                        widgets::small(ui, format!("Cropped to {:.0} × {:.0} px", c[2] * sw, c[3] * sh));
                        widgets::right_row(ui, |ui| {
                            if widgets::icon_button_sized(ui, Icon::Close, "Remove the crop", true, false, 24.0).clicked() {
                                s.crop = None;
                            }
                        });
                    });
                }
            });
            let s = &mut self.photos[current].settings;
            widgets::fold(ui, "Resize", |ui| {
                for (label, value) in [("Max width", &mut s.max_width), ("Max height", &mut s.max_height)] {
                    ui.horizontal(|ui| {
                        widgets::row_label(ui, label);
                        let width = ui.available_width();
                        ui.add_sized([width, widgets::control_height(ui)], egui::DragValue::new(value).range(0..=16384).custom_formatter(|v, _| if v == 0.0 { "Original".into() } else { format!("{v:.0} px") }));
                    });
                }
                let sizes = [("Original", 0u32), ("3840", 3840), ("1920", 1920), ("1280", 1280), ("800", 800)];
                if let Some(i) = widgets::chips(ui, sizes.iter().map(|(label, w)| (label.to_string(), s.max_width == *w && s.max_height == *w))) {
                    s.max_width = sizes[i].1;
                    s.max_height = sizes[i].1;
                }
            });
            widgets::fold(ui, "Adjust", |ui| {
                widgets::slider_row(ui, "Brightness", &mut s.brightness, 10.0..=250.0, Some(100.0), "%", 0);
                widgets::slider_row(ui, "Contrast", &mut s.contrast, 10.0..=250.0, Some(100.0), "%", 0);
                widgets::slider_row(ui, "Saturation", &mut s.saturation, 0.0..=250.0, Some(100.0), "%", 0);
                widgets::slider_row(ui, "Blur", &mut s.blur, 0.0..=8.0, Some(0.0), "", 1);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    if widgets::check(ui, &mut s.grayscale, "Black & white") && s.grayscale {
                        s.sepia = false;
                    }
                    if widgets::check(ui, &mut s.sepia, "Sepia") && s.sepia {
                        s.grayscale = false;
                    }
                });
            });
            widgets::fold(ui, "Watermark", |ui| {
                let width = ui.available_width();
                widgets::text_input(ui, &mut s.watermark, "Text to write on the photo", width);
                if !s.watermark.trim().is_empty() {
                    ui.horizontal(|ui| {
                        widgets::row_label(ui, "Position");
                        let positions: Vec<(WatermarkPosition, String)> = WatermarkPosition::ALL.iter().map(|p| (*p, p.label().to_string())).collect();
                        let width = ui.available_width();
                        widgets::select(ui, "wm-pos", &mut s.watermark_position, &positions, width);
                    });
                    widgets::slider_row(ui, "Size", &mut s.watermark_size, 1.0..=15.0, Some(4.0), "%", 1);
                    widgets::slider_row(ui, "Opacity", &mut s.watermark_opacity, 5.0..=100.0, Some(70.0), "%", 0);
                    ui.horizontal(|ui| {
                        widgets::row_label(ui, "Colour");
                        widgets::color_edit(ui, &mut s.watermark_color);
                    });
                }
            });
            widgets::fold(ui, "Export", |ui| {
                widgets::segmented_wide(ui, &mut s.format, &[(PhotoFormat::Source, "Same"), (PhotoFormat::Jpg, "JPG"), (PhotoFormat::Png, "PNG"), (PhotoFormat::Webp, "WebP")]);
                if crate::imaging::photo_output(&name, s.format) == crate::imaging::OutFormat::Jpg {
                    let mut quality = s.quality as f32;
                    widgets::slider_row(ui, "Quality", &mut quality, 40.0..=100.0, None, "%", 0);
                    s.quality = quality as u8;
                }
                widgets::small(ui, "EXIF and GPS location data are never written to exported photos.");
            });
        });
    }

    fn apply_to_all(&mut self, app: &mut App) {
        let settings = self.photos[self.current].settings.clone();
        for (i, other) in self.photos.iter_mut().enumerate() {
            if i != self.current {
                let crop = other.settings.crop;
                other.settings = PhotoSettings { crop, ..settings.clone() };
                other.remember(false);
            }
        }
        app.notify("Settings applied to all photos, except the crop.", ToastKind::Success);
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
            if let Some(at) = response.hover_pos() {
                use egui::CursorIcon;
                let icon = match corners.iter().position(|c| c.distance(at) < 14.0) {
                    Some(0 | 2) => CursorIcon::ResizeNwSe,
                    Some(_) => CursorIcon::ResizeNeSw,
                    None if crop_rect.contains(at) => CursorIcon::Move,
                    None => CursorIcon::Default,
                };
                ctx.set_cursor_icon(icon);
            }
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
        let settings = if self.comparing { PhotoSettings::default() } else { self.photos[index].settings.clone() };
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
