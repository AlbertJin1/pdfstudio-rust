//! Edit PDF tab: the document as a scrolling column of pages with existing content editable in place, new
//! items on top, page thumbnails, a format panel, find and replace, undo/redo and saving to a new file.

mod canvas;
mod find;
mod panels;
mod render;
pub(crate) mod text;
mod thumbs;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, Frame, Key, Margin, Modifiers, Pos2, Stroke, TextureHandle, Ui, Vec2, vec2};

use super::anim;
use super::app::{App, ToastKind};
use super::icons::Icon;
use super::jobs::Apply;
use super::theme::{self, pal};
use super::widgets::{self, Kind};
use crate::pdf::edit::{EmbeddedImage, ExistingKind, ExistingObject, FontChoice, Item, ItemKind, ObjEdit, PageObjects, Placement, Style, TextAlign, TextChange, edited_rect};
use crate::pdf::geometry::PageFrame;
use crate::pdf::pages::PageSlot;
use crate::workspace::next_id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Hand,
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

const TOOLS: [(Tool, Icon, &str, &str); 15] = [
    (Tool::Select, Icon::Pointer, "Edit (V)", "Click text to edit it. Drag anything to move it. Right-click for more"),
    (Tool::Hand, Icon::Hand, "Hand (H)", "Drag to scroll the pages. Hold Space for this in any tool"),
    (Tool::Text, Icon::Type, "Add text (T)", "Click to type, or drag to draw a text box"),
    (Tool::Image, Icon::Image, "Add image (I)", "Choose an image, then click the page to place it"),
    (Tool::Signature, Icon::Signature, "Signature", "Pick or create a signature, then click the page"),
    (Tool::Highlight, Icon::Highlighter, "Highlight", "Drag across text to highlight it"),
    (Tool::Underline, Icon::Underline, "Underline", "Drag across text to underline it"),
    (Tool::Strike, Icon::Strike, "Strikeout", "Drag across text to strike it through"),
    (Tool::Draw, Icon::Pencil, "Freehand", "Draw on the page with your pointer"),
    (Tool::Rect, Icon::Square, "Rectangle", "Drag to draw a rectangle. Shift keeps it square"),
    (Tool::Ellipse, Icon::Circle, "Oval", "Drag to draw an oval. Shift keeps it round"),
    (Tool::Line, Icon::Line, "Line", "Drag to draw a line. Shift keeps it straight"),
    (Tool::Whiteout, Icon::Eraser, "Whiteout", "Cover content with white. This is not secure redaction"),
    (Tool::Stamp, Icon::Stamp, "Stamp", "Place a status stamp"),
    (Tool::Note, Icon::Note, "Note", "Place a yellow comment note"),
];

pub const STAMPS: [&str; 6] = ["APPROVED", "DRAFT", "CONFIDENTIAL", "RECEIVED", "PAID", "REVIEWED"];
const PT_TO_PX: f32 = 96.0 / 72.0;
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 6.0;

/// File content the pages refer to. Replaced as a whole when pages are inserted or merged into it.
struct Source {
    bytes: Vec<u8>,
    password: Option<String>,
}

#[derive(Clone)]
struct PageData {
    /// Stays with the page while it is moved around.
    uid: u64,
    slot: PageSlot,
    /// Changes whenever the page looks different; pictures of the page are kept per version.
    version: u64,
    w: f32,
    h: f32,
    items: Vec<Item>,
    edits: Vec<ObjEdit>,
    objects: Option<Arc<PageObjects>>,
}

impl PageData {
    fn new(slot: PageSlot, w: f32, h: f32) -> Self {
        let objects = matches!(slot, PageSlot::Blank { .. }).then(Default::default);
        PageData { uid: next_id(), slot, version: next_id(), w, h, items: Vec::new(), edits: Vec::new(), objects }
    }

    fn edit(&self, index: usize) -> Option<&ObjEdit> {
        self.edits.iter().find(|e| e.index == index)
    }

    fn edit_mut(&mut self, index: usize) -> &mut ObjEdit {
        let at = self.edits.iter().position(|e| e.index == index).unwrap_or_else(|| {
            self.edits.push(ObjEdit::new(index));
            self.edits.len() - 1
        });
        &mut self.edits[at]
    }

    fn object(&self, index: usize) -> Option<&ExistingObject> {
        self.objects.as_ref()?.get(index)
    }

    /// Paragraph text as it is now, with changes applied.
    fn text_of(&self, index: usize) -> Option<TextChange> {
        let block = self.object(index)?.text()?;
        Some(self.edit(index).and_then(|e| e.text.clone()).unwrap_or_else(|| block.change()))
    }

    fn rect(&self, target: Target) -> Option<[f32; 4]> {
        match target {
            Target::Item(id) => self.items.iter().find(|i| i.id == id).map(|i| i.rect()),
            Target::Object(index) => Some(edited_rect(self.objects.as_ref()?, self.object(index)?, self.edit(index))),
        }
    }

    fn touched(&self) -> bool {
        !self.items.is_empty() || self.edits.iter().any(|e| !e.is_noop())
    }
}

/// Something that can be selected: a new item, or content that was already on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Item(u64),
    Object(usize),
}

#[derive(Clone)]
struct Snapshot {
    source: Arc<Source>,
    pages: Vec<PageData>,
}

/// Do both hold the same pages with the same changes?
fn same_pages(a: &[PageData], b: &[PageData]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.uid == b.uid && a.version == b.version && a.items == b.items)
}

enum Drag {
    Move { start: [f32; 2], from: Vec<(Target, [f32; 4])>, moved: [f32; 2], before: Snapshot },
    Resize { handle: usize, target: Target, rect0: [f32; 4], item0: Option<Item>, edit0: Option<ObjEdit>, aspect: Option<f32>, before: Snapshot },
    Create { start: [f32; 2], item: Item },
    /// Highlight, underline or strikeout following the words of the text.
    Markup { start: [f32; 2], end: [f32; 2] },
    Marquee { start: [f32; 2], current: [f32; 2], keep: Vec<Target> },
    Pan { offset: Vec2, start: Pos2 },
    Crop { handle: usize, start: [f32; 2], rect0: [f32; 4] },
}

