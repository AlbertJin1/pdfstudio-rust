//! Edit PDF tab: page canvas with tools, existing-object editing, properties, thumbnails, undo/redo and Save As.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Key, Layout, Margin, Modifiers, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2,
    vec2,
};
use pdfium_render::prelude::*;

use super::app::{App, ToastKind};
use super::icons::{self, Icon};
use super::jobs::Apply;
use super::theme::{self, pal};
use super::widgets::{self, Kind};
use crate::pdf::edit::{EmbeddedImage, ExistingKind, ExistingObject, FontChoice, Item, ItemKind, ObjEdit, TextChange};
use crate::pdf::geometry::PageFrame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Text,
    Image,
    Signature,
    Highlight,
    Underline,
    Strike,
    Draw,
    Rect,
    Ellipse,
    Line,
    Whiteout,
    Stamp,
    Note,
}

const TOOLS: [(Tool, Icon, &str, &str); 14] = [
    (Tool::Select, Icon::Pointer, "Edit (V)", "Click text or an image on the page to edit, move or resize it"),
    (Tool::Text, Icon::Type, "Add text (T)", "Click to type, or drag to draw a text box"),
    (Tool::Image, Icon::Image, "Add image (I)", "Choose an image, then click the page to place it"),
    (Tool::Signature, Icon::Signature, "Signature", "Pick or create a signature, then click the page"),
    (Tool::Highlight, Icon::Highlighter, "Highlight", "Drag across content to highlight it"),
    (Tool::Underline, Icon::Underline, "Underline", "Drag under content to underline it"),
    (Tool::Strike, Icon::Strike, "Strikeout", "Drag across content to strike it through"),
    (Tool::Draw, Icon::Pencil, "Freehand", "Draw on the page with your pointer"),
    (Tool::Rect, Icon::Square, "Rectangle", "Drag to draw a rectangle"),
    (Tool::Ellipse, Icon::Circle, "Oval", "Drag to draw an oval"),
    (Tool::Line, Icon::Line, "Line", "Drag to draw a line (Shift keeps it straight)"),
    (Tool::Whiteout, Icon::Eraser, "Whiteout", "Cover content with white. This is not secure redaction"),
    (Tool::Stamp, Icon::Stamp, "Stamp", "Place a status stamp"),
    (Tool::Note, Icon::Note, "Note", "Place a yellow comment note"),
];

pub const STAMPS: [&str; 6] = ["APPROVED", "DRAFT", "CONFIDENTIAL", "RECEIVED", "PAID", "REVIEWED"];
const SIZES: [f32; 16] = [6.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 48.0, 72.0];
const PT_TO_PX: f32 = 96.0 / 72.0;

#[derive(Clone)]
struct PageInfo {
    w: f32,
    h: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum Selection {
    None,
    Items(Vec<u64>),
    Existing(usize),
}

#[derive(Clone)]
struct Snapshot {
    items: Vec<Vec<Item>>,
    edits: Vec<Vec<ObjEdit>>,
}

enum Drag {
    Move { start: Pos2, origin: Vec<(u64, [f32; 4], Vec<[f32; 2]>)>, before: Snapshot },
    MoveExisting { start: Pos2, index: usize, dx0: f32, dy0: f32, before: Snapshot },
    Resize { handle: usize, id: u64, rect0: [f32; 4], points0: Vec<[f32; 2]>, before: Snapshot, aspect: Option<f32> },
    ResizeExisting { index: usize, rect0: [f32; 4], scale0: f32, before: Snapshot },
    Create { start: [f32; 2], item: Item, before: Snapshot },
    Marquee { start: [f32; 2], current: [f32; 2] },
}

enum Editing {
    Item(u64),
    Existing { index: usize, buffer: String },
}

struct RenderRequest {
    page: usize,
    version: u64,
    scale: f32,
    edits: Vec<ObjEdit>,
}

struct RenderResult {
    page: usize,
    version: u64,
    image: Option<image::RgbaImage>,
    thumb: bool,
}

#[derive(Clone)]
pub struct Defaults {
    pub color: [u8; 3],
    pub highlight: [u8; 3],
    pub stroke_width: f32,
    pub size: f32,
    pub font: FontChoice,
    pub bold: bool,
    pub italic: bool,
    pub opacity: f32,
    pub fill: Option<[u8; 3]>,
}

impl Default for Defaults {
    fn default() -> Self {
        Self { color: [0x1c, 0x20, 0x2e], highlight: [0xff, 0xe0, 0x3d], stroke_width: 1.5, size: 14.0, font: FontChoice::Sans, bold: false, italic: false, opacity: 1.0, fill: None }
    }
}

pub struct Editor {
    pub name: String,
    pub path: Option<PathBuf>,
    bytes: Arc<Vec<u8>>,
    password: Option<String>,
    pages: Vec<PageInfo>,
    page: usize,
    zoom: f32,
    fit_width: bool,
    tool: Tool,
    items: Vec<Vec<Item>>,
    edits: Vec<Vec<ObjEdit>>,
    objects: Vec<Option<Vec<ExistingObject>>>,
    selection: Selection,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    drag: Option<Drag>,
    editing: Option<Editing>,
    textures: HashMap<usize, (u64, f32, TextureHandle)>,
    thumbs: HashMap<usize, TextureHandle>,
    versions: Vec<u64>,
    pending: HashMap<usize, u64>,
    item_textures: HashMap<u64, TextureHandle>,
    tx: Option<Sender<RenderRequest>>,
    rx: Option<Receiver<RenderResult>>,
    pub dirty: bool,
    defaults: Defaults,
    stamp: String,
    pending_image: Option<Arc<EmbeddedImage>>,
    signature: Option<Arc<EmbeddedImage>>,
    signature_dialog: Option<super::signature::SignatureDialog>,
    show_thumbs: bool,
    show_props: bool,
    guides: Vec<(bool, f32)>,
    saved_to: Option<PathBuf>,
}

impl Editor {
    pub fn empty() -> Self {
        Editor {
            name: String::new(),
            path: None,
            bytes: Arc::new(Vec::new()),
            password: None,
            pages: Vec::new(),
            page: 0,
            zoom: 1.0,
            fit_width: true,
            tool: Tool::Select,
            items: Vec::new(),
            edits: Vec::new(),
            objects: Vec::new(),
            selection: Selection::None,
            undo: Vec::new(),
            redo: Vec::new(),
            drag: None,
            editing: None,
            textures: HashMap::new(),
            thumbs: HashMap::new(),
            versions: Vec::new(),
            pending: HashMap::new(),
            item_textures: HashMap::new(),
            tx: None,
            rx: None,
            dirty: false,
            defaults: Defaults::default(),
            stamp: STAMPS[0].to_string(),
            pending_image: None,
            signature: None,
            signature_dialog: None,
            show_thumbs: true,
            show_props: true,
            guides: Vec::new(),
            saved_to: None,
        }
    }

    pub fn is_open(&self) -> bool {
        !self.pages.is_empty()
    }

    pub fn tab_title(&self) -> String {
        if self.is_open() { format!("{}{}", if self.dirty { "• " } else { "" }, self.name) } else { "Edit PDF".into() }
    }

    /// Opens a document (runs on a worker thread).
    pub fn load(name: String, path: Option<PathBuf>, bytes: Arc<Vec<u8>>, password: Option<String>) -> anyhow::Result<Editor> {
        let doc = crate::engine::load(&bytes, password.as_deref())?;
        let mut pages = Vec::new();
        for page in doc.pages().iter() {
            let frame = PageFrame::of(&page);
            let (w, h) = frame.display_size();
            pages.push(PageInfo { w, h });
        }
        drop(doc);
        if pages.is_empty() {
            anyhow::bail!("This PDF has no pages.");
        }
        let n = pages.len();
        let mut editor = Editor::empty();
        editor.name = name;
        editor.path = path;
        editor.bytes = bytes;
        editor.password = password;
        editor.pages = pages;
        editor.items = vec![Vec::new(); n];
        editor.edits = vec![Vec::new(); n];
        editor.objects = vec![None; n];
        editor.versions = vec![0; n];
        Ok(editor)
    }

    fn start_worker(&mut self, ctx: &egui::Context) {
        if self.tx.is_some() {
            return;
        }
        let (tx, worker_rx) = channel::<RenderRequest>();
        let (worker_tx, rx) = channel();
        let bytes = self.bytes.clone();
        let password = self.password.clone();
        let repaint = ctx.clone();
        let count = self.pages.len();
        std::thread::Builder::new()
            .name("editor-render".into())
            .spawn(move || {
                // Thumbnails first (low resolution, original content).
                if let Ok(doc) = crate::engine::load(&bytes, password.as_deref()) {
                    for i in 0..count {
                        if let Ok(req) = worker_rx.try_recv() {
                            // A page render was requested: serve it before continuing with thumbnails.
                            let image = crate::pdf::edit::render_edited(&bytes, password.as_deref(), req.page, &req.edits, req.scale).ok();
                            if worker_tx.send(RenderResult { page: req.page, version: req.version, image, thumb: false }).is_err() {
                                return;
                            }
                            repaint.request_repaint();
                        }
                        let image = doc.pages().get(i as PdfPageIndex).ok().and_then(|p| crate::pdf::render::render_page_fit(&p, 180, 0).ok());
                        if worker_tx.send(RenderResult { page: i, version: 0, image, thumb: true }).is_err() {
                            return;
                        }
                        repaint.request_repaint();
                    }
                }
                while let Ok(first) = worker_rx.recv() {
                    // Only the latest request per page matters.
                    let mut latest: HashMap<usize, RenderRequest> = HashMap::new();
                    latest.insert(first.page, first);
                    while let Ok(more) = worker_rx.try_recv() {
                        latest.insert(more.page, more);
                    }
                    for (_, req) in latest {
                        let image = crate::pdf::edit::render_edited(&bytes, password.as_deref(), req.page, &req.edits, req.scale).ok();
                        if worker_tx.send(RenderResult { page: req.page, version: req.version, image, thumb: false }).is_err() {
                            return;
                        }
                        repaint.request_repaint();
                    }
                }
            })
            .expect("editor render thread");
        self.tx = Some(tx);
        self.rx = Some(rx);
    }

