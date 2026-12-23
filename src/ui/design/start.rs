//! First page of the Design Studio: your designs, templates and sizes.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::SystemTime;

use egui::{Align2, Color32, ColorImage, CornerRadius, Frame, Margin, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2};

use super::Designer;
use super::panels::picture;
use crate::design::templates::{self, Layout, SIZES, slide_for};
use crate::design::{Design, library, new_id, store};
use crate::ui::app::{App, ToastKind};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, pal};
use crate::ui::widgets;

struct Known {
    path: PathBuf,
    name: String,
    note: String,
    preview: Option<TextureHandle>,
}

#[derive(Default)]
pub struct Start {
    list: Option<Vec<Known>>,
    mine: Vec<Known>,
    loading: Option<Receiver<(Vec<library::Entry>, Vec<library::Entry>)>>,
    group: usize,
    words: String,
    /// All sizes are shown, not only the usual ones.
    all_sizes: bool,
    all_designs: bool,
    own_size: Option<OwnSize>,
    renaming: Option<(PathBuf, String)>,
    /// Design that will be removed at the next click.
    removing: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Pixels,
    Millimeters,
    Inches,
}

struct OwnSize {
    size: [f32; 2],
    unit: Unit,
}

impl OwnSize {
    /// Units and points per unit. Paper gets 150 units to the inch, small pieces 300.
    fn design(&self) -> ([f32; 2], f32) {
        let per_inch = match self.unit {
            Unit::Pixels => return (self.size.map(|v| v.clamp(40.0, 10000.0).round()), 0.5),
            Unit::Millimeters => 25.4,
            Unit::Inches => 1.0,
        };
        let inches = self.size.map(|v| (v / per_inch).clamp(0.4, 200.0));
        let long = inches[0].max(inches[1]);
        let dense = if long < 7.0 { 300.0 } else { (150.0f32).min(4000.0 / long) };
        (inches.map(|v| (v * dense).round().max(16.0)), 72.0 / dense)
    }
}

impl Start {
    /// Reads the lists again and keeps what was chosen.
    pub fn forget(&mut self) {
        let old = std::mem::take(self);
        *self = Start { group: old.group, words: old.words, all_sizes: old.all_sizes, all_designs: old.all_designs, ..Default::default() };
    }
}

fn ago(t: SystemTime) -> String {
    let s = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match s {
        0..=90 => "just now".into(),
        91..=5399 => format!("{} min ago", s / 60),
        5400..=86399 => format!("{} h ago", (s / 3600).max(1)),
        86400..=172799 => "yesterday".into(),
        _ if s < 30 * 86400 => format!("{} days ago", s / 86400),
        _ => chrono::DateTime::<chrono::Local>::from(t).format("%d %b %Y").to_string(),
    }
}