/// Text being edited in place.
struct Editing {
    target: Target,
    /// The text as it was when editing began.
    opened: TextChange,
    /// The page as it was: stays on screen until something is typed.
    still: Option<render::Picture>,
    change: TextChange,
    /// Characters selected in the text, or the caret position.
    selected: std::ops::Range<usize>,
    /// Style for what is typed next, set by using the format controls without a selection.
    typing: Option<Style>,
    /// Where the caret goes once the text has been laid out.
    caret: Option<Pos2>,
    before: Snapshot,
}

struct Crop {
    target: Target,
    whole: [f32; 4],
    rect: [f32; 4],
}

/// A picture of content that is being moved, shown until the page itself has been drawn again.
struct Ghost {
    uid: u64,
    texture: TextureHandle,
    /// Object and the part of the old page picture that shows it.
    pieces: Vec<(usize, [f32; 4])>,
    page_size: [f32; 2],
    until: Option<u64>,
}

#[derive(Clone)]
enum Clip {
    Item(Item),
}

#[derive(Clone)]
struct Defaults {
    color: [u8; 3],
    highlight: [u8; 3],
    stroke_width: f32,
    size: f32,
    font: FontChoice,
    bold: bool,
    italic: bool,
    align: TextAlign,
    fill: Option<[u8; 3]>,
    stamp: String,
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            color: [0x1c, 0x20, 0x2e],
            highlight: [0xff, 0xe0, 0x3d],
            stroke_width: 1.5,
            size: 14.0,
            font: FontChoice::Sans,
            bold: false,
            italic: false,
            align: TextAlign::Left,
            fill: None,
            stamp: STAMPS[0].into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Fit {
    None,
    Width,
    Page,
}

pub struct Editor {
    pub name: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    /// The pages as they were opened or last saved.
    clean: Vec<PageData>,
    source: Arc<Source>,
    pages: Vec<PageData>,
    /// Page that is being worked on, and the page mostly in view.
    page: usize,
    viewed: usize,
    zoom: f32,
    fit: Fit,
    tool: Tool,
    selection: Vec<Target>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Last mergeable change and when it was made: dragging a slider is one undo step.
    merge: Option<(String, f64)>,
    drag: Option<Drag>,
    editing: Option<Editing>,
    crop: Option<Crop>,
    /// Content left out of the page picture because it is drawn live: page, objects, version of that picture.
    hidden: Option<(u64, Vec<usize>, u64)>,
    ghost: Option<Ghost>,
    render: render::Renderer,
    item_textures: HashMap<u64, TextureHandle>,
    /// Picture of the page whose items are being drawn, and the page size.
    below: Option<(egui::TextureId, Vec2)>,
    defaults: Defaults,
    clip: Vec<Clip>,
    pending_image: Option<Arc<EmbeddedImage>>,
    signature: Option<Arc<EmbeddedImage>>,
    signature_dialog: Option<super::signature::SignatureDialog>,
    guides: Vec<(bool, f32)>,
    saved_to: Option<PathBuf>,
    view: canvas::View,
    find: Option<find::Find>,
    thumbs: thumbs::Thumbs,
    /// Goes up with every change, so derived results know when they are out of date.
    epoch: u64,
}

impl Editor {
    pub fn empty() -> Self {
        Editor {
            name: String::new(),
            path: None,
            dirty: false,
            clean: Vec::new(),
            source: Arc::new(Source { bytes: Vec::new(), password: None }),
            pages: Vec::new(),
            page: 0,
            viewed: 0,
            zoom: 1.0,
            fit: Fit::Width,
            tool: Tool::Select,
            selection: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            merge: None,
            drag: None,
            editing: None,
            crop: None,
            hidden: None,
            ghost: None,
            render: Default::default(),
            item_textures: HashMap::new(),
            below: None,
            defaults: Defaults::default(),
            clip: Vec::new(),
            pending_image: None,
            signature: None,
            signature_dialog: None,
            guides: Vec::new(),
            saved_to: None,
            view: Default::default(),
            find: None,
            thumbs: Default::default(),
            epoch: 0,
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
        let sizes = page_sizes(&bytes, password.as_deref())?;
        if sizes.is_empty() {
            anyhow::bail!("This PDF has no pages.");
        }
        let mut editor = Editor::empty();
        editor.name = name;
        editor.path = path;
        editor.source = Arc::new(Source { bytes: Arc::unwrap_or_clone(bytes), password });
        editor.pages = sizes.iter().enumerate().map(|(i, (w, h))| PageData::new(PageSlot::keep(i), *w, *h)).collect();
        editor.clean = editor.pages.clone();
        Ok(editor)
    }

    // ---------------------------------------------------------------------------------------------------
    // Changes and undo

    fn cur(&self) -> &PageData {
        &self.pages[self.page]
    }

    fn cur_mut(&mut self) -> &mut PageData {
        &mut self.pages[self.page]
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { source: self.source.clone(), pages: self.pages.clone() }
    }

    /// Records a change that was just made; `before` is the state it started from.
    fn commit(&mut self, before: Snapshot) {
        self.refresh_versions(&before);
        self.undo.push(before);
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.merge = None;
        self.dirty = true;
        self.epoch += 1;
    }

    fn refresh_versions(&mut self, before: &Snapshot) {
        for page in &mut self.pages {
            let old = before.pages.iter().find(|p| p.uid == page.uid);
            if old.is_some_and(|old| old.edits != page.edits && old.version == page.version) {
                page.version = next_id();
            }
        }
    }

    /// Like [`Self::commit`], but keeps adding to the last undo step while the same control is being used.
    fn commit_merged(&mut self, before: Snapshot, key: &str, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let same = self.merge.as_ref().is_some_and(|(k, at)| k == key && (now - at < 0.9 || ctx.input(|i| i.pointer.any_down())));
        if same {
            self.refresh_versions(&before);
            self.dirty = true;
            self.epoch += 1;
        } else {
            self.commit(before);
        }
        self.merge = Some((key.to_string(), now));
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.source = snapshot.source;
        self.pages = snapshot.pages;
        self.page = self.page.min(self.pages.len() - 1);
        self.selection.clear();
        self.editing = None;
        self.crop = None;
        self.hidden = None;
        self.ghost = None;
        self.merge = None;
        self.dirty = !same_pages(&self.pages, &self.clean);
        self.epoch += 1;
    }

    fn undo(&mut self) {
        self.finish_editing();
        if let Some(previous) = self.undo.pop() {
            self.redo.push(self.snapshot());
            self.restore(previous);
        }
    }

    fn redo(&mut self) {
        self.finish_editing();
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.snapshot());
            self.restore(next);
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Selection

    /// The untouched picture of a page whose text is open for typing but has not been changed.
    fn still(&self, uid: u64) -> Option<&render::Picture> {
        let editing = self.editing.as_ref().filter(|e| e.change == e.opened && self.cur().uid == uid)?;
        editing.still.as_ref()
    }

    /// Where something is right now, including text that is still being typed.
    fn live_rect(&self, target: Target) -> Option<[f32; 4]> {
        let page = self.cur();
        if let (Some(editing), Target::Object(index)) = (self.editing.as_ref().filter(|e| e.target == target), target) {
            let mut r = crate::pdf::blocks::bounds(page.objects.as_ref()?, page.object(index)?.text()?, Some(&editing.change));
            if let Some(edit) = page.edit(index) {
                r[0] += edit.dx;
                r[1] += edit.dy;
            }
            return Some(r);
        }
        page.rect(target)
    }

    fn item(&self, id: u64) -> Option<&Item> {
        self.cur().items.iter().find(|i| i.id == id)
    }

    fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.cur_mut().items.iter_mut().find(|i| i.id == id)
    }