    fn poll_renders(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        while let Ok(result) = rx.try_recv() {
            let Some(image) = result.image else { continue };
            let color = egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw());
            if result.thumb {
                self.thumbs.insert(result.page, ctx.load_texture(format!("ed-thumb-{}", result.page), color, egui::TextureOptions::LINEAR));
            } else if result.version == self.versions[result.page] {
                let scale = image.width() as f32 / self.pages[result.page].w.max(1.0);
                self.textures.insert(result.page, (result.version, scale, ctx.load_texture(format!("ed-page-{}", result.page), color, egui::TextureOptions::LINEAR)));
                self.pending.remove(&result.page);
            }
        }
    }

    fn request_render(&mut self, page: usize, scale: f32) {
        let version = self.versions[page];
        let have = self.textures.get(&page).map(|(v, s, _)| *v == version && (*s >= scale * 0.92 && *s <= scale * 2.2)).unwrap_or(false);
        if have || self.pending.get(&page) == Some(&version) {
            return;
        }
        if let Some(tx) = &self.tx {
            self.pending.insert(page, version);
            let _ = tx.send(RenderRequest { page, version, scale: scale.min(4.0), edits: self.edits[page].clone() });
        }
    }

    fn ensure_objects(&mut self, page: usize) {
        if self.objects[page].is_some() {
            return;
        }
        let objects = crate::engine::load(&self.bytes, self.password.as_deref())
            .ok()
            .and_then(|doc| doc.pages().get(page as PdfPageIndex).ok().map(|p| crate::pdf::edit::extract_objects(&p)))
            .unwrap_or_default();
        self.objects[page] = Some(objects);
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { items: self.items.clone(), edits: self.edits.clone() }
    }

    fn commit(&mut self, before: Snapshot) {
        let changed_pages: Vec<usize> = (0..self.pages.len()).filter(|i| before.edits[*i] != self.edits[*i]).collect();
        for p in changed_pages {
            self.versions[p] += 1;
        }
        self.undo.push(before);
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    fn restore(&mut self, snapshot: Snapshot) {
        for i in 0..self.pages.len() {
            if snapshot.edits[i] != self.edits[i] {
                self.versions[i] += 1;
            }
        }
        self.items = snapshot.items;
        self.edits = snapshot.edits;
        self.selection = Selection::None;
        self.editing = None;
        self.dirty = true;
    }

    fn undo(&mut self) {
        self.finish_editing();
        if let Some(previous) = self.undo.pop() {
            let current = self.snapshot();
            self.redo.push(current);
            self.restore(previous);
        }
    }

    fn redo(&mut self) {
        self.finish_editing();
        if let Some(next) = self.redo.pop() {
            let current = self.snapshot();
            self.undo.push(current);
            self.restore(next);
        }
    }

    fn edit_for(&mut self, index: usize) -> &mut ObjEdit {
        let list = &mut self.edits[self.page];
        if let Some(pos) = list.iter().position(|e| e.index == index) {
            &mut list[pos]
        } else {
            list.push(ObjEdit::new(index));
            list.last_mut().unwrap()
        }
    }

    fn current_edit(&self, index: usize) -> Option<&ObjEdit> {
        self.edits[self.page].iter().find(|e| e.index == index)
    }

    /// Where an existing object currently is (after moves/scales).
    fn existing_rect(&self, object: &ExistingObject) -> [f32; 4] {
        let mut r = object.rect;
        if let Some(edit) = self.current_edit(object.index) {
            r[2] *= edit.scale;
            r[3] *= edit.scale;
            r[0] += edit.dx;
            r[1] += edit.dy;
        }
        r
    }

    fn selected_items(&self) -> Vec<u64> {
        match &self.selection {
            Selection::Items(ids) => ids.clone(),
            _ => Vec::new(),
        }
    }

    fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.items[self.page].iter_mut().find(|i| i.id == id)
    }

    fn item(&self, id: u64) -> Option<&Item> {
        self.items[self.page].iter().find(|i| i.id == id)
    }

    fn finish_editing(&mut self) {
        match self.editing.take() {
            Some(Editing::Item(id)) => {
                let empty = self.item(id).map(|i| i.kind == ItemKind::Text && i.text.trim().is_empty()).unwrap_or(false);
                if empty {
                    self.items[self.page].retain(|i| i.id != id);
                    self.selection = Selection::None;
                } else if let Some(item) = self.item_mut(id) {
                    item.fit_text();
                }
            }
            Some(Editing::Existing { index, buffer }) => {
                let Some(object) = self.objects[self.page].as_ref().and_then(|o| o.iter().find(|o| o.index == index)).cloned() else { return };
                if let ExistingKind::Text { text, size, bold, italic, color, .. } = &object.kind {
                    let current = self.current_edit(index).and_then(|e| e.text.clone());
                    let shown = current.as_ref().map(|c| c.text.clone()).unwrap_or_else(|| text.clone());
                    if buffer != shown {
                        let before = self.snapshot();
                        let base = current.unwrap_or(TextChange { text: text.clone(), size: *size, color: *color, bold: *bold, italic: *italic });
                        let edit = self.edit_for(index);
                        if buffer.trim().is_empty() {
                            edit.deleted = true;
                        } else {
                            edit.text = Some(TextChange { text: buffer, ..base });
                        }
                        self.commit(before);
                    }
                }
            }
            None => {}
        }
    }

