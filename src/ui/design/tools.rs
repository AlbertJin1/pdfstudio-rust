//! Tools of the Design Studio with a window of their own: find and replace, slides from a list, slide numbers, QR codes.

use egui::{TextEdit, Ui};

use super::Designer;
use crate::design::text::{Align, Style, Text};
use crate::design::{Fill, Item, Kind, Shape, ShapeKind, Slide, merge, qr};
use crate::ui::app::{App, ToastKind};
use crate::ui::icons::Icon;
use crate::ui::modals::{self, Modal};
use crate::ui::theme::pal;
use crate::ui::widgets::{self, Kind as Button};

const NUMBER: &str = "Slide number";
const FOOTER: &str = "Footer";
/// More slides than this are more likely a mistake than a wish.
const MOST: usize = 500;

pub enum Tool {
    Find { find: String, with: String, exact: bool, done: Option<usize> },
    List { text: String, rows: Vec<Vec<String>>, note: String },
    Footer { text: String, numbers: bool, first: bool },
    Qr { text: String, round: bool },
    Keep { name: String },
}

impl Tool {
    pub fn find() -> Self {
        Tool::Find { find: String::new(), with: String::new(), exact: false, done: None }
    }
}

/// A QR code as a layer.
pub(super) fn qr_shape(text: &str, round: bool, fill: Fill) -> Option<Shape> {
    let code = qr::encode(text)?;
    Some(Shape { path: code.path(round), code: text.into(), radius: if round { 1.0 } else { 0.0 }, fill, ..Default::default() })
}

fn matches(slides: &[Slide], find: &str, exact: bool) -> usize {
    if find.is_empty() {
        return 0;
    }
    slides.iter().flat_map(|s| &s.items).map(|i| merge::replace_in(&mut i.clone(), find, find, !exact)).sum()
}

impl Designer {
    pub(super) fn open_tool(&mut self, app: &mut App, tool: Tool) {
        self.finish_typing();
        app.modal = Some(Modal::DesignTool(tool));
    }

    pub(super) fn tools_menu(&mut self, ui: &mut Ui, app: &mut App) {
        widgets::menu_setup(ui, 260.0);
        if widgets::command(ui, Icon::Grid, "See all slides", "F6", true) {
            self.sort_slides(true);
        }
        if widgets::command(ui, Icon::Search, "Find and replace…", "Ctrl+F", true) {
            self.open_tool(app, Tool::find());
        }
        if widgets::command(ui, Icon::Copy, "Make slides from a list…", "", true) {
            self.open_tool(app, Tool::List { text: String::new(), rows: Vec::new(), note: String::new() });
        }
        if widgets::command(ui, Icon::Numbers, "Slide numbers and footer…", "", true) {
            let old = |name: &str| self.d().slides.iter().flat_map(|s| &s.items).find(|i| i.name == name).and_then(|i| i.text()).map(|t| t.string());
            let tool = Tool::Footer { text: old(FOOTER).unwrap_or_default(), numbers: true, first: false };
            self.open_tool(app, tool);
        }
        if widgets::command(ui, Icon::ScanText, "Add a QR code…", "", true) {
            self.open_tool(app, Tool::Qr { text: String::new(), round: false });
        }
        if self.component.is_none() {
            widgets::menu_line(ui);
            if widgets::command(ui, Icon::Star, "Save as my template…", "", true) {
                let name = self.d().name.clone();
                self.open_tool(app, Tool::Keep { name });
            }
        }
    }

    /// Writes the numbers of the slides anew after slides were added, moved or removed.
    pub(super) fn renumber(&mut self) {
        let typed = self.typing.as_ref().map(|t| t.id);
        for (n, slide) in self.d_mut().slides.iter_mut().enumerate() {
            let number = (n + 1).to_string();
            for item in slide.items.iter_mut().filter(|i| i.name == NUMBER && Some(i.id) != typed) {
                if let Some(t) = item.text_mut()
                    && t.string() != number
                {
                    t.runs.truncate(1);
                    t.runs[0].text = number.clone();
                    item.fit();
                }
            }
        }
    }