    fn select_page(&mut self, page: usize) {
        if page != self.page {
            self.finish_editing();
            self.crop = None;
            self.selection.clear();
            self.page = page;
        }
    }

    fn set_tool(&mut self, tool: Tool, app: &mut App) {
        self.finish_editing();
        self.crop = None;
        self.tool = tool;
        if tool != Tool::Select {
            self.selection.clear();
        }
        match tool {
            Tool::Image => match pick_image() {
                Some(Ok(image)) => self.pending_image = Some(image),
                Some(Err(e)) => {
                    app.notify(e.to_string(), ToastKind::Error);
                    self.tool = Tool::Select;
                }
                None => self.tool = Tool::Select,
            },
            Tool::Signature if self.signature.is_none() => self.signature_dialog = Some(super::signature::SignatureDialog::new()),
            _ => {}
        }
    }

    fn move_target(&mut self, target: Target, dx: f32, dy: f32) {
        match target {
            Target::Item(id) => {
                if let Some(item) = self.item_mut(id) {
                    item.translate(dx, dy);
                }
            }
            Target::Object(index) => {
                let edit = self.cur_mut().edit_mut(index);
                edit.dx += dx;
                edit.dy += dy;
            }
        }
    }

    fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let before = self.snapshot();
        for target in std::mem::take(&mut self.selection) {
            match target {
                Target::Item(id) => self.cur_mut().items.retain(|i| i.id != id),
                Target::Object(index) => self.cur_mut().edit_mut(index).deleted = true,
            }
        }
        self.editing = None;
        self.commit(before);
    }

    /// The selection as items that can be placed anywhere. Existing content becomes a new item.
    fn as_items(&self) -> anyhow::Result<Vec<Item>> {
        let page = self.cur();
        let mut out = Vec::new();
        for target in &self.selection {
            match target {
                Target::Item(id) => out.extend(page.items.iter().find(|i| i.id == *id).cloned()),
                Target::Object(index) => {
                    let (Some(object), Some(rect), Some(objects)) = (page.object(*index), page.rect(*target), &page.objects) else { continue };
                    match &object.kind {
                        ExistingKind::Text(_) => {
                            let change = page.text_of(*index).expect("a paragraph");
                            let Some(style) = change.rich.style_at(0) else { continue };
                            let mut item = Item::new(ItemKind::Text, rect[0], rect[1], rect[2], rect[3]);
                            (item.font, item.bold, item.italic) = objects.substitute(&style);
                            item.size = style.size;
                            item.color = style.color;
                            item.text = change.rich.plain();
                            item.align = if change.align == TextAlign::Justify { TextAlign::Left } else { change.align };
                            item.leading = change.leading;
                            item.wrap = change.width.is_some();
                            item.fit_text();
                            out.push(item);
                        }
                        ExistingKind::Image { .. } => {
                            let mut item = Item::new(ItemKind::Image, rect[0], rect[1], rect[2], rect[3]);
                            item.image = Some(self.image_of(*target)?);
                            out.push(item);
                        }
                        ExistingKind::Shape => {}
                    }
                }
            }
        }
        Ok(out)
    }

    fn add_items(&mut self, items: Vec<Item>, offset: f32) {
        if items.is_empty() {
            return;
        }
        let before = self.snapshot();
        self.selection.clear();
        for mut item in items {
            item.id = next_id();
            item.translate(offset, offset);
            self.selection.push(Target::Item(item.id));
            self.cur_mut().items.push(item);
        }
        self.tool = Tool::Select;
        self.commit(before);
    }

    fn duplicate(&mut self, app: &mut App) {
        match self.as_items() {
            Ok(items) => self.add_items(items, 12.0),
            Err(e) => app.notify(e.to_string(), ToastKind::Error),
        }
    }

    fn copy(&mut self, ctx: &egui::Context, app: &mut App) {
        let items = match self.as_items() {
            Ok(items) if !items.is_empty() => items,
            Ok(_) => return,
            Err(e) => return app.notify(e.to_string(), ToastKind::Error),
        };
        let text: Vec<&str> = items.iter().filter(|i| i.kind.has_text()).map(|i| i.text.as_str()).collect();
        if !text.is_empty() {
            ctx.copy_text(text.join("\n"));
        } else if let Some(decoded) = items.iter().find_map(|i| i.image.as_ref()).and_then(|i| image::load_from_memory(&i.bytes).ok()) {
            ctx.copy_image(color_image(&decoded.to_rgba8()));
        } else {
            ctx.copy_text(items[0].kind.label().to_string());
        }
        self.clip = items.into_iter().map(Clip::Item).collect();
    }