impl Designer {
    pub(super) fn start_screen(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        if self.start.list.is_none() && self.start.loading.is_none() {
            let (send, receive) = channel();
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                let _ = send.send((library::designs(), library::templates()));
                repaint.request_repaint();
            });
            self.start.loading = Some(receive);
        }
        if let Some(found) = self.start.loading.as_ref().and_then(|r| r.try_recv().ok()) {
            self.start.loading = None;
            let known = |e: library::Entry| {
                let preview = e.preview.map(|i| ctx.load_texture("design-preview", ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), TextureOptions::LINEAR));
                let n = e.about.slides;
                Known { path: e.path, name: e.about.name, note: format!("{n} slide{} · {}", if n == 1 { "" } else { "s" }, ago(e.changed)), preview }
            };
            self.start.mine = found.1.into_iter().map(known).collect();
            self.start.list = Some(found.0.into_iter().map(known).collect());
        }
        let p = pal();
        egui::CentralPanel::default().frame(Frame::new().fill(p.canvas)).show(ui, |ui| {
            ScrollArea::vertical().id_salt("design-start").auto_shrink([false, false]).show(ui, |ui| {
                let side = ((ui.available_width() - 1120.0) / 2.0).max(28.0);
                Frame::new().inner_margin(Margin { left: side as i8, right: side as i8, top: 26, bottom: 40 }).show(ui, |ui| {
                    // Frame margins are small numbers, so a wide window gets the rest from here.
                    let extra = (side - (side as i8) as f32).max(0.0);
                    ui.horizontal_top(|ui| {
                        ui.add_space(extra);
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width() - extra);
                            self.start_content(ui, app);
                        });
                    });
                });
            });
        });
    }

    fn start_content(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                widgets::eyebrow(ui, "Design Studio");
                widgets::title(ui, "What will you make?", 26.0);
                widgets::weak(ui, "Slides, posters, signs and posts, built from layers. Everything is saved on this computer.");
            });
            widgets::right_row(ui, |ui| {
                if widgets::button_ex(ui, Some(Icon::FolderOpen), "Open or import", widgets::Kind::Secondary, true).on_hover_text("A design (.psdesign), a PowerPoint file (.pptx) or a PDF").clicked()
                    && let Some(file) = crate::ui::FileDialog::new().set_title("Open a design, presentation or PDF").add_filter("Designs, presentations and PDF", &["psdesign", "pptx", "pdf"]).pick_file()
                {
                    Self::open_file(&ctx, app, file);
                }
            });
        });
        ui.add_space(6.0);
        super::heading(ui, "Start with a blank page");
        let mut begin: Option<Design> = None;
        const USUAL: [usize; 5] = [0, 2, 6, 8, 11];
        let shown: Vec<usize> = if self.start.all_sizes { (0..SIZES.len()).collect() } else { USUAL.to_vec() };
        let more = if self.start.all_sizes { "Fewer sizes" } else { "All sizes" };
        let mut own = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for n in 0..shown.len() + 2 {
                let (rect, response) = ui.allocate_exact_size(vec2(148.0, 122.0), Sense::click());
                let t = super::tile_frame(ui, rect, &response, n == shown.len() && self.start.own_size.is_some());
                let size = shown.get(n).map(|i| SIZES[*i]);
                let (name, note) = size.map(|s| (s.0, s.1)).unwrap_or(if n == shown.len() { ("Own size", "Pixels, mm or inches") } else { (more, if self.start.all_sizes { "Only the usual ones" } else { "Flyers, labels, badges…" }) });
                let middle = rect.center() - vec2(0.0, 22.0);
                let ink = theme::mix(p.weak, p.accent, t.max((n == 0) as u8 as f32));
                match size {
                    Some((_, _, size, _)) => {
                        let k = (62.0 / size[0]).min(50.0 / size[1]);
                        let page = Rect::from_center_size(middle, vec2(size[0], size[1]) * k);
                        ui.painter().rect(page, CornerRadius::same(3), if n == 0 { p.accent_soft } else { p.surface }, Stroke::new(1.5, ink), StrokeKind::Inside);
                        icons::paint(ui.painter(), Rect::from_center_size(page.center(), Vec2::splat(13.0)), Icon::Plus, theme::mix(p.weak, p.accent_text, t));
                    }
                    None => icons::paint(ui.painter(), Rect::from_center_size(middle, Vec2::splat(26.0)), if n == shown.len() { Icon::Maximize } else { Icon::Grid }, ink),
                }
                ui.painter().text(rect.center_bottom() - vec2(0.0, 34.0), Align2::CENTER_CENTER, name, theme::bold(12.5), p.text);
                ui.painter().text(rect.center_bottom() - vec2(0.0, 17.0), Align2::CENTER_CENTER, note, egui::FontId::proportional(11.0), p.weak);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    match size {
                        Some((name, _, size, pt)) => {
                            let mut d = Design { name: format!("{name} design"), size, pt, slides: Vec::new(), ..Default::default() };
                            d.slides.push(slide_for(if shown[n] < 2 { Layout::Title } else { Layout::Blank }, &d));
                            begin = Some(d);
                        }
                        None if n == shown.len() => own = true,
                        None => self.start.all_sizes = !self.start.all_sizes,
                    }
                }
            }
        });
        if own {
            self.start.own_size = if self.start.own_size.is_some() { None } else { Some(OwnSize { size: [210.0, 297.0], unit: Unit::Millimeters }) };
        }
        if let Some(o) = &mut self.start.own_size {
            widgets::subtle_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let before = o.unit;
                    widgets::segmented(ui, &mut o.unit, &[(Unit::Pixels, "Pixels"), (Unit::Millimeters, "mm"), (Unit::Inches, "Inches")]);
                    if o.unit != before {
                        // The same size in the new unit.
                        let per = |u: Unit| match u {
                            Unit::Pixels => 96.0,
                            Unit::Millimeters => 25.4,
                            Unit::Inches => 1.0,
                        };
                        o.size = o.size.map(|v| v / per(before) * per(o.unit));
                    }
                    let decimals = if o.unit == Unit::Inches { 2 } else { 0 };
                    let high = widgets::control_height(ui);
                    for (i, label) in ["Width  ", "Height  "].into_iter().enumerate() {
                        ui.add_sized([120.0, high], egui::DragValue::new(&mut o.size[i]).prefix(label).range(0.4..=10000.0).max_decimals(decimals).speed(if decimals > 0 { 0.05 } else { 1.0 }));
                    }
                    if widgets::button_ex(ui, Some(Icon::Plus), "Start", widgets::Kind::Primary, true).clicked() {
                        let (size, pt) = o.design();
                        let mut d = Design { size, pt, slides: Vec::new(), ..Default::default() };
                        d.slides.push(slide_for(Layout::Blank, &d));
                        begin = Some(d);
                    }
                });
            });
        }
        let mut open = None;
        let mut again = false;
        match &self.start.list {
            Some(list) if !list.is_empty() => {
                // One row; the newest are in front.
                let row = ((ui.available_width() + 12.0) / 226.0).floor().max(1.0) as usize;
                let mut all = self.start.all_designs;
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Your designs").font(theme::bold(12.5)).color(p.text));
                    if list.len() > row {
                        ui.add_space(6.0);
                        let label = if all { "Show less".to_string() } else { format!("Show all {}", list.len()) };
                        if widgets::button_ex(ui, None, &label, widgets::Kind::Ghost, true).clicked() {
                            all = !all;
                        }
                    }
                });
                self.start.all_designs = all;
                let shown = if all { list.len() } else { row };
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
                    for known in list.iter().take(shown) {
                        let (rect, response) = ui.allocate_exact_size(vec2(214.0, 176.0), Sense::click());
                        super::tile_frame(ui, rect, &response, false);
                        let area = Rect::from_min_size(rect.min, vec2(rect.width(), 130.0)).shrink(7.0);
                        if let Some(t) = &known.preview {
                            let size = t.size_vec2();
                            let size = size * (area.width() / size.x).min(area.height() / size.y);
                            picture(ui, t, Rect::from_center_size(area.center(), size), 6);
                        }
                        if let Some((_, name)) = self.start.renaming.as_mut().filter(|r| r.0 == known.path) {
                            let field = ui.put(Rect::from_min_size(pos2(rect.left() + 8.0, rect.bottom() - 46.0), vec2(rect.width() - 16.0, 24.0)), egui::TextEdit::singleline(name).margin(Margin::symmetric(6, 3)).char_limit(120));
                            if !field.has_focus() && !field.lost_focus() {
                                field.request_focus();
                            }
                            if field.lost_focus() {
                                if !name.trim().is_empty() && *name != known.name {
                                    let done = std::fs::read(&known.path).map_err(anyhow::Error::from).and_then(|b| store::read(&b)).and_then(|mut d| {
                                        d.name = name.trim().into();
                                        library::save(&d, &Default::default())
                                    });
                                    if let Err(e) = done {
                                        app.notify(format!("The design could not be renamed: {e:#}"), ToastKind::Error);
                                    }
                                }
                                again = true;
                            }
                        } else {
                            let name = widgets::elided(ui, &known.name, theme::bold(12.5), p.text, rect.width() - 56.0);
                            ui.painter().galley(pos2(rect.left() + 12.0, rect.bottom() - 42.0), name, p.text);
                        }
                        ui.painter().text(pos2(rect.left() + 12.0, rect.bottom() - 16.0), Align2::LEFT_CENTER, &known.note, egui::FontId::proportional(11.0), p.weak);
                        let mut spot = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(rect.right_bottom() - vec2(22.0, 28.0), Vec2::splat(28.0))));
                        let more = widgets::icon_button_sized(&mut spot, Icon::Menu, "More", true, false, 28.0);
                        let mut menu = |ui: &mut Ui| {
                            widgets::menu_setup(ui, 200.0);
                            if widgets::command(ui, Icon::Pencil, "Open", "", true) {
                                open = Some(known.path.clone());
                            }
                            if widgets::command(ui, Icon::Type, "Rename", "", true) {
                                self.start.renaming = Some((known.path.clone(), known.name.clone()));
                            }
                            if widgets::command(ui, Icon::Copy, "Make a copy", "", true) {
                                let done = std::fs::read(&known.path).map_err(anyhow::Error::from).and_then(|b| store::read(&b)).and_then(|mut d| {
                                    d.id = format!("{:x}", new_id());
                                    d.name = format!("{} copy", d.name);
                                    library::save(&d, &Default::default())
                                });
                                if let Err(e) = done {
                                    app.notify(format!("The design could not be copied: {e:#}"), ToastKind::Error);
                                }
                                again = true;
                            }
                            if widgets::command(ui, Icon::Trash, "Delete…", "", true) {
                                self.start.removing = Some(known.path.clone());
                            }
                        };
                        egui::Popup::menu(&more).show(&mut menu);
                        response.context_menu(&mut menu);
                        // Deleting asks on the tile itself.
                        if self.start.removing.as_ref() == Some(&known.path) {
                            ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(10), theme::mix(p.surface, Color32::BLACK, 0.05).gamma_multiply(0.97));
                            let mut ask = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(16.0)).layout(egui::Layout::top_down(egui::Align::Center)));
                            ask.add_space(26.0);
                            ask.label(egui::RichText::new("Delete this design for good?").font(theme::bold(13.0)));
                            ask.add_space(6.0);
                            let wide = rect.width() - 40.0;
                            if widgets::button_wide(&mut ask, Some(Icon::Trash), "Delete", widgets::Kind::Danger, true, wide).clicked() {
                                if let Err(e) = std::fs::remove_file(&known.path) {
                                    app.notify(format!("The design could not be deleted: {e}"), ToastKind::Error);
                                }
                                again = true;
                            }
                            if widgets::button_wide(&mut ask, None, "Keep it", widgets::Kind::Secondary, true, wide).clicked() {
                                self.start.removing = None;
                            }
                        } else if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && self.start.renaming.is_none() {
                            open = Some(known.path.clone());
                        }
                    }
                });
                ui.add_space(8.0);
            }
            _ => {}
        }
        ui.add_space(8.0);
        super::heading(ui, "Templates");
        let groups: Vec<&str> = ["All"].into_iter().chain(templates::groups()).chain((!self.start.mine.is_empty()).then_some("My templates")).collect();
        self.start.group = self.start.group.min(groups.len() - 1);
        ui.horizontal(|ui| {
            widgets::text_input(ui, &mut self.start.words, "Search, for example menu or invoice", 280.0);
            if let Some(i) = widgets::chips(ui, groups.iter().enumerate().map(|(i, g)| (g.to_string(), i == self.start.group))) {
                self.start.group = i;
            }
        });
        let words = self.start.words.trim().to_lowercase();
        let group = groups[self.start.group];
        let mine: Vec<usize> = (0..self.start.mine.len()).filter(|i| matches!(group, "All" | "My templates") && self.start.mine[*i].name.to_lowercase().contains(&words)).collect();
        let shown: Vec<usize> = (0..templates::all().len()).filter(|i| (group == "All" || templates::all()[*i].group == group) && templates::all()[*i].fits(&words)).collect();
        if mine.is_empty() && shown.is_empty() {
            widgets::empty_state(ui, Icon::Search, "No template found", "Try another word, for example poster, sale, school or card.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for i in mine {
                let (rect, response) = ui.allocate_exact_size(vec2(214.0, 176.0), Sense::click());
                let known = &self.start.mine[i];
                super::tile_frame(ui, rect, &response, false);
                let area = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 30.0)).shrink(7.0);
                if let Some(t) = &known.preview {
                    let size = t.size_vec2();
                    picture(ui, t, Rect::from_center_size(area.center(), size * (area.width() / size.x).min(area.height() / size.y)), 6);
                }
                icons::paint(ui.painter(), Rect::from_center_size(rect.right_bottom() - vec2(18.0, 17.0), Vec2::splat(13.0)), Icon::Star, p.accent_text);
                let name = widgets::elided(ui, &known.name, theme::bold(12.5), p.text, rect.width() - 46.0);
                ui.painter().galley(pos2(rect.left() + 11.0, rect.bottom() - 17.0 - name.size().y / 2.0), name, p.text);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &known.name));
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.show_my_template(app, known.path.clone());
                }
            }
            for i in shown {
                let (rect, response) = ui.allocate_exact_size(vec2(214.0, 176.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    self.template_tile(ui, i, rect, &response);
                }
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.show_template(app, i);
                }
            }
        });
        ui.add_space(8.0);
        if again {
            self.start.forget();
        }
        if let Some(path) = open {
            Self::open_file(&ctx, app, path);
        }
        if let Some(design) = begin {
            self.begin(design, Vec::new());
        }
    }
}