    fn footers(&mut self, text: &str, numbers: bool, first: bool) {
        let [w, h] = self.d().size;
        let u = self.unit();
        let look = self.d().look.clone();
        let margin = 60.0 * u;
        let skip = if first || self.d().slides.len() == 1 { 0 } else { 1 };
        for slide in &mut self.d_mut().slides {
            slide.items.retain(|i| i.name != NUMBER && i.name != FOOTER);
        }
        for slide in self.d_mut().slides.iter_mut().skip(skip) {
            // Quiet on the background of the slide, whatever that is.
            let light = slide.picture.is_empty() && slide.fill.first().is_none_or(|c| crate::ui::theme::contrast(crate::ui::theme::rgb(c), crate::ui::theme::rgb(look.colors[3])) >= 2.6);
            let color = if light { look.colors[3] } else if slide.picture.is_empty() && slide.fill.first() == Some(look.colors[2]) { look.colors[0] } else { look.colors[2] };
            let style = Style { font: look.body.clone(), size: 24.0 * u, color, ..Default::default() };
            let mut add = |name: &str, text: &str, x: f32, wide: f32, align: Align| {
                let mut item = Item::new(x, 0.0, wide, 10.0, Kind::Text(Text { align, ..Text::plain(text, style.clone()) }));
                item.name = name.into();
                item.fit();
                item.y = h - margin * 0.75 - item.h;
                slide.items.push(item);
            };
            if !text.trim().is_empty() {
                add(FOOTER, text.trim(), margin, w - 2.0 * margin - 130.0 * u, Align::Left);
            }
            if numbers {
                add(NUMBER, "0", w - margin - 120.0 * u, 120.0 * u, Align::Right);
            }
        }
        self.renumber();
    }
}

pub fn show(s: &mut Tool, ctx: &egui::Context, app: &mut App) -> bool {
    let Some(mut designer) = app.designer.take() else { return false };
    let stay = designer.design.is_some() && dialog(s, ctx, app, &mut designer);
    app.designer = Some(designer);
    stay
}