    fn paste_clip(&mut self) {
        let items = self.clip.iter().map(|Clip::Item(item)| item.clone()).collect();
        self.add_items(items, 14.0);
    }

    fn clipboard_events(&mut self, ctx: &egui::Context, app: &mut App) {
        for event in ctx.input(|i| i.events.clone()) {
            match event {
                egui::Event::Copy => self.copy(ctx, app),
                egui::Event::Cut => {
                    self.copy(ctx, app);
                    self.delete_selection();
                }
                egui::Event::Paste(text) => {
                    let own: Vec<&str> = self.clip.iter().map(|Clip::Item(i)| if i.kind.has_text() { i.text.as_str() } else { "" }).filter(|t| !t.is_empty()).collect();
                    let first = self.clip.first().map(|Clip::Item(i)| i.kind.label());
                    if !self.clip.is_empty() && (own.join("\n") == text || own.is_empty() && first == Some(text.as_str())) {
                        self.paste_clip();
                    } else {
                        let mut item = Item::new(ItemKind::Text, 72.0, 72.0, 0.0, 0.0);
                        self.apply_text_defaults(&mut item);
                        item.text = text;
                        item.fit_text();
                        if item.w > self.cur().w - 144.0 {
                            item.w = (self.cur().w - 144.0).max(80.0);
                            item.wrap = true;
                            item.fit_text();
                        }
                        self.place_in_view(&mut item);
                        self.add_items(vec![item], 0.0);
                    }
                }
                egui::Event::PasteImage(picture) => {
                    let same = |Clip::Item(i): &Clip| i.image.as_ref().is_some_and(|m| [m.width as usize, m.height as usize] == picture.size);
                    if self.clip.iter().any(same) {
                        self.paste_clip();
                        continue;
                    }
                    let pixels: Vec<u8> = picture.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
                    if let Some(rgba) = image::RgbaImage::from_raw(picture.size[0] as u32, picture.size[1] as u32, pixels) {
                        let mut item = self.image_item(ItemKind::Image, EmbeddedImage::from_rgba(&rgba), [0.0, 0.0]);
                        self.place_in_view(&mut item);
                        self.add_items(vec![item], 0.0);
                    }
                }
                _ => {}
            }
        }
    }

    fn image_item(&self, kind: ItemKind, image: Arc<EmbeddedImage>, centre: [f32; 2]) -> Item {
        let max = if kind == ItemKind::Signature { 160.0 } else { (self.cur().w * 0.5).max(120.0) };
        let (w, h) = (image.width as f32 * 0.75, image.height as f32 * 0.75);
        let k = (max / w.max(h)).min(1.0);
        let mut item = Item::new(kind, centre[0] - w * k / 2.0, centre[1] - h * k / 2.0, w * k, h * k);
        item.image = Some(image);
        item
    }

    /// Centres something that came from the keyboard in the visible part of the page.
    fn place_in_view(&mut self, item: &mut Item) {
        self.page = self.viewed.min(self.pages.len() - 1);
        let page = self.cur();
        let seen = self.view.visible(self.page).unwrap_or([0.0, 0.0, page.w, page.h]);
        item.x = (seen[0] + (seen[2] - item.w) / 2.0).clamp(0.0, (page.w - item.w).max(0.0));
        item.y = (seen[1] + (seen[3] - item.h) / 3.0).clamp(0.0, (page.h - item.h).max(0.0));
    }

    fn reorder(&mut self, front: bool) {
        let before = self.snapshot();
        let selection = self.selection.clone();
        let page = self.cur_mut();
        let (chosen, mut rest): (Vec<Item>, Vec<Item>) = std::mem::take(&mut page.items).into_iter().partition(|i| selection.contains(&Target::Item(i.id)));
        page.items = if front {
            rest.extend(chosen);
            rest
        } else {
            chosen.into_iter().chain(rest).collect()
        };
        for target in &selection {
            if let Target::Object(index) = target {
                page.edit_mut(*index).order = if front { 1 } else { -1 };
            }
        }
        self.commit(before);
    }

    /// Lines things up with each other, or a single thing with the page.
    fn align(&mut self, horizontal: bool, at: f32) {
        let rects: Vec<(Target, [f32; 4])> = self.selection.iter().filter_map(|t| Some((*t, self.cur().rect(*t)?))).collect();
        let frame = if rects.len() > 1 { union(rects.iter().map(|r| r.1)) } else { [0.0, 0.0, self.cur().w, self.cur().h] };
        let before = self.snapshot();
        for (target, r) in rects {
            if horizontal {
                self.move_target(target, frame[0] + (frame[2] - r[2]) * at - r[0], 0.0);
            } else {
                self.move_target(target, 0.0, frame[1] + (frame[3] - r[3]) * at - r[1]);
            }
        }
        self.commit(before);
    }

    /// Equal gaps between three or more things.
    fn distribute(&mut self, horizontal: bool) {
        let k = usize::from(!horizontal);
        let mut rects: Vec<(Target, [f32; 4])> = self.selection.iter().filter_map(|t| Some((*t, self.cur().rect(*t)?))).collect();
        rects.sort_by(|a, b| a.1[k].total_cmp(&b.1[k]));
        let frame = union(rects.iter().map(|r| r.1));
        let gap = (frame[k + 2] - rects.iter().map(|r| r.1[k + 2]).sum::<f32>()) / (rects.len() as f32 - 1.0).max(1.0);
        let before = self.snapshot();
        let mut at = frame[k];
        for (target, r) in rects {
            let d = at - r[k];
            self.move_target(target, if horizontal { d } else { 0.0 }, if horizontal { 0.0 } else { d });
            at += r[k + 2] + gap;
        }
        self.commit(before);
    }

    // ---------------------------------------------------------------------------------------------------
    // Images

    fn image_of(&self, target: Target) -> anyhow::Result<Arc<EmbeddedImage>> {
        match target {
            Target::Item(id) => self.item(id).and_then(|i| i.image.clone()).ok_or_else(|| anyhow::anyhow!("This is not an image.")),
            Target::Object(index) => {
                if let Some(image) = self.cur().edit(index).and_then(|e| e.image.clone()) {
                    return Ok(image);
                }
                let PageSlot::Keep { index: page, .. } = self.cur().slot else { anyhow::bail!("This is not an image.") };
                let picture = crate::pdf::edit::extract_image(&self.source.bytes, self.source.password.as_deref(), page, index)?;
                encode(&picture)
            }
        }
    }