    fn set_tool(&mut self, tool: Tool, app: &mut App) {
        self.finish_editing();
        self.tool = tool;
        if tool != Tool::Select {
            self.selection = Selection::None;
        }
        match tool {
            Tool::Image => {
                if let Some(path) = crate::ui::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif"]).pick_file() {
                    match std::fs::read(&path).map_err(|e| anyhow::anyhow!(e)).and_then(EmbeddedImage::from_bytes) {
                        Ok(img) => self.pending_image = Some(img),
                        Err(e) => {
                            app.notify(format!("{e}"), ToastKind::Error);
                            self.tool = Tool::Select;
                        }
                    }
                } else if self.pending_image.is_none() {
                    self.tool = Tool::Select;
                }
            }
            Tool::Signature => {
                if self.signature.is_none() {
                    self.signature_dialog = Some(super::signature::SignatureDialog::new());
                }
            }
            _ => {}
        }
    }

    fn delete_selection(&mut self) {
        let before = self.snapshot();
        match self.selection.clone() {
            Selection::Items(ids) => {
                self.items[self.page].retain(|i| !ids.contains(&i.id));
            }
            Selection::Existing(index) => {
                self.edit_for(index).deleted = true;
            }
            Selection::None => return,
        }
        self.selection = Selection::None;
        self.commit(before);
    }

    fn duplicate_selection(&mut self) {
        let ids = self.selected_items();
        if ids.is_empty() {
            return;
        }
        let before = self.snapshot();
        let mut new_ids = Vec::new();
        for id in ids {
            if let Some(item) = self.item(id).cloned() {
                let mut copy = item;
                copy.id = crate::workspace::next_id();
                copy.translate(12.0, 12.0);
                new_ids.push(copy.id);
                self.items[self.page].push(copy);
            }
        }
        self.selection = Selection::Items(new_ids);
        self.commit(before);
    }

    fn nudge(&mut self, dx: f32, dy: f32) {
        let before = self.snapshot();
        match self.selection.clone() {
            Selection::Items(ids) => {
                for id in ids {
                    if let Some(item) = self.item_mut(id) {
                        item.translate(dx, dy);
                    }
                }
            }
            Selection::Existing(index) => {
                let e = self.edit_for(index);
                e.dx += dx;
                e.dy += dy;
            }
            Selection::None => return,
        }
        self.commit(before);
    }

    fn go_to(&mut self, page: usize) {
        self.finish_editing();
        self.page = page.min(self.pages.len().saturating_sub(1));
        self.selection = Selection::None;
    }

    // ---------------------------------------------------------------------------------------------------
    // UI

    pub fn show(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        if !self.is_open() {
            self.empty_state(ui, app);
            return;
        }
        self.start_worker(&ctx);
        self.poll_renders(&ctx);
        self.ensure_objects(self.page);
        self.keyboard(&ctx, app);
        self.toolbar(ui, app);
        self.tool_rail(ui, app);
        if self.show_thumbs {
            self.thumb_panel(ui);
        }
        if self.show_props {
            self.properties(ui, app);
        }
        self.status_bar(ui);
        let p = pal();
        egui::CentralPanel::default().frame(Frame::new().fill(p.canvas)).show(ui, |ui| self.canvas(ui, app));
        if let Some(dialog) = self.signature_dialog.as_mut() {
            match dialog.show(&ctx) {
                super::signature::Outcome::Open => {}
                super::signature::Outcome::Cancel => {
                    self.signature_dialog = None;
                    if self.signature.is_none() {
                        self.tool = Tool::Select;
                    }
                }
                super::signature::Outcome::Chosen(image) => {
                    self.signature = Some(image);
                    self.signature_dialog = None;
                    self.tool = Tool::Signature;
                }
            }
        }
    }

    fn empty_state(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().frame(Frame::new().fill(p.bg).inner_margin(Margin::same(40))).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width(620.0);
                widgets::empty_state(
                    ui,
                    Icon::FilePen,
                    "Edit PDF",
                    "Open a PDF to edit its existing text and images, add text, images and signatures, highlight, draw, stamp and annotate. The original file is never changed — you save a new copy.",
                );
                let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
                if widgets::drop_zone(ui, Icon::Pdf, "Drop a PDF here", "or click to choose a file", 130.0, hovering).clicked() {
                    if let Some(path) = crate::ui::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                        open_path(app, &ctx, path);
                    }
                }
                let pdfs: Vec<_> = app.ws.sources.iter().filter(|s| s.kind == crate::workspace::SourceKind::Pdf).cloned().collect();
                if !pdfs.is_empty() {
                    ui.add_space(12.0);
                    widgets::section_label(ui, "Or edit a PDF from your workspace");
                    for s in pdfs {
                        if widgets::button_ex(ui, Some(Icon::File), &s.name, Kind::Secondary, true).clicked() {
                            app.open_in_editor(&ctx, s.name.clone(), s.path.clone(), s.bytes.clone(), s.password.clone());
                        }
                    }
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        egui::Panel::top("editor-toolbar").exact_size(48.0).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::symmetric(10, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if widgets::icon_toggle(ui, Icon::Grid, "Page thumbnails", self.show_thumbs).clicked() {
                    self.show_thumbs = !self.show_thumbs;
                }
                ui.label(RichText::new(&self.name).font(theme::bold(13.5))).on_hover_text(self.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
                if self.dirty {
                    widgets::badge(ui, "Unsaved", p.warning);
                }
                ui.separator();
                if widgets::icon_button(ui, Icon::Undo, "Undo (Ctrl+Z)", !self.undo.is_empty()).clicked() {
                    self.undo();
                }
                if widgets::icon_button(ui, Icon::Redo, "Redo (Ctrl+Y)", !self.redo.is_empty()).clicked() {
                    self.redo();
                }
                ui.separator();
                if widgets::icon_button(ui, Icon::ChevronLeft, "Previous page (PgUp)", self.page > 0).clicked() {
                    self.go_to(self.page - 1);
                }
                let mut page_no = self.page + 1;
                if ui.add(egui::DragValue::new(&mut page_no).range(1..=self.pages.len()).speed(0.1)).changed() {
                    self.go_to(page_no - 1);
                }
                ui.label(RichText::new(format!("/ {}", self.pages.len())).color(p.weak));
                if widgets::icon_button(ui, Icon::ChevronRight, "Next page (PgDn)", self.page + 1 < self.pages.len()).clicked() {
                    self.go_to(self.page + 1);
                }
                ui.separator();
                if widgets::icon_button(ui, Icon::ZoomOut, "Zoom out (Ctrl -)", true).clicked() {
                    self.fit_width = false;
                    self.zoom = (self.zoom / 1.2).max(0.25);
                }
                ui.label(format!("{:.0}%", self.zoom * 100.0));
                if widgets::icon_button(ui, Icon::ZoomIn, "Zoom in (Ctrl +)", true).clicked() {
                    self.fit_width = false;
                    self.zoom = (self.zoom * 1.2).min(4.0);
                }
                if widgets::icon_toggle(ui, Icon::Fit, "Fit width", self.fit_width).clicked() {
                    self.fit_width = !self.fit_width;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_toggle(ui, Icon::Sliders, "Properties panel", self.show_props).clicked() {
                        self.show_props = !self.show_props;
                    }
                    if widgets::button_ex(ui, Some(Icon::Save), "Save as…", Kind::Primary, true).on_hover_text("Ctrl+S · saves a new PDF and leaves the original unchanged").clicked() {
                        self.save_as(&ctx, app);
                    }
                    if widgets::button_ex(ui, Some(Icon::FolderOpen), "Open", Kind::Secondary, true).clicked() {
                        if let Some(path) = crate::ui::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            open_path(app, &ctx, path);
                        }
                    }
                });
            });
        });
    }

    fn tool_rail(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        egui::Panel::left("editor-tools").exact_size(54.0).resizable(false).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::symmetric(9, 8))).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for (i, (tool, icon, label, hint)) in TOOLS.iter().enumerate() {
                if i == 3 || i == 7 || i == 11 {
                    ui.add_space(3.0);
                    ui.separator();
                    ui.add_space(3.0);
                }
                if widgets::icon_toggle(ui, *icon, &format!("{label}\n{hint}"), self.tool == *tool).clicked() {
                    self.set_tool(*tool, app);
                }
            }
        });
    }

    fn thumb_panel(&mut self, ui: &mut Ui) {
        let p = pal();
        egui::Panel::left("editor-thumbs").exact_size(150.0).resizable(false).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::symmetric(12, 10))).show(
            ui,
            |ui| {
                widgets::section_label(ui, "Pages");
                let mut go = None;
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for i in 0..self.pages.len() {
                        let info = &self.pages[i];
                        let w = ui.available_width() - 6.0;
                        let h = w * info.h / info.w.max(1.0);
                        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), h + 22.0), Sense::click());
                        let page_rect = Rect::from_min_size(rect.min + vec2(3.0, 0.0), vec2(w, h));
                        let active = i == self.page;
                        ui.painter().rect_filled(page_rect, CornerRadius::same(3), Color32::WHITE);
                        if let Some(t) = self.thumbs.get(&i) {
                            ui.painter().image(t.id(), page_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        let changed = !self.items[i].is_empty() || !self.edits[i].is_empty();
                        ui.painter().rect_stroke(
                            page_rect,
                            CornerRadius::same(3),
                            Stroke::new(
                                if active { 2.5 } else { 1.0 },
                                if active {
                                    p.accent
                                } else if response.hovered() {
                                    p.accent.gamma_multiply(0.5)
                                } else {
                                    p.border
                                },
                            ),
                            StrokeKind::Outside,
                        );
                        ui.painter().text(
                            pos2(rect.center().x, page_rect.bottom() + 11.0),
                            Align2::CENTER_CENTER,
                            format!("{}{}", i + 1, if changed { " •" } else { "" }),
                            theme::bold(11.5),
                            if active { p.accent_text } else { p.weak },
                        );
                        if response.clicked() {
                            go = Some(i);
                        }
                        ui.add_space(4.0);
                    }
                });
                if let Some(i) = go {
                    self.go_to(i);
                }
            },
        );
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let p = pal();
        egui::Panel::bottom("editor-status").exact_size(28.0).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::symmetric(12, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let hint = TOOLS.iter().find(|t| t.0 == self.tool).map(|t| t.3).unwrap_or("");
                let hint = if self.tool == Tool::Select { "Click text or an image to select it; double-click text to edit it. Drag to move, use the handles to resize." } else { hint };
                widgets::small(ui, hint);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let info = &self.pages[self.page];
                    widgets::small(ui, format!("{:.0} × {:.0} mm · page {} of {}", info.w / 72.0 * 25.4, info.h / 72.0 * 25.4, self.page + 1, self.pages.len()));
                });
            });
        });
    }

    fn properties(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        egui::Panel::right("editor-props").exact_size(270.0).resizable(false).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::same(14))).show(ui, |ui| {
            ui.spacing_mut().slider_width = 120.0;
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.selection.clone() {
                Selection::Items(ids) if ids.len() == 1 => self.item_properties(ui, ids[0]),
                Selection::Items(ids) if ids.len() > 1 => {
                    widgets::title(ui, &format!("{} items selected", ids.len()), 15.0);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if widgets::secondary(ui, Icon::Copy, "Duplicate").clicked() {
                            self.duplicate_selection();
                        }
                        if widgets::button_ex(ui, Some(Icon::Trash), "Delete", Kind::Danger, true).clicked() {
                            self.delete_selection();
                        }
                    });
                }
                Selection::Existing(index) => self.existing_properties(ui, index),
                _ => self.tool_properties(ui, app),
            });
        });
    }

    fn tool_properties(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let (_, icon, label, hint) = TOOLS.iter().find(|t| t.0 == self.tool).copied().unwrap();
        ui.horizontal(|ui| {
            icons::icon(ui, icon, 20.0, p.accent_text);
            widgets::title(ui, label.split(" (").next().unwrap_or(label), 15.0);
        });
        widgets::small(ui, hint);
        ui.add_space(8.0);
        match self.tool {
            Tool::Select => {
                widgets::weak(ui, "Nothing selected.");
                ui.add_space(6.0);
                let changes = self.items.iter().map(|v| v.len()).sum::<usize>() + self.edits.iter().map(|v| v.len()).sum::<usize>();
                widgets::small(ui, format!("{changes} change{} in this document.", if changes == 1 { "" } else { "s" }));
            }
            Tool::Text | Tool::Note => {
                font_controls(ui, &mut self.defaults.font, &mut self.defaults.size, &mut self.defaults.bold, &mut self.defaults.italic);
                color_row(ui, "Colour", &mut self.defaults.color);
            }
            Tool::Highlight => {
                color_row(ui, "Highlight colour", &mut self.defaults.highlight);
            }
            Tool::Stamp => {
                widgets::field(ui, "Stamp", |ui| {
                    let options: Vec<(String, String)> = STAMPS.iter().map(|s| (s.to_string(), s.to_string())).collect();
                    widgets::select(ui, "stamp", &mut self.stamp, &options, 200.0)
                });
                color_row(ui, "Colour", &mut self.defaults.color);
            }
            Tool::Image => {
                if self.pending_image.is_some() {
                    widgets::note(ui, Icon::Info, "Click the page to place the image.", p.accent);
                }
                if widgets::secondary(ui, Icon::Image, "Choose image…").clicked() {
                    self.set_tool(Tool::Image, app);
                }
            }
            Tool::Signature => {
                if let Some(sig) = &self.signature {
                    let key = 0u64;
                    let _ = key;
                    widgets::small(ui, format!("Signature ready ({}×{} px). Click the page to place it.", sig.width, sig.height));
                }
                if widgets::secondary(ui, Icon::Signature, "Choose or create signature…").clicked() {
                    self.signature_dialog = Some(super::signature::SignatureDialog::new());
                }
            }
            Tool::Whiteout => {
                widgets::note(ui, Icon::Alert, "Whiteout only covers content visually. The text underneath stays in the PDF — it is not secure redaction.", p.warning);
            }
            _ => {
                color_row(ui, "Colour", &mut self.defaults.color);
                widgets::field(ui, "Line width", |ui| ui.add(egui::Slider::new(&mut self.defaults.stroke_width, 0.5..=12.0).suffix(" pt")));
                if matches!(self.tool, Tool::Rect | Tool::Ellipse) {
                    let mut filled = self.defaults.fill.is_some();
                    if ui.checkbox(&mut filled, "Fill").changed() {
                        self.defaults.fill = if filled { Some([0xe8, 0xf0, 0xff]) } else { None };
                    }
                    if let Some(fill) = self.defaults.fill.as_mut() {
                        color_row(ui, "Fill colour", fill);
                    }
                }
            }
        }
    }

    fn item_properties(&mut self, ui: &mut Ui, id: u64) {
        let p = pal();
        let Some(mut item) = self.item(id).cloned() else { return };
        let original = item.clone();
        widgets::title(ui, item.kind.label(), 15.0);
        widgets::small(ui, format!("{:.0}, {:.0} pt · {:.0} × {:.0} pt", item.x, item.y, item.w, item.h));
        ui.add_space(8.0);
        if item.kind.has_text() {
            widgets::field(ui, "Text", |ui| ui.add(egui::TextEdit::multiline(&mut item.text).desired_rows(3).desired_width(f32::INFINITY)));
            if item.kind == ItemKind::Text {
                font_controls(ui, &mut item.font, &mut item.size, &mut item.bold, &mut item.italic);
            } else {
                widgets::field(ui, "Size", |ui| ui.add(egui::DragValue::new(&mut item.size).range(5.0..=96.0).suffix(" pt")));
            }
        }
        if item.kind == ItemKind::Stamp {
            let options: Vec<(String, String)> = STAMPS.iter().map(|s| (s.to_string(), s.to_string())).collect();
            widgets::field(ui, "Preset", |ui| widgets::select(ui, "stamp-item", &mut item.text, &options, 200.0));
        }
        if !matches!(item.kind, ItemKind::Image | ItemKind::Signature | ItemKind::Whiteout | ItemKind::Note) {
            color_row(ui, "Colour", &mut item.color);
        }
        if item.kind == ItemKind::Whiteout {
            let mut c = item.fill.unwrap_or([255, 255, 255]);
            if color_row(ui, "Cover colour", &mut c) {
                item.fill = Some(c);
            }
        }
        if matches!(item.kind, ItemKind::Draw | ItemKind::Line | ItemKind::Rect | ItemKind::Ellipse | ItemKind::Underline | ItemKind::Strike | ItemKind::Stamp) {
            widgets::field(ui, "Line width", |ui| ui.add(egui::Slider::new(&mut item.stroke_width, 0.5..=12.0).suffix(" pt")));
        }
        if matches!(item.kind, ItemKind::Rect | ItemKind::Ellipse) {
            let mut filled = item.fill.is_some();
            if ui.checkbox(&mut filled, "Fill").changed() {
                item.fill = if filled { Some([0xe8, 0xf0, 0xff]) } else { None };
            }
            if let Some(fill) = item.fill.as_mut() {
                color_row(ui, "Fill colour", fill);
            }
        }
        if !matches!(item.kind, ItemKind::Whiteout | ItemKind::Note) {
            widgets::field(ui, "Opacity", |ui| ui.add(egui::Slider::new(&mut item.opacity, 0.1..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))));
        }
        if item.kind == ItemKind::Whiteout {
            widgets::note(ui, Icon::Alert, "Not secure redaction: covered content remains in the file.", p.warning);
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if widgets::secondary(ui, Icon::Copy, "Duplicate").clicked() {
                self.duplicate_selection();
            }
            if widgets::button_ex(ui, Some(Icon::Trash), "Delete", Kind::Danger, true).clicked() {
                self.delete_selection();
                return;
            }
        });
        ui.horizontal(|ui| {
            if ui.small_button("Bring to front").clicked() {
                let before = self.snapshot();
                if let Some(pos) = self.items[self.page].iter().position(|i| i.id == id) {
                    let it = self.items[self.page].remove(pos);
                    self.items[self.page].push(it);
                    self.commit(before);
                }
            }
            if ui.small_button("Send to back").clicked() {
                let before = self.snapshot();
                if let Some(pos) = self.items[self.page].iter().position(|i| i.id == id) {
                    let it = self.items[self.page].remove(pos);
                    self.items[self.page].insert(0, it);
                    self.commit(before);
                }
            }
        });
        if item.text != original.text || item.size != original.size || item.font != original.font || item.bold != original.bold || item.italic != original.italic {
            item.fit_text();
        }
        if item != original {
            let before = self.snapshot();
            // Property tweaks merge into one undo step while the same item stays selected.
            let merge = self.undo.last().map(|last| last.items[self.page].iter().any(|i| i.id == id) && self.dirty).unwrap_or(false) && ui.ctx().input(|i| i.pointer.any_down() || i.focused);
            if let Some(slot) = self.item_mut(id) {
                *slot = item.clone();
            }
            if !merge {
                self.commit(before);
            } else {
                self.dirty = true;
            }
            if item.kind == ItemKind::Text {
                self.defaults.font = item.font;
                self.defaults.size = item.size;
                self.defaults.bold = item.bold;
                self.defaults.italic = item.italic;
                self.defaults.color = item.color;
            }
        }
    }

    fn existing_properties(&mut self, ui: &mut Ui, index: usize) {
        let p = pal();
        let Some(object) = self.objects[self.page].as_ref().and_then(|o| o.iter().find(|o| o.index == index)).cloned() else { return };
        let edit = self.current_edit(index).cloned().unwrap_or(ObjEdit::new(index));
        match &object.kind {
            ExistingKind::Text { text, size, font_name, bold, italic, color, .. } => {
                widgets::title(ui, "Existing text", 15.0);
                widgets::small(ui, format!("Font {font_name} · {size:.1} pt"));
                ui.add_space(8.0);
                let mut change = edit.text.clone().unwrap_or(TextChange { text: text.clone(), size: *size, color: *color, bold: *bold, italic: *italic });
                let before_change = change.clone();
                widgets::field(ui, "Text", |ui| ui.add(egui::TextEdit::multiline(&mut change.text).desired_rows(2).desired_width(f32::INFINITY)));
                ui.horizontal(|ui| {
                    ui.label("Size");
                    ui.add(egui::DragValue::new(&mut change.size).range(3.0..=200.0).speed(0.2).suffix(" pt"));
                    ui.toggle_value(&mut change.bold, RichText::new("B").strong());
                    ui.toggle_value(&mut change.italic, RichText::new("I").italics());
                });
                color_row(ui, "Colour", &mut change.color);
                if change != before_change {
                    let before = self.snapshot();
                    self.edit_for(index).text = Some(change);
                    let merge =
                        ui.ctx().input(|i| i.pointer.any_down() || i.focused) && self.undo.last().map(|u| u.edits[self.page].iter().any(|e| e.index == index && e.text.is_some())).unwrap_or(false);
                    if merge {
                        self.versions[self.page] += 1;
                        self.dirty = true;
                    } else {
                        self.commit(before);
                    }
                }
                widgets::small(ui, "The text is changed inside the PDF. If the original font can't show the new characters or style, a matching standard font is used.");
            }
            ExistingKind::Image { width, height } => {
                widgets::title(ui, "Existing image", 15.0);
                widgets::small(ui, format!("{width} × {height} px · shown at {:.0} × {:.0} pt", object.rect[2] * edit.scale, object.rect[3] * edit.scale));
                ui.add_space(8.0);
                let mut scale = edit.scale * 100.0;
                if widgets::field(ui, "Scale", |ui| ui.add(egui::Slider::new(&mut scale, 10.0..=300.0).suffix("%"))).changed() {
                    let before = self.snapshot();
                    self.edit_for(index).scale = scale / 100.0;
                    self.commit(before);
                }
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if (edit.dx != 0.0 || edit.dy != 0.0 || edit.scale != 1.0 || edit.text.is_some()) && widgets::secondary(ui, Icon::Undo, "Reset").clicked() {
                let before = self.snapshot();
                self.edits[self.page].retain(|e| e.index != index);
                self.commit(before);
            }
            if widgets::button_ex(ui, Some(Icon::Trash), "Delete", Kind::Danger, true).clicked() {
                self.delete_selection();
            }
        });
        let _ = p;
    }

    fn save_as(&mut self, ctx: &egui::Context, app: &mut App) {
        self.finish_editing();
        let stem = crate::util::clean_stem(&crate::util::file_stem(&self.name), "document");
        let dir = self.saved_to.as_ref().or(self.path.as_ref()).and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(crate::paths::documents_dir);
        let Some(target) = crate::ui::FileDialog::new().set_directory(dir).set_file_name(format!("{stem}-edited.pdf")).add_filter("PDF document", &["pdf"]).save_file() else { return };
        let target = if target.extension().is_none() { target.with_extension("pdf") } else { target };
        if Some(&target) == self.path.as_ref() {
            app.notify("Choose a new file name: Save As never overwrites the original PDF.", ToastKind::Info);
            return;
        }
        let bytes = self.bytes.clone();
        let password = self.password.clone();
        let edits = self.edits.clone();
        let items = self.items.clone();
        let title = crate::util::file_stem(&self.name);
        app.spawn(ctx, "Saving edited PDF", move |progress| {
            let raw = crate::pdf::edit::save(&bytes, password.as_deref(), &edits, &items, |i, n| progress.step(format!("Writing page {} of {n}", i + 1), i, n))?;
            progress.set("Finalizing");
            let finished = crate::pdf::secure::finalize(&raw, &crate::pdf::secure::FinalizeOptions { title: Some(title), optimize: true, ..Default::default() }).unwrap_or(raw);
            std::fs::write(&target, &finished).map_err(|e| anyhow::anyhow!("Could not save {}: {e}", target.display()))?;
            Ok(Box::new(move |app: &mut App| {
                if let Some(editor) = app.editor.as_mut() {
                    editor.dirty = false;
                    editor.saved_to = Some(target.clone());
                }
                app.history.add("Edited PDF", &target);
                app.notify_saved(format!("Saved {}.", target.display()), target.clone());
            }) as Apply)
        });
    }

    fn keyboard(&mut self, ctx: &egui::Context, app: &mut App) {
        if app.modal.is_some() || self.signature_dialog.is_some() || app.busy() {
            return;
        }
        let typing = self.editing.is_some() || ctx.memory(|m| m.focused().is_some());
        let pressed = |key: Key, mods: Modifiers| ctx.input_mut(|i| i.consume_key(mods, key));
        if pressed(Key::S, Modifiers::COMMAND) {
            self.save_as(ctx, app);
        }
        if typing {
            if pressed(Key::Escape, Modifiers::NONE) {
                self.finish_editing();
                ctx.memory_mut(|m| m.request_focus(egui::Id::NULL));
            }
            return;
        }
        if pressed(Key::Z, Modifiers::COMMAND) {
            self.undo();
        }
        if pressed(Key::Y, Modifiers::COMMAND) || pressed(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT) {
            self.redo();
        }
        if pressed(Key::D, Modifiers::COMMAND) {
            self.duplicate_selection();
        }
        if pressed(Key::Delete, Modifiers::NONE) || pressed(Key::Backspace, Modifiers::NONE) {
            self.delete_selection();
        }
        if pressed(Key::Escape, Modifiers::NONE) {
            self.selection = Selection::None;
            self.tool = Tool::Select;
        }
        if pressed(Key::V, Modifiers::NONE) {
            self.set_tool(Tool::Select, app);
        }
        if pressed(Key::T, Modifiers::NONE) {
            self.set_tool(Tool::Text, app);
        }
        if pressed(Key::I, Modifiers::NONE) {
            self.set_tool(Tool::Image, app);
        }
        if pressed(Key::PageDown, Modifiers::NONE) && self.page + 1 < self.pages.len() {
            self.go_to(self.page + 1);
        }
        if pressed(Key::PageUp, Modifiers::NONE) && self.page > 0 {
            self.go_to(self.page - 1);
        }
        if pressed(Key::Plus, Modifiers::COMMAND) || pressed(Key::Equals, Modifiers::COMMAND) {
            self.fit_width = false;
            self.zoom = (self.zoom * 1.2).min(4.0);
        }
        if pressed(Key::Minus, Modifiers::COMMAND) {
            self.fit_width = false;
            self.zoom = (self.zoom / 1.2).max(0.25);
        }
        if self.selection != Selection::None {
            let big = ctx.input(|i| i.modifiers.shift);
            let step = if big { 10.0 } else { 1.0 };
            for (key, dx, dy) in [(Key::ArrowLeft, -step, 0.0), (Key::ArrowRight, step, 0.0), (Key::ArrowUp, 0.0, -step), (Key::ArrowDown, 0.0, step)] {
                if pressed(key, Modifiers::NONE) || pressed(key, Modifiers::SHIFT) {
                    self.nudge(dx, dy);
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Canvas

    fn canvas(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        let info = self.pages[self.page].clone();
        let avail = ui.available_size();
        if self.fit_width {
            self.zoom = ((avail.x - 80.0) / (info.w * PT_TO_PX)).clamp(0.25, 4.0);
        }
        // Ctrl + wheel zoom.
        let zoom_delta = ctx.input(|i| i.zoom_delta());
        if (zoom_delta - 1.0).abs() > 0.001 && ui.rect_contains_pointer(ui.max_rect()) {
            self.fit_width = false;
            self.zoom = (self.zoom * zoom_delta).clamp(0.25, 4.0);
        }
        let scale = self.zoom * PT_TO_PX;
        let pixels = scale * ctx.pixels_per_point();
        self.request_render(self.page, pixels);
        let rulers = app.prefs.editor_rulers;
        let ruler = if rulers { 18.0 } else { 0.0 };
        let page_size = vec2(info.w * scale, info.h * scale);
        let content = vec2(page_size.x + 80.0 + ruler, page_size.y + 80.0 + ruler);
        ScrollArea::both().auto_shrink([false, false]).id_salt(("editor-canvas", self.page)).show(ui, |ui| {
            let size = vec2(content.x.max(avail.x), content.y.max(avail.y));
            let (area, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = pos2(area.center().x - page_size.x / 2.0 + ruler / 2.0, area.top() + 40.0 + ruler);
            let page_rect = Rect::from_min_size(origin, page_size);
            let painter = ui.painter_at(area);
            painter.rect_filled(page_rect.translate(vec2(0.0, 3.0)).expand(1.0), CornerRadius::same(2), Color32::from_black_alpha(if p.dark { 120 } else { 40 }));
            painter.rect_filled(page_rect, CornerRadius::ZERO, Color32::WHITE);
            if let Some((_, _, texture)) = self.textures.get(&self.page) {
                painter.image(texture.id(), page_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            } else {
                painter.text(page_rect.center(), Align2::CENTER_CENTER, "Rendering page…", FontId::proportional(14.0), p.weak);
            }
            if rulers {
                draw_rulers(&painter, page_rect, scale, ruler);
            }
            let to_screen = |x: f32, y: f32| pos2(origin.x + x * scale, origin.y + y * scale);
            let to_page = |pos: Pos2| [((pos.x - origin.x) / scale), ((pos.y - origin.y) / scale)];

            // Hover highlight for existing objects when using the Edit tool.
            let pointer = ctx.input(|i| i.pointer.hover_pos());
            let objects = self.objects[self.page].clone().unwrap_or_default();
            if self.tool == Tool::Select && self.drag.is_none() {
                if let Some(pos) = pointer.filter(|p| page_rect.contains(*p)) {
                    let pt = to_page(pos);
                    if self.hit_item(pt).is_none() {
                        if let Some(object) = self.hit_existing(&objects, pt) {
                            let r = self.existing_rect(object);
                            painter.rect_stroke(
                                Rect::from_min_size(to_screen(r[0], r[1]), vec2(r[2] * scale, r[3] * scale)).expand(2.0),
                                CornerRadius::same(2),
                                Stroke::new(1.0, p.accent.gamma_multiply(0.7)),
                                StrokeKind::Outside,
                            );
                            ctx.set_cursor_icon(if matches!(object.kind, ExistingKind::Text { .. }) { egui::CursorIcon::Text } else { egui::CursorIcon::Move });
                        }
                    }
                }
            }

            // New items.
            for item in self.items[self.page].clone() {
                let editing_this = matches!(self.editing, Some(Editing::Item(id)) if id == item.id);
                self.paint_item(&painter, &ctx, &item, origin, scale, editing_this);
            }
            if let Some(Drag::Create { item, .. }) = &self.drag {
                let item = item.clone();
                self.paint_item(&painter, &ctx, &item, origin, scale, false);
            }
            if let Some(Drag::Marquee { start, current }) = &self.drag {
                let r = Rect::from_two_pos(to_screen(start[0], start[1]), to_screen(current[0], current[1]));
                painter.rect(r, CornerRadius::ZERO, p.accent.gamma_multiply(0.08), Stroke::new(1.0, p.accent), StrokeKind::Inside);
            }

            // Selection chrome.
            let mut handles: Vec<(usize, Rect)> = Vec::new();
            match self.selection.clone() {
                Selection::Items(ids) => {
                    for id in &ids {
                        if let Some(item) = self.item(*id) {
                            let r = Rect::from_min_size(to_screen(item.x, item.y), vec2(item.w * scale, item.h * scale)).expand(3.0);
                            painter.extend(Shape::dashed_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], Stroke::new(1.2, p.accent), 5.0, 3.0));
                            if ids.len() == 1 && !matches!(self.editing, Some(Editing::Item(_))) {
                                handles = handle_rects(r);
                                for (_, h) in &handles {
                                    painter.rect(*h, CornerRadius::same(2), Color32::WHITE, Stroke::new(1.2, p.accent), StrokeKind::Inside);
                                }
                            }
                        }
                    }
                }
                Selection::Existing(index) => {
                    if let Some(object) = objects.iter().find(|o| o.index == index) {
                        let r = self.existing_rect(object);
                        let rect = Rect::from_min_size(to_screen(r[0], r[1]), vec2(r[2] * scale, r[3] * scale)).expand(3.0);
                        painter.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.5, p.accent), StrokeKind::Outside);
                        if matches!(object.kind, ExistingKind::Image { .. }) {
                            handles = vec![(4, Rect::from_center_size(rect.right_bottom(), Vec2::splat(9.0)))];
                            painter.rect(handles[0].1, CornerRadius::same(2), Color32::WHITE, Stroke::new(1.2, p.accent), StrokeKind::Inside);
                        }
                    }
                }
                Selection::None => {}
            }
            for (vertical, at) in &self.guides {
                let (a, b) = if *vertical { (to_screen(*at, 0.0), to_screen(*at, info.h)) } else { (to_screen(0.0, *at), to_screen(info.w, *at)) };
                painter.line_segment([a, b], Stroke::new(1.0, Color32::from_rgb(0xe0, 0x3e, 0x8c)));
            }

            // Inline text editors.
            self.inline_editor(ui, &objects, origin, scale);

            // Pointer interaction over the page.
            let response = ui.interact(page_rect.expand(30.0), egui::Id::unique(("editor-surface", self.page)), Sense::click_and_drag());
            if self.tool == Tool::Draw || (self.tool != Tool::Select && self.tool != Tool::Signature && self.tool != Tool::Image) {
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }
            self.interact(&response, &ctx, app, &objects, &handles, origin, scale, info.w, info.h);
        });
    }

    fn paint_item(&mut self, painter: &egui::Painter, ctx: &egui::Context, item: &Item, origin: Pos2, scale: f32, editing: bool) {
        let to_screen = |x: f32, y: f32| pos2(origin.x + x * scale, origin.y + y * scale);
        let rect = Rect::from_min_size(to_screen(item.x, item.y), vec2(item.w * scale, item.h * scale));
        let alpha = item.opacity.clamp(0.0, 1.0);
        let c = Color32::from_rgb(item.color[0], item.color[1], item.color[2]).gamma_multiply(alpha);
        let stroke = Stroke::new((item.stroke_width * scale).max(1.0), c);
        match item.kind {
            ItemKind::Text => {
                if editing {
                    return;
                }
                let family = font_family(item.font, item.bold, item.italic);
                for (i, line) in item.lines().iter().enumerate() {
                    let pos = to_screen(item.x, item.y + i as f32 * item.size * crate::pdf::edit::LINE_HEIGHT);
                    painter.text(pos + vec2(0.0, item.size * scale * 0.08), Align2::LEFT_TOP, line, FontId::new(item.size * scale, family.clone()), c);
                }
            }
            ItemKind::Image | ItemKind::Signature => {
                if let Some(image) = &item.image {
                    let texture = self.item_textures.entry(item.id).or_insert_with(|| {
                        let decoded = image::load_from_memory(&image.bytes).map(|i| i.thumbnail(1600, 1600).to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
                        ctx.load_texture(
                            format!("item-{}", item.id),
                            egui::ColorImage::from_rgba_unmultiplied([decoded.width() as usize, decoded.height() as usize], decoded.as_raw()),
                            egui::TextureOptions::LINEAR,
                        )
                    });
                    painter.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(alpha));
                }
            }
            ItemKind::Highlight => {
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(item.color[0], item.color[1], item.color[2]).gamma_multiply(alpha * 0.85));
            }
            ItemKind::Whiteout => {
                let f = item.fill.unwrap_or([255, 255, 255]);
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(f[0], f[1], f[2]));
            }
            ItemKind::Underline => {
                painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
            }
            ItemKind::Strike => {
                painter.line_segment([rect.left_center(), rect.right_center()], stroke);
            }
            ItemKind::Line => {
                if let [a, b, ..] = item.points.as_slice() {
                    painter.line_segment([to_screen(a[0], a[1]), to_screen(b[0], b[1])], stroke);
                }
            }
            ItemKind::Draw => {
                let pts: Vec<Pos2> = item.points.iter().map(|p| to_screen(p[0], p[1])).collect();
                painter.add(Shape::line(pts, stroke));
            }
            ItemKind::Rect => {
                if let Some(f) = item.fill {
                    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(f[0], f[1], f[2]).gamma_multiply(alpha));
                }
                painter.rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Middle);
            }
            ItemKind::Ellipse => {
                let fill = item.fill.map(|f| Color32::from_rgb(f[0], f[1], f[2]).gamma_multiply(alpha)).unwrap_or(Color32::TRANSPARENT);
                painter.add(Shape::ellipse_filled(rect.center(), rect.size() / 2.0, fill));
                painter.add(Shape::ellipse_stroke(rect.center(), rect.size() / 2.0, stroke));
            }
            ItemKind::Stamp | ItemKind::Note => {
                let (fill, border, text_color, family) = if item.kind == ItemKind::Note {
                    (Color32::from_rgb(0xff, 0xf3, 0xb0), Stroke::new(1.0, Color32::from_rgb(0xd9, 0xb8, 0x3b)), Color32::from_rgb(0x55, 0x46, 0x1a), FontFamily::Name(theme::PDF_SANS.into()))
                } else {
                    (Color32::TRANSPARENT, Stroke::new((item.stroke_width.max(1.5) * scale).max(1.0), c), c, FontFamily::Name(theme::PDF_SANS_BOLD.into()))
                };
                painter.rect(rect, CornerRadius::ZERO, fill, border, StrokeKind::Middle);
                if editing {
                    return;
                }
                let lines = item.lines();
                let block = lines.len() as f32 * item.size * crate::pdf::edit::LINE_HEIGHT;
                for (i, line) in lines.iter().enumerate() {
                    let (bold, font) = if item.kind == ItemKind::Stamp { (true, FontChoice::Sans) } else { (false, FontChoice::Sans) };
                    let lw = crate::pdf::edit::measure(line, font, bold, false, item.size);
                    let x = if item.kind == ItemKind::Stamp { item.x + (item.w - lw) / 2.0 } else { item.x + 6.0 };
                    let top = if item.kind == ItemKind::Stamp { item.y + (item.h - block) / 2.0 } else { item.y + 5.0 };
                    painter.text(
                        to_screen(x, top + i as f32 * item.size * crate::pdf::edit::LINE_HEIGHT) + vec2(0.0, item.size * scale * 0.08),
                        Align2::LEFT_TOP,
                        line,
                        FontId::new(item.size * scale, family.clone()),
                        text_color,
                    );
                }
            }
        }
    }

    fn hit_item(&self, pt: [f32; 2]) -> Option<u64> {
        let tol = 3.0;
        self.items[self.page].iter().rev().find(|i| pt[0] >= i.x - tol && pt[0] <= i.x + i.w + tol && pt[1] >= i.y - tol && pt[1] <= i.y + i.h + tol).map(|i| i.id)
    }

    fn hit_existing<'a>(&self, objects: &'a [ExistingObject], pt: [f32; 2]) -> Option<&'a ExistingObject> {
        let edits = &self.edits[self.page];
        objects
            .iter()
            .filter(|o| !edits.iter().any(|e| e.index == o.index && e.deleted))
            .filter(|o| {
                let r = self.existing_rect(o);
                pt[0] >= r[0] - 1.5 && pt[0] <= r[0] + r[2] + 1.5 && pt[1] >= r[1] - 1.5 && pt[1] <= r[1] + r[3] + 1.5
            })
            // Prefer text, then the smallest object (so text on top of a background image wins).
            .min_by(|a, b| {
                let ka = matches!(a.kind, ExistingKind::Text { .. });
                let kb = matches!(b.kind, ExistingKind::Text { .. });
                kb.cmp(&ka).then((a.rect[2] * a.rect[3]).total_cmp(&(b.rect[2] * b.rect[3])))
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn interact(&mut self, response: &egui::Response, ctx: &egui::Context, app: &mut App, objects: &[ExistingObject], handles: &[(usize, Rect)], origin: Pos2, scale: f32, page_w: f32, page_h: f32) {
        let to_page = |pos: Pos2| [((pos.x - origin.x) / scale), ((pos.y - origin.y) / scale)];
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let shift = ctx.input(|i| i.modifiers.shift);
        let alt = ctx.input(|i| i.modifiers.alt);
        let snap_on = app.prefs.editor_snap && !alt;

        // Double-click: edit text.
        if response.double_clicked() && self.tool == Tool::Select {
            if let Some(pos) = pointer {
                let pt = to_page(pos);
                if let Some(id) = self.hit_item(pt) {
                    if self.item(id).map(|i| i.kind.has_text()).unwrap_or(false) {
                        self.selection = Selection::Items(vec![id]);
                        self.editing = Some(Editing::Item(id));
                    }
                } else if let Some(object) = self.hit_existing(objects, pt) {
                    if let ExistingKind::Text { text, .. } = &object.kind {
                        let current = self.current_edit(object.index).and_then(|e| e.text.as_ref().map(|t| t.text.clone())).unwrap_or_else(|| text.clone());
                        self.selection = Selection::Existing(object.index);
                        self.editing = Some(Editing::Existing { index: object.index, buffer: current });
                    }
                }
            }
            return;
        }

        if response.drag_started() || (response.clicked() && self.drag.is_none()) {
            let Some(pos) = ctx.input(|i| i.pointer.press_origin()).or(pointer) else { return };
            let pt = to_page(pos);
            if self.editing.is_some() {
                self.finish_editing();
                if response.clicked() {
                    return;
                }
            }
            let before = self.snapshot();
            match self.tool {
                Tool::Select => {
                    // Handles first.
                    if let Some((handle, _)) = handles.iter().find(|(_, r)| r.expand(3.0).contains(pos)) {
                        match self.selection.clone() {
                            Selection::Items(ids) if ids.len() == 1 => {
                                if let Some(item) = self.item(ids[0]) {
                                    let aspect = matches!(item.kind, ItemKind::Image | ItemKind::Signature).then(|| item.w / item.h.max(0.01));
                                    self.drag = Some(Drag::Resize { handle: *handle, id: item.id, rect0: item.rect(), points0: item.points.clone(), before, aspect });
                                }
                            }
                            Selection::Existing(index) => {
                                if let Some(object) = objects.iter().find(|o| o.index == index) {
                                    let scale0 = self.current_edit(index).map(|e| e.scale).unwrap_or(1.0);
                                    self.drag = Some(Drag::ResizeExisting { index, rect0: self.existing_rect(object), scale0, before });
                                }
                            }
                            _ => {}
                        }
                        return;
                    }
                    if let Some(id) = self.hit_item(pt) {
                        let mut ids = self.selected_items();
                        if shift {
                            if let Some(pos) = ids.iter().position(|x| *x == id) {
                                ids.remove(pos);
                            } else {
                                ids.push(id);
                            }
                        } else if !ids.contains(&id) {
                            ids = vec![id];
                        }
                        self.selection = if ids.is_empty() { Selection::None } else { Selection::Items(ids.clone()) };
                        if response.drag_started() {
                            let origin_state = ids.iter().filter_map(|i| self.item(*i).map(|it| (it.id, it.rect(), it.points.clone()))).collect();
                            self.drag = Some(Drag::Move { start: pos, origin: origin_state, before });
                        }
                    } else if let Some(object) = self.hit_existing(objects, pt) {
                        self.selection = Selection::Existing(object.index);
                        if response.drag_started() {
                            let (dx0, dy0) = self.current_edit(object.index).map(|e| (e.dx, e.dy)).unwrap_or((0.0, 0.0));
                            self.drag = Some(Drag::MoveExisting { start: pos, index: object.index, dx0, dy0, before });
                        }
                    } else {
                        self.selection = Selection::None;
                        if response.drag_started() {
                            self.drag = Some(Drag::Marquee { start: pt, current: pt });
                        }
                    }
                }
                Tool::Text | Tool::Note | Tool::Stamp | Tool::Image | Tool::Signature if response.clicked() => {
                    let item = self.new_click_item(pt);
                    if let Some(mut item) = item {
                        item.x = item.x.clamp(0.0, (page_w - item.w).max(0.0));
                        item.y = item.y.clamp(0.0, (page_h - item.h).max(0.0));
                        let id = item.id;
                        let kind = item.kind;
                        self.items[self.page].push(item);
                        self.selection = Selection::Items(vec![id]);
                        if kind == ItemKind::Text || kind == ItemKind::Note {
                            self.editing = Some(Editing::Item(id));
                        }
                        self.commit(before);
                        if !matches!(kind, ItemKind::Text) {
                            self.tool = Tool::Select;
                        }
                    }
                }
                tool => {
                    if response.drag_started() {
                        let kind = match tool {
                            Tool::Highlight => ItemKind::Highlight,
                            Tool::Underline => ItemKind::Underline,
                            Tool::Strike => ItemKind::Strike,
                            Tool::Draw => ItemKind::Draw,
                            Tool::Rect => ItemKind::Rect,
                            Tool::Ellipse => ItemKind::Ellipse,
                            Tool::Line => ItemKind::Line,
                            Tool::Whiteout => ItemKind::Whiteout,
                            Tool::Text => ItemKind::Text,
                            _ => return,
                        };
                        let mut item = Item::new(kind, pt[0], pt[1], 0.2, 0.2);
                        item.color = if kind == ItemKind::Highlight { self.defaults.highlight } else { self.defaults.color };
                        item.opacity = if kind == ItemKind::Highlight { 0.4 } else { self.defaults.opacity };
                        item.stroke_width = self.defaults.stroke_width;
                        item.fill = if matches!(kind, ItemKind::Rect | ItemKind::Ellipse) { self.defaults.fill } else { None };
                        if matches!(kind, ItemKind::Draw) {
                            item.points = vec![pt];
                        }
                        if kind == ItemKind::Line {
                            item.points = vec![pt, pt];
                        }
                        if kind == ItemKind::Text {
                            self.apply_text_defaults(&mut item);
                        }
                        self.drag = Some(Drag::Create { start: pt, item, before });
                    }
                }
            }
        }

        if response.dragged() {
            let Some(pos) = pointer else { return };
            let pt = to_page(pos);
            self.guides.clear();
            let threshold = 5.0 / scale.max(0.1);
            match self.drag.as_mut() {
                Some(Drag::Move { start, origin: origin_state, .. }) => {
                    let mut dx = (pos.x - start.x) / scale;
                    let mut dy = (pos.y - start.y) / scale;
                    if snap_on && origin_state.len() == 1 {
                        let r0 = origin_state[0].1;
                        let moving = [r0[0] + dx, r0[1] + dy, r0[2], r0[3]];
                        let others: Vec<[f32; 4]> = self.items[self.page].iter().filter(|i| i.id != origin_state[0].0).map(|i| i.rect()).collect();
                        let (sx, sy, guides) = snap(moving, &others, page_w, page_h, threshold);
                        dx += sx;
                        dy += sy;
                        self.guides = guides;
                    }
                    let state = origin_state.clone();
                    for (id, rect, points) in state {
                        if let Some(item) = self.items[self.page].iter_mut().find(|i| i.id == id) {
                            item.x = rect[0] + dx;
                            item.y = rect[1] + dy;
                            item.points = points.iter().map(|p| [p[0] + dx, p[1] + dy]).collect();
                        }
                    }
                }
                Some(Drag::MoveExisting { start, index, dx0, dy0, .. }) => {
                    let (index, dx0, dy0, start) = (*index, *dx0, *dy0, *start);
                    let e = self.edit_for(index);
                    e.dx = dx0 + (pos.x - start.x) / scale;
                    e.dy = dy0 + (pos.y - start.y) / scale;
                }
                Some(Drag::Resize { handle, id, rect0, points0, aspect, .. }) => {
                    let (handle, id, rect0, points0, aspect) = (*handle, *id, *rect0, points0.clone(), *aspect);
                    let mut r = resize_rect(rect0, handle, pt, aspect.filter(|_| !shift).or(if shift { Some(rect0[2] / rect0[3].max(0.01)) } else { None }));
                    r[2] = r[2].max(4.0);
                    r[3] = r[3].max(4.0);
                    if let Some(item) = self.items[self.page].iter_mut().find(|i| i.id == id) {
                        item.x = rect0[0];
                        item.y = rect0[1];
                        item.w = rect0[2];
                        item.h = rect0[3];
                        item.points = points0;
                        item.set_rect(r);
                        if item.kind == ItemKind::Text {
                            item.wrap = true;
                            item.fit_text();
                        }
                    }
                }
                Some(Drag::ResizeExisting { index, rect0, scale0, .. }) => {
                    let (index, rect0, scale0) = (*index, *rect0, *scale0);
                    let w = (pt[0] - rect0[0]).max(4.0);
                    let factor = w / rect0[2].max(0.1);
                    self.edit_for(index).scale = (scale0 * factor).clamp(0.05, 10.0);
                }
                Some(Drag::Create { start, item, .. }) => {
                    let start = *start;
                    match item.kind {
                        ItemKind::Draw => {
                            if item.points.last().map(|l| (l[0] - pt[0]).abs() + (l[1] - pt[1]).abs() > 0.8 / scale.max(0.1) * 2.0).unwrap_or(true) {
                                item.points.push(pt);
                            }
                            item.update_bounds_from_points();
                        }
                        ItemKind::Line => {
                            let mut end = pt;
                            if shift {
                                if (end[0] - start[0]).abs() > (end[1] - start[1]).abs() {
                                    end[1] = start[1];
                                } else {
                                    end[0] = start[0];
                                }
                            }
                            item.points = vec![start, end];
                            item.update_bounds_from_points();
                        }
                        _ => {
                            item.x = start[0].min(pt[0]);
                            item.y = start[1].min(pt[1]);
                            item.w = (pt[0] - start[0]).abs().max(0.2);
                            item.h = (pt[1] - start[1]).abs().max(0.2);
                        }
                    }
                }
                Some(Drag::Marquee { current, .. }) => *current = pt,
                None => {}
            }
        }

        if response.drag_stopped() {
            self.guides.clear();
            match self.drag.take() {
                Some(Drag::Move { before, .. }) | Some(Drag::MoveExisting { before, .. }) | Some(Drag::Resize { before, .. }) | Some(Drag::ResizeExisting { before, .. }) => {
                    if before.items != self.items || before.edits != self.edits {
                        self.commit(before);
                    }
                }
                Some(Drag::Create { mut item, before, .. }) => {
                    let big_enough = match item.kind {
                        ItemKind::Draw => item.points.len() > 1,
                        ItemKind::Line => item.points.len() == 2 && (item.points[0][0] - item.points[1][0]).abs() + (item.points[0][1] - item.points[1][1]).abs() > 2.0,
                        _ => item.w > 2.0 || item.h > 2.0,
                    };
                    if big_enough {
                        match item.kind {
                            ItemKind::Highlight => item.h = item.h.max(8.0),
                            ItemKind::Underline | ItemKind::Strike => item.h = item.h.max(2.0),
                            ItemKind::Text => {
                                item.wrap = item.w > 24.0;
                                item.fit_text();
                            }
                            _ => {}
                        }
                        let id = item.id;
                        let kind = item.kind;
                        self.items[self.page].push(item);
                        self.selection = Selection::Items(vec![id]);
                        if kind == ItemKind::Text {
                            self.editing = Some(Editing::Item(id));
                        }
                        self.commit(before);
                    }
                }
                Some(Drag::Marquee { start, current }) => {
                    let (x0, x1) = (start[0].min(current[0]), start[0].max(current[0]));
                    let (y0, y1) = (start[1].min(current[1]), start[1].max(current[1]));
                    let ids: Vec<u64> = self.items[self.page].iter().filter(|i| i.x >= x0 && i.y >= y0 && i.x + i.w <= x1 && i.y + i.h <= y1).map(|i| i.id).collect();
                    self.selection = if ids.is_empty() { Selection::None } else { Selection::Items(ids) };
                }
                None => {}
            }
        }
    }

    fn apply_text_defaults(&self, item: &mut Item) {
        item.font = self.defaults.font;
        item.size = self.defaults.size;
        item.bold = self.defaults.bold;
        item.italic = self.defaults.italic;
        item.color = self.defaults.color;
    }

    fn new_click_item(&mut self, pt: [f32; 2]) -> Option<Item> {
        match self.tool {
            Tool::Text => {
                let mut item = Item::new(ItemKind::Text, pt[0], pt[1] - self.defaults.size * 0.6, 0.0, 0.0);
                self.apply_text_defaults(&mut item);
                item.fit_text();
                Some(item)
            }
            Tool::Note => {
                let mut item = Item::new(ItemKind::Note, pt[0], pt[1], 160.0, 100.0);
                item.size = 11.0;
                Some(item)
            }
            Tool::Stamp => {
                let mut item = Item::new(ItemKind::Stamp, pt[0] - 75.0, pt[1] - 20.0, 150.0, 40.0);
                item.text = self.stamp.clone();
                item.size = 18.0;
                item.color = if self.defaults.color == Defaults::default().color { [0xb4, 0x23, 0x2a] } else { self.defaults.color };
                item.stroke_width = 2.0;
                let w = crate::pdf::edit::measure(&item.text, FontChoice::Sans, true, false, item.size) + 30.0;
                item.w = w.max(110.0);
                item.x = pt[0] - item.w / 2.0;
                Some(item)
            }
            Tool::Image | Tool::Signature => {
                let image = if self.tool == Tool::Image { self.pending_image.clone()? } else { self.signature.clone()? };
                let max = if self.tool == Tool::Signature { 160.0 } else { 220.0 };
                let (w, h) = (image.width as f32 * 0.75, image.height as f32 * 0.75);
                let k = (max / w.max(h)).min(1.0);
                let mut item = Item::new(if self.tool == Tool::Image { ItemKind::Image } else { ItemKind::Signature }, pt[0] - w * k / 2.0, pt[1] - h * k / 2.0, w * k, h * k);
                item.image = Some(image);
                Some(item)
            }
            _ => None,
        }
    }

    fn inline_editor(&mut self, ui: &mut Ui, objects: &[ExistingObject], origin: Pos2, scale: f32) {
        let to_screen = |x: f32, y: f32| pos2(origin.x + x * scale, origin.y + y * scale);
        match &mut self.editing {
            Some(Editing::Item(id)) => {
                let id = *id;
                let Some(item) = self.items[self.page].iter().find(|i| i.id == id).cloned() else {
                    self.editing = None;
                    return;
                };
                let (family, color, pad) = match item.kind {
                    ItemKind::Note => (FontFamily::Name(theme::PDF_SANS.into()), Color32::from_rgb(0x55, 0x46, 0x1a), 5.0),
                    ItemKind::Stamp => (FontFamily::Name(theme::PDF_SANS_BOLD.into()), Color32::from_rgb(item.color[0], item.color[1], item.color[2]), 4.0),
                    _ => (font_family(item.font, item.bold, item.italic), Color32::from_rgb(item.color[0], item.color[1], item.color[2]), 0.0),
                };
                let width = if item.kind == ItemKind::Text { (if item.wrap { item.w } else { item.w.max(160.0) }) * scale } else { (item.w - 12.0).max(20.0) * scale };
                let rect = Rect::from_min_size(to_screen(item.x + pad, item.y + pad), vec2(width + 10.0, (item.h.max(item.size * 1.3)) * scale + 6.0));
                let mut text = item.text.clone();
                let edit = egui::TextEdit::multiline(&mut text)
                    .id(egui::Id::unique(("inline-item", id)))
                    .font(FontId::new(item.size * scale, family))
                    .text_color(color)
                    .frame(Frame::NONE)
                    .background_color(Color32::from_white_alpha(170))
                    .desired_width(width)
                    .margin(Margin::ZERO);
                let response = ui.put(rect, edit);
                if !response.has_focus() && !response.lost_focus() {
                    response.request_focus();
                }
                if text != item.text {
                    if let Some(slot) = self.item_mut(id) {
                        slot.text = text;
                        slot.fit_text();
                    }
                    self.dirty = true;
                }
                if response.lost_focus() && !ui.input(|i| i.pointer.any_down()) {
                    self.finish_editing();
                }
            }
            Some(Editing::Existing { index, buffer }) => {
                let index = *index;
                let Some(object) = objects.iter().find(|o| o.index == index) else {
                    self.editing = None;
                    return;
                };
                let ExistingKind::Text { size, serif, mono, bold, italic, color, .. } = object.kind.clone() else {
                    self.editing = None;
                    return;
                };
                let mut r = object.rect;
                if let Some(e) = self.edits[self.page].iter().find(|e| e.index == index) {
                    r[0] += e.dx;
                    r[1] += e.dy;
                }
                let font = if mono {
                    FontChoice::Mono
                } else if serif {
                    FontChoice::Serif
                } else {
                    FontChoice::Sans
                };
                let family = font_family(font, bold, italic);
                let screen = Rect::from_min_size(to_screen(r[0], r[1]), vec2((r[2] * 1.4 + 60.0) * scale, r[3].max(size * 1.2) * scale + 4.0));
                ui.painter().rect_filled(Rect::from_min_size(to_screen(r[0], r[1]), vec2(r[2] * scale, r[3] * scale)).expand(2.0), CornerRadius::ZERO, Color32::WHITE);
                let edit = egui::TextEdit::singleline(buffer)
                    .id(egui::Id::unique(("inline-existing", index)))
                    .font(FontId::new(size * scale, family))
                    .text_color(Color32::from_rgb(color[0], color[1], color[2]))
                    .frame(Frame::NONE)
                    .background_color(Color32::from_white_alpha(235))
                    .desired_width(screen.width())
                    .margin(Margin::ZERO);
                let response = ui.put(screen, edit);
                if !response.has_focus() && !response.lost_focus() {
                    response.request_focus();
                }
                if response.lost_focus() {
                    self.finish_editing();
                }
            }
            None => {}
        }
    }
}

fn open_path(app: &mut App, ctx: &egui::Context, path: PathBuf) {
    match std::fs::read(&path) {
        Ok(bytes) => {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            match crate::pdf::probe(&bytes, None) {
                Ok(_) => app.open_in_editor(ctx, name, Some(path), Arc::new(bytes), None),
                Err(e) if crate::engine::is_password_error(&e) => {
                    app.notify("This PDF is password protected. Add it to the page workspace first to unlock it, then open it in Edit PDF.", ToastKind::Info)
                }
                Err(e) => app.notify(e.to_string(), ToastKind::Error),
            }
        }
        Err(e) => app.notify(format!("Could not read the file: {e}"), ToastKind::Error),
    }
}

fn font_family(font: FontChoice, bold: bool, italic: bool) -> FontFamily {
    let name = match (font, bold, italic) {
        (FontChoice::Serif, true, _) => theme::PDF_SERIF_BOLD,
        (FontChoice::Serif, false, _) => theme::PDF_SERIF,
        (FontChoice::Mono, _, _) => return FontFamily::Monospace,
        (FontChoice::Sans, true, true) => theme::PDF_SANS_BOLD_ITALIC,
        (FontChoice::Sans, true, false) => theme::PDF_SANS_BOLD,
        (FontChoice::Sans, false, true) => theme::PDF_SANS_ITALIC,
        (FontChoice::Sans, false, false) => theme::PDF_SANS,
    };
    FontFamily::Name(name.into())
}

fn font_controls(ui: &mut Ui, font: &mut FontChoice, size: &mut f32, bold: &mut bool, italic: &mut bool) {
    widgets::field(ui, "Font", |ui| {
        let options: Vec<(FontChoice, String)> = [FontChoice::Sans, FontChoice::Serif, FontChoice::Mono].iter().map(|f| (*f, f.label().to_string())).collect();
        widgets::select(ui, "font-choice", font, &options, 220.0)
    });
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("font-size").selected_text(format!("{size} pt")).width(80.0).show_ui(ui, |ui| {
            for s in SIZES {
                ui.selectable_value(size, s, format!("{s} pt"));
            }
        });
        ui.add(egui::DragValue::new(size).range(4.0..=200.0).speed(0.2));
        ui.toggle_value(bold, RichText::new(" B ").strong()).on_hover_text("Bold");
        ui.toggle_value(italic, RichText::new(" I ").italics()).on_hover_text("Italic");
    });
}