fn dialog(s: &mut Tool, ctx: &egui::Context, app: &mut App, d: &mut Designer) -> bool {
    let p = pal();
    let mut stay = true;
    let title = match s {
        Tool::Find { .. } => "Find and replace",
        Tool::List { .. } => "Make slides from a list",
        Tool::Footer { .. } => "Slide numbers and footer",
        Tool::Qr { .. } => "Add a QR code",
        Tool::Keep { .. } => "Save as my template",
    };
    let (_, close) = modals::dialog(ctx, "design-tool", "Design Studio", title, 560.0, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let width = ui.available_width();
        // The first field is ready for typing when the window opens.
        let first = |ui: &Ui, field: &egui::Response| {
            let key = egui::Id::unique(("design-tool-focus", title));
            let frame = ui.ctx().cumulative_frame_nr();
            let last: u64 = ui.data(|d| d.get_temp(key)).unwrap_or(0);
            if last + 5 < frame {
                field.request_focus();
            }
            ui.data_mut(|d| d.insert_temp(key, frame));
        };
        match s {
            Tool::Find { find, with, exact, done } => {
                widgets::weak(ui, "Looks through text, tables, charts, QR codes and links on every slide.");
                let field = widgets::field(ui, "Find", |ui| widgets::text_input(ui, find, "Old words", width));
                first(ui, &field);
                let changed = field.changed() | widgets::field(ui, "Replace with", |ui| widgets::text_input(ui, with, "New words", width)).changed() | widgets::check(ui, exact, "Capital letters matter");
                if changed {
                    *done = None;
                }
                let n = matches(&d.d().slides, find, *exact);
                let text = match (&done, find.is_empty()) {
                    (Some(n), _) => format!("Replaced {n} time{}.", if *n == 1 { "" } else { "s" }),
                    (None, true) => String::new(),
                    (None, false) => format!("Found {n} time{}.", if n == 1 { "" } else { "s" }),
                };
                widgets::small(ui, text);
                widgets::footer(ui, |ui| {
                    if widgets::button_ex(ui, Some(Icon::Check), "Replace all", Button::Primary, n > 0).clicked() {
                        let slides = &mut d.d_mut().slides;
                        *done = Some(slides.iter_mut().flat_map(|s| &mut s.items).map(|i| merge::replace_in(i, find, with, !*exact)).sum());
                    }
                });
            }
            Tool::List { text, rows, note } => {
                let fields = merge::fields(d.slide());
                widgets::weak(ui, "Makes one copy of this slide for every row: name badges, price labels, certificates. Write {Name} on the slide where the column \"Name\" should appear.");
                if fields.is_empty() {
                    widgets::note(ui, Icon::Info, "There is no word in braces on this slide yet. Add text such as {Name}, or start with the templates ID badge, Shelf label or Diploma.", p.warning);
                } else {
                    widgets::small(ui, format!("On this slide: {}", fields.iter().map(|f| format!("{{{f}}}")).collect::<Vec<_>>().join("  ")));
                }
                if widgets::button_ex(ui, Some(Icon::FolderOpen), "Open a list", Button::Secondary, true).on_hover_text("An Excel file (.xlsx) or a CSV file. The first row holds the names of the columns.").clicked()
                    && let Some(file) = crate::ui::FileDialog::new().set_title("Open a list").add_filter("Lists", &["xlsx", "csv", "txt", "tsv"]).pick_file()
                {
                    match std::fs::read(&file).map_err(anyhow::Error::from).and_then(|b| merge::file(&b)) {
                        Ok(r) => {
                            *note = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            *rows = r;
                            text.clear();
                        }
                        Err(e) => app.notify(format!("The list could not be read: {e:#}"), ToastKind::Error),
                    }
                }
                widgets::small(ui, "Or paste cells from Excel here:");
                let hint = format!("{}\n…", if fields.is_empty() { "Name\tPrice".to_string() } else { fields.join("\t") });
                let changed = egui::ScrollArea::vertical().id_salt("list-text").max_height(120.0).show(ui, |ui| ui.add(TextEdit::multiline(text).hint_text(hint).desired_width(width - 12.0).desired_rows(5)).changed()).inner;
                if changed {
                    *rows = merge::rows(text);
                    note.clear();
                }
                let heads = rows.first().cloned().unwrap_or_default();
                let count = rows.len().saturating_sub(1);
                let known = |f: &String| heads.iter().any(|h| h.trim().eq_ignore_ascii_case(f.trim()));
                let lost: Vec<String> = fields.iter().filter(|f| !known(f)).map(|f| format!("{{{f}}}")).collect();
                if !rows.is_empty() {
                    let from = if note.is_empty() { String::new() } else { format!("{note}: ") };
                    widgets::small(ui, format!("{from}{count} row{} with {}", if count == 1 { "" } else { "s" }, heads.iter().map(|h| h.trim()).filter(|h| !h.is_empty()).collect::<Vec<_>>().join(", ")));
                    if !lost.is_empty() {
                        widgets::note(ui, Icon::Alert, &format!("No column for {}. The first row must hold the names.", lost.join(", ")), p.warning);
                    }
                    if count > MOST {
                        widgets::note(ui, Icon::Alert, &format!("Only the first {MOST} rows are used."), p.warning);
                    }
                }
                let n = count.min(MOST);
                let good = n > 0 && lost.len() < fields.len();
                widgets::footer(ui, |ui| {
                    if widgets::button_ex(ui, Some(Icon::Slides), &if good { format!("Make {n} slide{}", if n == 1 { "" } else { "s" }) } else { "Make slides".into() }, Button::Primary, good).clicked() {
                        let slide = d.slide().clone();
                        let made: Vec<Slide> = rows[1..].iter().take(n).map(|row| merge::fill(&slide, &heads, row)).collect();
                        let page = d.page;
                        d.selection.clear();
                        // The slide with the names in braces stays in front, and is not shown or it would be in the way.
                        d.d_mut().slides[page].skip = true;
                        d.d_mut().slides.splice(page + 1..page + 1, made);
                        d.go_to(page + 1);
                        app.notify(format!("{n} slide{} made. The one with the braces stays in front of them, so you can use it again.", if n == 1 { "" } else { "s" }), ToastKind::Success);
                        stay = false;
                    }
                });
            }
            Tool::Footer { text, numbers, first: on_first } => {
                let field = widgets::field(ui, "Footer", |ui| widgets::text_input(ui, text, "Company or title, may stay empty", width));
                first(ui, &field);
                widgets::check_row(ui, numbers, "Slide numbers", "They follow when slides are moved.");
                widgets::check_row(ui, on_first, "Also on the first slide", "Title slides usually have none.");
                widgets::footer(ui, |ui| {
                    if widgets::button_ex(ui, Some(Icon::Check), "Put on the slides", Button::Primary, *numbers || !text.trim().is_empty()).clicked() {
                        d.footers(text, *numbers, *on_first);
                        stay = false;
                    }
                    let any = d.d().slides.iter().flat_map(|s| &s.items).any(|i| i.name == NUMBER || i.name == FOOTER);
                    if widgets::button_ex(ui, Some(Icon::Trash), "Remove", Button::Secondary, any).clicked() {
                        d.footers("", false, true);
                        stay = false;
                    }
                });
            }
            Tool::Qr { text, round } => {
                let field = widgets::field(ui, "Web address or text", |ui| widgets::text_input(ui, text, "https://www.example.com", width));
                first(ui, &field);
                widgets::segmented_wide(ui, round, &[(false, "Squares"), (true, "Dots")]);
                // Phones want a dark code on a light plate.
                let shade = |c: crate::design::Rgb| c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32;
                let ink = [d.d().look.colors[2], d.d().look.colors[0]].into_iter().find(|c| shade(*c) < 700).unwrap_or([20, 20, 24]);
                let made = qr_shape(text.trim(), *round, Fill::Solid(ink)).filter(|_| !text.trim().is_empty());
                let (area, _) = ui.allocate_exact_size(egui::vec2(width, 190.0), egui::Sense::hover());
                ui.painter().rect_filled(area, egui::CornerRadius::same(12), egui::Color32::WHITE);
                match &made {
                    Some(shape) => {
                        let item = Item { id: 0x5171, ..Item::new(0.0, 0.0, 160.0, 160.0, Kind::Shape(Shape { fill: Fill::Solid([20, 20, 24]), ..shape.clone() })) };
                        d.paint.layer(ui.painter(), &item, &Default::default(), area.center() - egui::vec2(80.0, 80.0), 1.0, Default::default());
                    }
                    None => {
                        let words = if text.trim().is_empty() { "The code appears here" } else { "This text is too long for a QR code" };
                        ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, words, egui::FontId::proportional(13.0), egui::Color32::from_gray(120));
                    }
                }
                widgets::small(ui, "Try the code with a phone before you print it.");
                widgets::footer(ui, |ui| {
                    if widgets::button_ex(ui, Some(Icon::Plus), "Add to the slide", Button::Primary, made.is_some()).clicked()
                        && let Some(shape) = made
                    {
                        let size = 320.0 * d.unit();
                        let plate = Shape { kind: ShapeKind::Rect, fill: Fill::Solid([255, 255, 255]), radius: size * 0.08, ..Default::default() };
                        let edge = size * 0.1;
                        let group = Some(crate::design::new_id());
                        let plate = Item { group, ..Item::new(0.0, 0.0, size + 2.0 * edge, size + 2.0 * edge, Kind::Shape(plate)) };
                        let code = Item { group, ..Item::new(edge, edge, size, size, Kind::Shape(shape)) };
                        d.add(vec![plate, code], None);
                        stay = false;
                    }
                });
            }
            Tool::Keep { name } => {
                widgets::weak(ui, "Keeps a copy of this design to start others from. You find it on the first page of the Design Studio and under Templates.");
                let field = widgets::field(ui, "Name", |ui| widgets::text_input(ui, name, "Name of the template", width));
                first(ui, &field);
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                widgets::footer(ui, |ui| {
                    let good = !name.trim().is_empty();
                    if widgets::button_ex(ui, Some(Icon::Star), "Save", Button::Primary, good).clicked() || enter && good {
                        d.keep_template(app, name);
                        d.my_templates = None;
                        stay = false;
                    }
                });
            }
        }
    });
    stay && !close
}