    /// Sets the picture and box of an image, wherever it lives.
    fn set_image(&mut self, target: Target, image: Arc<EmbeddedImage>, rect: [f32; 4]) {
        let before = self.snapshot();
        match target {
            Target::Item(id) => {
                self.item_textures.remove(&id);
                if let Some(item) = self.item_mut(id) {
                    item.image = Some(image);
                    [item.x, item.y, item.w, item.h] = rect;
                }
            }
            Target::Object(index) => {
                let edit = self.cur_mut().edit_mut(index);
                edit.image = Some(image);
                (edit.dx, edit.dy) = (0.0, 0.0);
                let turned = edit.place.take();
                edit.place = Some(Placement { rect, turns: 0, flip_h: false, flip_v: false, ..turned.unwrap_or(Placement { rect, turns: 0, flip_h: false, flip_v: false }) });
            }
        }
        self.commit(before);
    }

    fn replace_image(&mut self, target: Target, app: &mut App) {
        let Some(picked) = pick_image() else { return };
        let (Ok(image), Some(rect)) = (picked.as_ref(), self.cur().rect(target)) else {
            if let Err(e) = picked {
                app.notify(e.to_string(), ToastKind::Error);
            }
            return;
        };
        // Same place, new proportions.
        let k = (rect[2] / image.width as f32).min(rect[3] / image.height as f32);
        let (w, h) = (image.width as f32 * k, image.height as f32 * k);
        self.set_image(target, image.clone(), [rect[0] + (rect[2] - w) / 2.0, rect[1] + (rect[3] - h) / 2.0, w, h]);
    }

    fn save_image(&mut self, target: Target, app: &mut App) {
        let image = match self.image_of(target) {
            Ok(image) => image,
            Err(e) => return app.notify(e.to_string(), ToastKind::Error),
        };
        let extension = if image.jpeg { "jpg" } else { "png" };
        let Some(path) = crate::ui::FileDialog::new().set_file_name(format!("image.{extension}")).add_filter("Image", &[extension]).save_file() else { return };
        match std::fs::write(&path, &image.bytes) {
            Ok(()) => app.notify_saved(format!("Saved {}.", path.display()), path),
            Err(e) => app.notify(format!("The image could not be saved: {e}"), ToastKind::Error),
        }
    }

    /// Turns (clockwise) or mirrors an image or shape.
    fn turn(&mut self, target: Target, turns: u8, flip_h: bool, flip_v: bool, app: &mut App) {
        let Some(r) = self.cur().rect(target) else { return };
        let turned = if turns % 2 == 1 { [r[0] + (r[2] - r[3]) / 2.0, r[1] + (r[3] - r[2]) / 2.0, r[3], r[2]] } else { r };
        match target {
            Target::Item(_) => {
                let picture = self.image_of(target).and_then(|i| Ok(image::load_from_memory(&i.bytes)?));
                match picture.and_then(|p| encode(&oriented(p, turns, flip_h, flip_v))) {
                    Ok(image) => self.set_image(target, image, turned),
                    Err(e) => app.notify(e.to_string(), ToastKind::Error),
                }
            }
            Target::Object(index) => {
                let before = self.snapshot();
                let edit = self.cur_mut().edit_mut(index);
                let mut place = edit.place.unwrap_or(Placement { rect: r, turns: 0, flip_h: false, flip_v: false });
                (edit.dx, edit.dy) = (0.0, 0.0);
                place.rect = turned;
                place.turns = (place.turns + turns) % 4;
                // Mirroring happens before turning, so on its side a horizontal flip is a vertical one.
                let sideways = place.turns % 2 == 1;
                place.flip_h ^= if sideways { flip_v } else { flip_h };
                place.flip_v ^= if sideways { flip_h } else { flip_v };
                edit.place = Some(place);
                self.commit(before);
            }
        }
    }

    fn can_crop(&self, target: Target) -> bool {
        match target {
            Target::Item(id) => self.item(id).is_some_and(|i| i.kind == ItemKind::Image),
            Target::Object(index) => {
                let plain = self.cur().edit(index).and_then(|e| e.place).is_none_or(|p| p.turns == 0 && !p.flip_h && !p.flip_v);
                plain && matches!(self.cur().object(index).map(|o| &o.kind), Some(ExistingKind::Image { upright: true, .. }))
            }
        }
    }

    fn start_crop(&mut self, target: Target) {
        if let Some(rect) = self.cur().rect(target) {
            self.finish_editing();
            self.selection = vec![target];
            self.crop = Some(Crop { target, whole: rect, rect });
        }
    }