fn color_row(ui: &mut Ui, label: &str, rgb: &mut [u8; 3]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        changed |= widgets::color_edit(ui, rgb);
        for preset in [[0x1c, 0x20, 0x2e], [0xb4, 0x23, 0x2a], [0x17, 0x5c, 0xd3], [0x17, 0x84, 0x5b], [0xff, 0xe0, 0x3d], [0xff, 0xff, 0xff]] {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
            ui.painter().circle(rect.center(), 7.0, Color32::from_rgb(preset[0], preset[1], preset[2]), Stroke::new(1.0, pal().border));
            if response.clicked() {
                *rgb = preset;
                changed = true;
            }
        }
    });
    changed
}

fn handle_rects(r: Rect) -> Vec<(usize, Rect)> {
    let s = Vec2::splat(9.0);
    vec![
        (0, Rect::from_center_size(r.left_top(), s)),
        (1, Rect::from_center_size(r.center_top(), s)),
        (2, Rect::from_center_size(r.right_top(), s)),
        (3, Rect::from_center_size(r.right_center(), s)),
        (4, Rect::from_center_size(r.right_bottom(), s)),
        (5, Rect::from_center_size(r.center_bottom(), s)),
        (6, Rect::from_center_size(r.left_bottom(), s)),
        (7, Rect::from_center_size(r.left_center(), s)),
    ]
}

/// New rectangle when dragging handle `h` (0 = top-left, clockwise) to `pt`.
fn resize_rect(r: [f32; 4], h: usize, pt: [f32; 2], aspect: Option<f32>) -> [f32; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (r[0], r[1], r[0] + r[2], r[1] + r[3]);
    match h {
        0 => {
            x0 = pt[0];
            y0 = pt[1];
        }
        1 => y0 = pt[1],
        2 => {
            x1 = pt[0];
            y0 = pt[1];
        }
        3 => x1 = pt[0],
        4 => {
            x1 = pt[0];
            y1 = pt[1];
        }
        5 => y1 = pt[1],
        6 => {
            x0 = pt[0];
            y1 = pt[1];
        }
        _ => x0 = pt[0],
    }
    let mut out = [x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()];
    if let Some(a) = aspect.filter(|_| matches!(h, 0 | 2 | 4 | 6)) {
        let h_from_w = out[2] / a.max(0.01);
        if matches!(h, 0 | 2) {
            out[1] = r[1] + r[3] - h_from_w;
        }
        out[3] = h_from_w;
        if matches!(h, 0 | 6) {
            out[0] = r[0] + r[2] - out[2];
        }
    }
    out
}

/// Snaps a moving rectangle to page edges/centre and other items. Returns (dx, dy, guides).
fn snap(r: [f32; 4], others: &[[f32; 4]], page_w: f32, page_h: f32, threshold: f32) -> (f32, f32, Vec<(bool, f32)>) {
    let xs = [r[0], r[0] + r[2] / 2.0, r[0] + r[2]];
    let ys = [r[1], r[1] + r[3] / 2.0, r[1] + r[3]];
    let mut targets_x = vec![0.0, page_w / 2.0, page_w];
    let mut targets_y = vec![0.0, page_h / 2.0, page_h];
    for o in others {
        targets_x.extend([o[0], o[0] + o[2] / 2.0, o[0] + o[2]]);
        targets_y.extend([o[1], o[1] + o[3] / 2.0, o[1] + o[3]]);
    }
    let best = |values: &[f32], targets: &[f32]| -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32)> = None;
        for v in values {
            for t in targets {
                let d = t - v;
                if d.abs() <= threshold && best.map(|b| d.abs() < b.0.abs()).unwrap_or(true) {
                    best = Some((d, *t));
                }
            }
        }
        best
    };
    let mut guides = Vec::new();
    let dx = best(&xs, &targets_x).map(|(d, t)| {
        guides.push((true, t));
        d
    });
    let dy = best(&ys, &targets_y).map(|(d, t)| {
        guides.push((false, t));
        d
    });
    (dx.unwrap_or(0.0), dy.unwrap_or(0.0), guides)
}