    fn apply_crop(&mut self, app: &mut App) {
        let Some(crop) = self.crop.take() else { return };
        if crop.rect == crop.whole {
            return;
        }
        let cut = || -> anyhow::Result<Arc<EmbeddedImage>> {
            let image = self.image_of(crop.target)?;
            let picture = image::load_from_memory(&image.bytes)?;
            let (kx, ky) = (picture.width() as f32 / crop.whole[2], picture.height() as f32 / crop.whole[3]);
            let x = ((crop.rect[0] - crop.whole[0]) * kx).round().max(0.0) as u32;
            let y = ((crop.rect[1] - crop.whole[1]) * ky).round().max(0.0) as u32;
            let (w, h) = ((crop.rect[2] * kx).round().max(1.0) as u32, (crop.rect[3] * ky).round().max(1.0) as u32);
            encode(&picture.crop_imm(x.min(picture.width() - 1), y.min(picture.height() - 1), w, h))
        };
        match cut() {
            Ok(image) => self.set_image(crop.target, image, crop.rect),
            Err(e) => app.notify(format!("The image could not be cropped: {e}"), ToastKind::Error),
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Pages

    fn go_to(&mut self, page: usize) {
        self.view.scroll_to = Some((page.min(self.pages.len().saturating_sub(1)), None));
    }

    fn after_pages(&mut self, before: Snapshot, page: usize) {
        self.selection.clear();
        self.page = page.min(self.pages.len() - 1);
        self.commit(before);
    }

    /// Moves pages to the gap before `gap` (counted in the current order).
    fn move_pages(&mut self, uids: &[u64], gap: usize) {
        self.finish_editing();
        let before = self.snapshot();
        let at = self.pages[..gap.min(self.pages.len())].iter().filter(|p| !uids.contains(&p.uid)).count();
        let (moved, mut rest): (Vec<PageData>, Vec<PageData>) = std::mem::take(&mut self.pages).into_iter().partition(|p| uids.contains(&p.uid));
        rest.splice(at..at, moved);
        self.pages = rest;
        if self.pages.iter().map(|p| p.uid).eq(before.pages.iter().map(|p| p.uid)) {
            return;
        }
        self.after_pages(before, at);
    }

    fn delete_pages(&mut self, uids: &[u64], app: &mut App) {
        if self.pages.iter().all(|p| uids.contains(&p.uid)) {
            return app.notify("A document needs at least one page.", ToastKind::Info);
        }
        self.finish_editing();
        let before = self.snapshot();
        let first = self.pages.iter().position(|p| uids.contains(&p.uid)).unwrap_or(0);
        self.pages.retain(|p| !uids.contains(&p.uid));
        self.after_pages(before, first);
    }

    fn duplicate_pages(&mut self, uids: &[u64]) {
        self.finish_editing();
        let before = self.snapshot();
        let mut last = 0;
        for i in (0..self.pages.len()).rev().filter(|i| uids.contains(&self.pages[*i].uid)).collect::<Vec<_>>() {
            let mut copy = self.pages[i].clone();
            copy.uid = next_id();
            copy.items.iter_mut().for_each(|item| item.id = next_id());
            self.pages.insert(i + 1, copy);
            last = i + 1;
        }
        self.after_pages(before, last);
    }

    fn insert_blank(&mut self, at: usize) {
        self.finish_editing();
        let before = self.snapshot();
        let like = &self.pages[at.saturating_sub(1).min(self.pages.len() - 1)];
        let (w, h) = (like.w, like.h);
        self.pages.insert(at.min(self.pages.len()), PageData::new(PageSlot::Blank { width: w, height: h }, w, h));
        self.after_pages(before, at);
    }

    /// Turns pages. Changes already made to a page are first written into it, so they turn along with it.
    fn rotate_pages(&mut self, ctx: &egui::Context, uids: &[u64], degrees: i32, app: &mut App) {
        self.finish_editing();
        let turn = move |pages: &mut Vec<PageData>, uids: &[u64]| {
            for page in pages.iter_mut().filter(|p| uids.contains(&p.uid)) {
                match &mut page.slot {
                    PageSlot::Keep { rotate, .. } => *rotate = (*rotate + degrees).rem_euclid(360),
                    PageSlot::Blank { width, height } => std::mem::swap(width, height),
                }
                std::mem::swap(&mut page.w, &mut page.h);
                page.objects = matches!(page.slot, PageSlot::Blank { .. }).then(Default::default);
                page.version = next_id();
            }
        };
        let uids = uids.to_vec();
        if !self.pages.iter().any(|p| uids.contains(&p.uid) && p.touched()) {
            let before = self.snapshot();
            turn(&mut self.pages, &uids);
            return self.after_pages(before, self.page);
        }
        let state = self.snapshot();
        let epoch = self.epoch;
        app.spawn(ctx, "Rotating pages", move |_| {
            // Write the whole document as it is now; its pages then start clean.
            let bytes = write(&state, |_, _| {})?;
            let mut pages = state.pages.clone();
            for (i, page) in pages.iter_mut().enumerate() {
                page.slot = PageSlot::keep(i);
                page.items.clear();
                page.edits.clear();
                page.objects = None;
                page.version = next_id();
            }
            turn(&mut pages, &uids);
            let password = crate::engine::load(&bytes, None).is_err().then(|| state.source.password.clone()).flatten();
            Ok(Box::new(move |app: &mut App| {
                if let Some(editor) = app.editor.as_mut().filter(|e| e.epoch == epoch) {
                    editor.source = Arc::new(Source { bytes, password });
                    editor.pages = pages;
                    editor.after_pages(state, editor.page);
                }
            }) as Apply)
        });
    }

    fn insert_file(&mut self, ctx: &egui::Context, at: usize, app: &mut App) {
        let Some(path) = crate::ui::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() else { return };
        self.finish_editing();
        let state = self.snapshot();
        let epoch = self.epoch;
        app.spawn(ctx, "Inserting pages", move |_| {
            let other = std::fs::read(&path)?;
            let first = crate::engine::load(&state.source.bytes, state.source.password.as_deref())?.pages().len() as usize;
            let sizes = page_sizes(&other, None)?;
            let (bytes, _) = crate::pdf::pages::append(&state.source.bytes, state.source.password.as_deref(), &other, None)?;
            let password = crate::engine::load(&bytes, None).is_err().then(|| state.source.password.clone()).flatten();
            Ok(Box::new(move |app: &mut App| {
                let Some(editor) = app.editor.as_mut().filter(|e| e.epoch == epoch) else { return };
                let count = sizes.len();
                let added = sizes.into_iter().enumerate().map(|(i, (w, h))| PageData::new(PageSlot::keep(first + i), w, h));
                editor.source = Arc::new(Source { bytes, password });
                let at = at.min(editor.pages.len());
                editor.pages.splice(at..at, added);
                editor.after_pages(state, at);
                editor.go_to(at);
                app.notify(format!("Inserted {count} page{}.", if count == 1 { "" } else { "s" }), ToastKind::Success);
            }) as Apply)
        });
    }

    fn extract_pages(&mut self, ctx: &egui::Context, uids: &[u64], app: &mut App) {
        self.finish_editing();
        let stem = crate::util::clean_stem(&crate::util::file_stem(&self.name), "document");
        let Some(target) = crate::ui::FileDialog::new().set_file_name(format!("{stem}-pages.pdf")).add_filter("PDF document", &["pdf"]).save_file() else { return };
        if Some(&target) == self.path.as_ref() {
            return app.notify("Choose a new file name, so that the original PDF is kept.", ToastKind::Info);
        }
        let mut state = self.snapshot();
        state.pages.retain(|p| uids.contains(&p.uid));
        app.spawn(ctx, "Extracting pages", move |_| {
            let bytes = write(&state, |_, _| {})?;
            std::fs::write(&target, bytes)?;
            Ok(Box::new(move |app: &mut App| {
                app.history.add("Extracted pages", &target);
                app.notify_saved(format!("Saved {}.", target.display()), target.clone());
            }) as Apply)
        });
    }

    // ---------------------------------------------------------------------------------------------------
    // Saving

    /// Saves to the copy made earlier, or asks for a name. The original file is never written to.
    fn save(&mut self, ctx: &egui::Context, app: &mut App, ask: bool) {
        self.finish_editing();
        let earlier = self.saved_to.clone().filter(|_| !ask);
        let target = match earlier {
            Some(path) => path,
            None => {
                let stem = crate::util::clean_stem(&crate::util::file_stem(&self.name), "document");
                let dir = self.saved_to.as_ref().or(self.path.as_ref()).and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(crate::paths::documents_dir);
                let Some(target) = crate::ui::FileDialog::new().set_directory(dir).set_file_name(format!("{stem}-edited.pdf")).add_filter("PDF document", &["pdf"]).save_file() else { return };
                if target.extension().is_none() { target.with_extension("pdf") } else { target }
            }
        };
        if Some(&target) == self.path.as_ref() {
            return app.notify("Choose a new file name, so that the original PDF is kept.", ToastKind::Info);
        }
        let state = self.snapshot();
        let epoch = self.epoch;
        let saved = state.pages.clone();
        let title = crate::util::file_stem(&self.name);
        app.spawn(ctx, "Saving edited PDF", move |progress| {
            let raw = write(&state, |i, n| progress.step(format!("Writing page {} of {n}", i + 1), i, n))?;
            progress.set("Finalizing");
            let finished = crate::pdf::secure::finalize(&raw, &crate::pdf::secure::FinalizeOptions { title: Some(title), optimize: true, ..Default::default() }).unwrap_or(raw);
            let unlocked = state.source.password.is_some() && crate::engine::load(&finished, None).is_ok();
            std::fs::write(&target, &finished).map_err(|e| anyhow::anyhow!("Could not save {}: {e}", target.display()))?;
            Ok(Box::new(move |app: &mut App| {
                if let Some(editor) = app.editor.as_mut() {
                    editor.dirty = editor.epoch != epoch;
                    editor.clean = saved;
                    editor.saved_to = Some(target.clone());
                }
                app.history.add("Edited PDF", &target);
                app.notify_saved(format!("Saved {}.", target.display()), target.clone());
                if unlocked {
                    app.notify("The saved copy is not password protected.", ToastKind::Info);
                }
            }) as Apply)
        });
    }

    // ---------------------------------------------------------------------------------------------------
    // Frame

    pub fn show(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        if !self.is_open() {
            self.empty_state(ui, app);
            return;
        }
        self.poll(&ctx);
        self.want_objects(self.page);
        self.keyboard(&ctx, app);
        self.toolbar(ui, app);
        self.tool_rail(ui, app);
        self.thumb_panel(ui, app);
        self.properties(ui, app);
        self.status_bar(ui);
        egui::CentralPanel::default().frame(Frame::new().fill(pal().canvas)).show(ui, |ui| self.canvas(ui, app));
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
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().frame(Frame::new().fill(pal().bg).inner_margin(Margin::same(40))).show(ui, |ui| {
            anim::page(ui, "editor-empty", |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(620.0);
                    widgets::empty_state(
                        ui,
                        Icon::FilePen,
                        "Edit PDF",
                        "Open a PDF to change its text and images directly, rearrange its pages, add text, images and signatures, highlight, draw, stamp and annotate. The original file is never changed: you save a new copy.",
                    );
                    let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
                    if widgets::drop_zone(ui, Icon::Pdf, "Drop a PDF here", "or click to choose a file", 130.0, hovering).clicked()
                        && let Some(path) = crate::ui::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file()
                    {
                        open_path(app, &ctx, path);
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
        });
    }

    fn keyboard(&mut self, ctx: &egui::Context, app: &mut App) {
        if app.modal.is_some() || self.signature_dialog.is_some() || app.busy() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let pressed = |mods: Modifiers, key: Key| ctx.input_mut(|i| i.consume_key(mods, key));
        let (cmd, shift, none) = (Modifiers::COMMAND, Modifiers::SHIFT, Modifiers::NONE);
        // The more specific shortcut first: Ctrl+S also matches Ctrl+Shift+S.
        if pressed(cmd | shift, Key::S) {
            self.save(ctx, app, true);
        } else if pressed(cmd, Key::S) {
            self.save(ctx, app, false);
        }
        if pressed(cmd, Key::F) || pressed(cmd, Key::H) {
            self.open_find(ctx);
        }
        for (key, zoom) in [(Key::Plus, 1.2), (Key::Equals, 1.2), (Key::Minus, 1.0 / 1.2)] {
            if pressed(cmd, key) {
                self.set_zoom(self.zoom * zoom, None);
            }
        }
        if pressed(cmd, Key::Num0) {
            self.fit = Fit::Page;
        }
        if self.editing.is_some() {
            for (key, bold) in [(Key::B, true), (Key::I, false)] {
                if pressed(cmd, key) {
                    self.toggle_style(ctx, bold);
                }
            }
            if pressed(none, Key::Escape) {
                let target = self.editing.as_ref().map(|e| e.target);
                self.finish_editing();
                ctx.memory_mut(|m| m.stop_text_input());
                self.selection = target.filter(|t| self.cur().rect(*t).is_some()).into_iter().collect();
            }
            return;
        }
        if ctx.memory(|m| m.focused().is_some()) {
            if pressed(none, Key::Escape) {
                self.find = None;
                ctx.memory_mut(|m| m.stop_text_input());
            }
            return;
        }
        self.clipboard_events(ctx, app);
        if self.crop.is_some() {
            if pressed(none, Key::Enter) {
                self.apply_crop(app);
            } else if pressed(none, Key::Escape) {
                self.crop = None;
            }
            return;
        }
        if pressed(cmd | shift, Key::Z) || pressed(cmd, Key::Y) {
            self.redo();
        } else if pressed(cmd, Key::Z) {
            self.undo();
        }
        if pressed(cmd, Key::D) {
            self.duplicate(app);
        }
        if pressed(cmd, Key::A) {
            self.tool = Tool::Select;
            self.select_page(self.viewed);
            self.selection = self.all_targets();
        }
        for (key, bold) in [(Key::B, true), (Key::I, false)] {
            if pressed(cmd, key) {
                self.toggle_style(ctx, bold);
            }
        }
        if pressed(none, Key::Delete) || pressed(none, Key::Backspace) {
            self.delete_selection();
        }
        if pressed(none, Key::Escape) {
            // One step back at a time: the search first, then the selection and the tool.
            if self.find.take().is_none() {
                self.selection.clear();
                self.tool = Tool::Select;
            }
        }
        if pressed(none, Key::Enter)
            && let [target] = self.selection[..]
        {
            self.begin_editing(target, None);
        }
        for (key, tool) in [(Key::V, Tool::Select), (Key::H, Tool::Hand), (Key::T, Tool::Text), (Key::I, Tool::Image)] {
            if pressed(none, key) {
                self.set_tool(tool, app);
            }
        }
        if pressed(none, Key::PageDown) {
            self.go_to(self.viewed + 1);
        }
        if pressed(none, Key::PageUp) {
            self.go_to(self.viewed.saturating_sub(1));
        }
        if pressed(none, Key::Home) {
            self.go_to(0);
        }
        if pressed(none, Key::End) {
            self.go_to(self.pages.len() - 1);
        }
        if !self.selection.is_empty() {
            for (key, dx, dy) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] {
                let step = if pressed(shift, key) {
                    10.0
                } else if pressed(none, key) {
                    1.0
                } else {
                    continue;
                };
                let before = self.snapshot();
                for target in self.selection.clone() {
                    self.move_target(target, dx * step, dy * step);
                }
                self.commit_merged(before, "nudge", ctx);
            }
        }
    }

    fn all_targets(&self) -> Vec<Target> {
        let page = self.cur();
        let objects = page.objects.iter().flat_map(|o| &o.objects).filter(|o| !page.edit(o.index).is_some_and(|e| e.deleted)).map(|o| Target::Object(o.index));
        page.items.iter().map(|i| Target::Item(i.id)).chain(objects).collect()
    }

    fn set_zoom(&mut self, zoom: f32, around: Option<Pos2>) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.fit = Fit::None;
        self.view.zoom_from(self.zoom, zoom, around);
        self.zoom = zoom;
    }

    fn apply_text_defaults(&self, item: &mut Item) {
        let d = &self.defaults;
        (item.font, item.size, item.bold, item.italic, item.color, item.align) = (d.font, d.size, d.bold, d.italic, d.color, d.align);
    }
}

fn page_sizes(bytes: &[u8], password: Option<&str>) -> anyhow::Result<Vec<(f32, f32)>> {
    let doc = crate::engine::load(bytes, password)?;
    Ok(doc.pages().iter().map(|page| PageFrame::of(&page).display_size()).collect())
}

/// Writes the document described by a snapshot.
fn write(state: &Snapshot, progress: impl FnMut(usize, usize)) -> anyhow::Result<Vec<u8>> {
    let source = &state.source;
    let plan: Vec<PageSlot> = state.pages.iter().map(|p| p.slot.clone()).collect();
    let count = crate::engine::load(&source.bytes, source.password.as_deref())?.pages().len() as usize;
    let edits: Vec<_> = state.pages.iter().map(|p| p.edits.clone()).collect();
    let items: Vec<_> = state.pages.iter().map(|p| p.items.clone()).collect();
    if plan.len() == count && plan.iter().enumerate().all(|(i, slot)| *slot == PageSlot::keep(i)) {
        return crate::pdf::edit::save(&source.bytes, source.password.as_deref(), &edits, &items, progress);
    }
    let arranged = crate::pdf::pages::arrange(&source.bytes, source.password.as_deref(), &plan)?;
    crate::pdf::edit::save(&arranged, None, &edits, &items, progress)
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

fn pick_image() -> Option<anyhow::Result<Arc<EmbeddedImage>>> {
    let path = crate::ui::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif"]).pick_file()?;
    Some(std::fs::read(&path).map_err(|e| anyhow::anyhow!("Could not read the image: {e}")).and_then(EmbeddedImage::from_bytes))
}

/// Opaque pictures are kept as JPEG (small), others as PNG.
fn encode(picture: &image::DynamicImage) -> anyhow::Result<Arc<EmbeddedImage>> {
    let clear = picture.color().has_alpha() && picture.to_rgba8().pixels().any(|p| p[3] < 255);
    if clear {
        return Ok(EmbeddedImage::from_rgba(&picture.to_rgba8()));
    }
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 93).encode_image(&picture.to_rgb8())?;
    Ok(Arc::new(EmbeddedImage { bytes, jpeg: true, width: picture.width(), height: picture.height() }))
}

fn oriented(mut picture: image::DynamicImage, turns: u8, flip_h: bool, flip_v: bool) -> image::DynamicImage {
    if flip_h {
        picture = picture.fliph();
    }
    if flip_v {
        picture = picture.flipv();
    }
    match turns % 4 {
        1 => picture.rotate90(),
        2 => picture.rotate180(),
        3 => picture.rotate270(),
        _ => picture,
    }
}

fn color_image(image: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw())
}

fn union(rects: impl Iterator<Item = [f32; 4]>) -> [f32; 4] {
    let (x0, y0, x1, y1) = rects.fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(x0, y0, x1, y1), r| (x0.min(r[0]), y0.min(r[1]), x1.max(r[0] + r[2]), y1.max(r[1] + r[3])));
    [x0, y0, x1 - x0, y1 - y0]
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn line(color: Color32, width: f32) -> Stroke {
    Stroke::new(width, color)
}

fn splat(v: f32) -> Vec2 {
    vec2(v, v)
}