fn draw_rulers(painter: &egui::Painter, page: Rect, scale: f32, size: f32) {
    let p = pal();
    let top = Rect::from_min_max(pos2(page.left(), page.top() - size - 4.0), pos2(page.right(), page.top() - 4.0));
    let left = Rect::from_min_max(pos2(page.left() - size - 4.0, page.top()), pos2(page.left() - 4.0, page.bottom()));
    painter.rect_filled(top, CornerRadius::same(3), p.surface);
    painter.rect_filled(left, CornerRadius::same(3), p.surface);
    let mm = 72.0 / 25.4 * scale;
    let step = if mm < 2.0 { 10 } else { 5 };
    let mut i = 0;
    while (i as f32) * mm <= page.width() {
        let x = page.left() + i as f32 * mm;
        let len = if i % 10 == 0 { size * 0.7 } else { size * 0.35 };
        painter.line_segment([pos2(x, top.bottom()), pos2(x, top.bottom() - len)], Stroke::new(1.0, p.weak.gamma_multiply(0.7)));
        if i % 50 == 0 && i > 0 {
            painter.text(pos2(x + 2.0, top.top() + 1.0), Align2::LEFT_TOP, format!("{}", i / 10), FontId::proportional(9.0), p.weak);
        }
        i += step;
    }
    let mut i = 0;
    while (i as f32) * mm <= page.height() {
        let y = page.top() + i as f32 * mm;
        let len = if i % 10 == 0 { size * 0.7 } else { size * 0.35 };
        painter.line_segment([pos2(left.right(), y), pos2(left.right() - len, y)], Stroke::new(1.0, p.weak.gamma_multiply(0.7)));
        if i % 50 == 0 && i > 0 {
            painter.text(pos2(left.left() + 1.0, y + 2.0), Align2::LEFT_TOP, format!("{}", i / 10), FontId::proportional(9.0), p.weak);
        }
        i += step;
    }
}
