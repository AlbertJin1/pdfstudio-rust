//! Editing text in place, and drawing text the way it will look in the PDF.

use std::sync::Arc;

use egui::epaint::text::ByteIndex;
use egui::text::{CCursor, CCursorRange, LayoutJob, LayoutSection, TextFormat};
use egui::{Color32, FontFamily, FontId, Frame, Galley, Margin, Pos2, Ui, pos2, vec2};

use super::{Editing, Editor, Target, rgb, theme};
use crate::pdf::blocks;
use crate::pdf::edit::{FontChoice, FontSrc, Item, ItemKind, NOTE_INK, PageObjects, Style, TextAlign, TextBlock, TextChange};

/// Screen font for a PDF font, loading installed fonts the first time they are needed.
pub fn ui_font(ctx: &egui::Context, font: FontChoice, bold: bool, italic: bool) -> (FontFamily, bool) {
    let name = match (font, bold, italic) {
        (FontChoice::Serif, true, _) => theme::PDF_SERIF_BOLD,
        (FontChoice::Serif, false, _) => theme::PDF_SERIF,
        (FontChoice::Mono, ..) => return (FontFamily::Monospace, italic),
        (FontChoice::Sans, true, true) => theme::PDF_SANS_BOLD_ITALIC,
        (FontChoice::Sans, true, false) => theme::PDF_SANS_BOLD,
        (FontChoice::Sans, false, true) => theme::PDF_SANS_ITALIC,
        (FontChoice::Sans, false, false) => theme::PDF_SANS,
        (FontChoice::System(i), ..) => {
            let name = format!("system-{i}-{bold}-{italic}");
            let family = FontFamily::Name(name.clone().into());
            if ctx.fonts(|f| f.definitions().families.contains_key(&family)) {
                return (family, false);
            }
            if let Some(bytes) = crate::fonts::system_bytes(i, bold, italic) {
                use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
                let into = |priority| vec![InsertFontFamily { family: family.clone(), priority }];
                ctx.add_font(FontInsert::new(&name, egui::FontData::from_owned(crate::fonts::without_bitmaps(bytes)), into(FontPriority::Highest)));
                // Characters the font lacks are written with the bundled one.
                let rest = crate::fonts::bytes_for(false, bold, italic);
                ctx.add_font(FontInsert::new(&format!("{name}-rest"), egui::FontData::from_static(rest), into(FontPriority::Lowest)));
                ctx.request_repaint();
            }
            theme::PDF_SANS
        }
    };
    // Usable from the next frame on; until then the bundled font stands in.
    (FontFamily::Name(name.into()), font == FontChoice::Serif && italic)
}

/// Font for showing a font's own name in a list. Reads at most `budget` fonts from disk per frame; symbol-like and
/// very large fonts are shown in the interface font.
pub fn preview_font(ctx: &egui::Context, font: FontChoice, budget: &mut u32) -> FontFamily {
    if let FontChoice::System(i) = font {
        let family = FontFamily::Name(format!("system-{i}-false-false").into());
        if !ctx.fonts(|f| f.definitions().families.contains_key(&family)) {
            if crate::fonts::system_size(i) > 3_000_000 {
                return FontFamily::Proportional;
            }
            if *budget == 0 {
                ctx.request_repaint();
                return FontFamily::Proportional;
            }
            *budget -= 1;
        }
    }
    ui_font(ctx, font, false, false).0
}

/// Screen font holding the letters of one of the document's own fonts, with its stand-in behind it.
fn own_font(ctx: &egui::Context, page: &PageObjects, style: &Style) -> Option<FontFamily> {
    let FontSrc::Page(i) = style.font else { return None };
    let font = page.fonts.get(i as usize)?;
    let face = font.face.as_ref()?;
    let (choice, bold, italic) = page.substitute(style);
    let name = format!("page-{:x}-{choice:?}-{bold}-{italic}", Arc::as_ptr(face).addr());
    let family = FontFamily::Name(name.clone().into());
    if ctx.fonts(|f| f.definitions().families.contains_key(&family)) {
        return Some(family);
    }
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    let into = || vec![InsertFontFamily { family: family.clone(), priority: FontPriority::Lowest }];
    ctx.add_font(FontInsert::new(&name, egui::FontData::from_owned(face.to_vec()), into()));
    if let FontChoice::System(i) = choice
        && let Some(bytes) = crate::fonts::system_bytes(i, bold, italic)
    {
        ctx.add_font(FontInsert::new(&format!("{name}-like"), egui::FontData::from_owned(crate::fonts::without_bitmaps(bytes)), into()));
    }
    ctx.add_font(FontInsert::new(&format!("{name}-rest"), egui::FontData::from_static(crate::fonts::bytes_for(choice == FontChoice::Serif, bold, italic)), into()));
    ctx.request_repaint();
    None
}

/// Gets the fonts of a page ready for the screen. False while they are still being loaded.
pub fn prepare_fonts(ctx: &egui::Context, page: &PageObjects) -> bool {
    let mut ready = true;
    for (i, font) in page.fonts.iter().enumerate().filter(|(_, f)| f.face.is_some()) {
        let style = Style { font: FontSrc::Page(i as u16), size: 10.0, color: [0; 3], alpha: 255, bold: font.bold, italic: font.italic, stretch: 1.0 };
        ready &= own_font(ctx, page, &style).is_some();
    }
    ready
}

pub struct Laid {
    pub galley: Arc<Galley>,
    /// Galley corner relative to the start of the first baseline, in points on screen.
    pub offset: egui::Vec2,
}

/// Lays a paragraph out for the screen with the line breaks and positions it has in the PDF.
pub fn lay_out(ctx: &egui::Context, page: &PageObjects, block: &TextBlock, change: &TextChange, scale: f32, paint: impl Fn(Color32) -> Color32) -> Laid {
    let lines = blocks::layout(page, block, change);
    let chars = change.rich.chars();
    let advances = blocks::advances(page, block, change);
    let left = lines.iter().map(|l| l.x).fold(0.0, f32::min);
    let mut job = LayoutJob { break_on_newline: true, ..Default::default() };
    job.wrap.max_width = f32::INFINITY;
    let format = |style: &Style, height: f32| {
        let (family, slant) = match own_font(ctx, page, style) {
            Some(family) => (family, false),
            None => {
                let (font, bold, italic) = page.substitute(style);
                ui_font(ctx, font, bold, italic)
            }
        };
        TextFormat { font_id: FontId::new((style.size * scale).max(1.0), family), color: paint(rgb(style.color)), line_height: Some(height), italics: slant, ..Default::default() }
    };
    for (i, line) in lines.iter().enumerate() {
        let gap = match (i.checked_sub(1).and_then(|p| lines.get(p)), lines.get(i + 1)) {
            (Some(previous), _) => line.base - previous.base,
            (None, Some(next)) => next.base - line.base,
            _ => line.size * change.leading,
        };
        let height = (gap * scale).max(1.0);
        let last = i + 1 == lines.len();
        let end = if last { line.end } else { line.end + 1 };
        let room = blocks::line_advances(block, line, &advances, &chars);
        let mut lead = (line.x - left) * scale;
        // Room the characters so far should take less what they do take.
        let mut owed = 0.0f32;
        let mut formats: Option<(Style, TextFormat)> = None;
        for at in line.start..end {
            let (c, style) = chars[at];
            if formats.as_ref().is_none_or(|f| f.0 != style) {
                formats = Some((style, format(&style, height)));
            }
            let plain = formats.as_ref().expect("just set").1.clone();
            // The space the line breaks at is shown as a line break, so that positions stay the same.
            let shown = if at >= line.end { '\n' } else { c };
            // Kerning goes in front of a character; spacing inside a section would skip its first one.
            if owed.abs() > 0.03 {
                lead += owed;
                owed = 0.0;
            }
            if at < line.end {
                let drawn = if c == blocks::SOFT_BREAK { 0.0 } else { ctx.fonts_mut(|f| f.glyph_width(&plain.font_id, c)) };
                owed += room[at - line.start] * scale - drawn;
            }
            let start = job.text.len();
            job.text.push(shown);
            match job.sections.last_mut() {
                Some(section) if section.format == plain && lead == 0.0 => section.byte_range.end = ByteIndex(job.text.len()),
                _ => job.sections.push(LayoutSection { leading_space: lead, byte_range: ByteIndex(start)..ByteIndex(job.text.len()), format: plain }),
            }
            lead = 0.0;
        }
    }
    if job.sections.is_empty()
        && let Some(style) = change.rich.style_at(0)
    {
        job.sections.push(LayoutSection { leading_space: 0.0, byte_range: ByteIndex(0)..ByteIndex(0), format: format(&style, style.size * change.leading * scale) });
    }
    let galley = ctx.fonts_mut(|f| f.layout_job(job));
    let ascent = galley.rows.first().map(|row| row.pos.y + row.glyphs.first().map(|g| g.pos.y).unwrap_or(row.size.y * 0.78)).unwrap_or(0.0);
    let first = lines.first().map(|l| l.base).unwrap_or(0.0);
    Laid { galley, offset: vec2(left * scale, first * scale - ascent) }
}

/// Text of a new item, laid out for the screen.
pub fn lay_out_item(ctx: &egui::Context, item: &Item, scale: f32, alpha: f32) -> (Laid, Pos2) {
    let mut block = item.block();
    if item.kind == ItemKind::Note {
        block.rich.restyle(0..block.rich.len(), |s| s.color = NOTE_INK);
    }
    let laid = lay_out(ctx, &PageObjects::default(), &block, &block.change(), scale, |c| c.gamma_multiply(alpha));
    (laid, pos2(block.origin[0], block.origin[1]))
}

/// Style shared by the edited text or the selected part of it.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub font: Option<FontChoice>,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: [u8; 3],
}

impl Editor {
    /// Opens text for typing, with the caret at a screen position (or everything selected).
    pub(super) fn begin_editing(&mut self, target: Target, caret: Option<Pos2>) {
        self.finish_editing();
        let change = match target {
            Target::Item(id) => match self.item(id) {
                Some(item) if item.kind.has_text() => item.block().change(),
                _ => return,
            },
            Target::Object(index) => match self.cur().text_of(index) {
                Some(change) => change,
                None => return,
            },
        };
        let mut still = None;
        if let Target::Object(index) = target {
            let (uid, version) = (self.cur().uid, self.cur().version);
            still = self.render.picture(uid, false).filter(|p| p.version == version && self.ghost.is_none() && self.view.trail.is_none()).cloned();
            self.hide(vec![index]);
        }
        self.selection = vec![target];
        let all = 0..change.rich.len();
        self.editing = Some(Editing { target, opened: change.clone(), still, change, selected: if caret.is_some() { 0..0 } else { all }, typing: None, caret, before: self.snapshot() });
    }

    /// Leaves objects out of the page picture while they are shown live.
    pub(super) fn hide(&mut self, objects: Vec<usize>) {
        self.ghost = None;
        self.hidden = Some((self.cur().uid, objects, super::next_id()));
    }

    pub(super) fn finish_editing(&mut self) {
        let Some(editing) = self.editing.take() else { return };
        let empty = editing.change.rich.plain().trim().is_empty();
        match editing.target {
            Target::Item(id) => {
                if empty && self.item(id).is_some_and(|i| i.kind == ItemKind::Text) {
                    self.cur_mut().items.retain(|i| i.id != id);
                    self.selection.clear();
                }
                let page = self.page;
                let was = |s: &super::Snapshot| s.pages.get(page).map(|p| p.items.clone());
                if was(&editing.before) != Some(self.cur().items.clone()) {
                    // An empty new text box leaves no trace in the history.
                    let started_empty = editing.before.pages.get(page).and_then(|p| p.items.iter().find(|i| i.id == id)).is_some_and(|i| i.text.is_empty());
                    if started_empty && self.undo.last().is_some_and(|s| s.pages.get(page).is_some_and(|p| p.items.iter().all(|i| i.id != id))) {
                        if empty {
                            self.undo.pop();
                        }
                        self.epoch += 1;
                    } else {
                        self.commit(editing.before);
                    }
                }
            }
            Target::Object(index) => {
                self.hidden = None;
                if let (true, Some(still)) = (editing.change == editing.opened, editing.still.clone()) {
                    let uid = self.cur().uid;
                    self.render.put_back(uid, still);
                    return;
                }
                self.keep_showing(index, &editing);
                let original = self.cur().object(index).and_then(|o| o.text()).map(|b| b.change());
                if self.cur().text_of(index).as_ref() != Some(&editing.change) {
                    let edit = self.cur_mut().edit_mut(index);
                    if empty {
                        edit.deleted = true;
                        self.selection.clear();
                    } else {
                        edit.text = (original.as_ref() != Some(&editing.change)).then_some(editing.change);
                    }
                    self.commit(editing.before);
                }
                self.view.trail_until(self.cur().uid, self.cur().version);
            }
        }
    }

    /// Keeps the edited text on screen until the page has been drawn with it.
    fn keep_showing(&mut self, index: usize, editing: &Editing) {
        if editing.change.rich.plain().trim().is_empty() {
            return;
        }
        let page = self.cur();
        let (Some(object), Some(objects)) = (page.object(index), page.objects.clone()) else { return };
        let Some(block) = object.text().filter(|b| b.angle == 0.0) else { return };
        let moved = page.edit(index).map(|e| [e.dx, e.dy]).unwrap_or_default();
        self.view.trail = Some(super::canvas::Trail { uid: page.uid, until: 0, block: block.clone(), change: editing.change.clone(), objects, moved });
    }

    pub(super) fn inline_editor(&mut self, ui: &mut Ui, origin: Pos2, scale: f32) {
        let ctx = ui.ctx().clone();
        let page_index = self.page;
        let Some(mut editing) = self.editing.take() else { return };
        let page = &self.pages[page_index];
        let (block, objects, moved) = match editing.target {
            Target::Item(id) => match page.items.iter().find(|i| i.id == id) {
                Some(item) => (item.block(), Arc::default(), [0.0, 0.0]),
                None => return,
            },
            Target::Object(index) => match (page.object(index).and_then(|o| o.text()), &page.objects) {
                (Some(block), Some(objects)) => (block.clone(), objects.clone(), page.edit(index).map(|e| [e.dx, e.dy]).unwrap_or_default()),
                _ => return,
            },
        };
        let mut change = editing.change.clone();
        if let Target::Item(_) = editing.target {
            // The box may have been resized or restyled meanwhile.
            let now = block.change();
            (change.width, change.leading, change.align) = (now.width, now.leading, now.align);
        }
        // Until the page has been drawn without this text, the text in the picture is the one to look at.
        let waiting = matches!(editing.target, Target::Object(_))
            && editing.change == editing.opened
            && (editing.still.is_some() || !self.hidden.as_ref().is_some_and(|(uid, _, version)| self.render.picture(*uid, false).is_some_and(|p| p.version == *version) && prepare_fonts(&ctx, &objects)));
        let note = matches!(editing.target, Target::Item(id) if self.item(id).is_some_and(|i| i.kind == ItemKind::Note));
        let paint = |c: Color32| {
            if waiting {
                Color32::TRANSPARENT
            } else if note {
                rgb(NOTE_INK)
            } else {
                c
            }
        };
        let laid = lay_out(&ctx, &objects, &block, &change, scale, paint);
        let base = pos2(origin.x + (block.origin[0] + moved[0]) * scale, origin.y + (block.origin[1] + moved[1]) * scale);
        let at = base + laid.offset;
        let id = egui::Id::unique(("inline-text", page_index, format!("{:?}", editing.target)));
        if let Some(pos) = editing.caret.take() {
            let caret = laid.galley.cursor_from_pos(pos - at).index;
            editing.selected = caret.0..caret.0;
            store_selection(&ctx, id, &editing.selected);
        } else if egui::TextEdit::load_state(&ctx, id).is_none() {
            store_selection(&ctx, id, &editing.selected);
        }
        let mut buffer = change.rich.text.clone();
        let typing = editing.typing;
        let rich = change.rich.clone();
        let (block_ref, change_ref, objects_ref) = (&block, &change, &objects);
        let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
            let mut next = change_ref.clone();
            if text.as_str() != rich.text {
                next.rich.retype(text.as_str(), typing);
            }
            lay_out(ui.ctx(), objects_ref, block_ref, &next, scale, paint).galley
        };
        let size = laid.galley.size() + vec2(24.0, 4.0);
        let rect = egui::Rect::from_min_size(at, size);
        if block.angle != 0.0 {
            ui.painter().rect_filled(rect.expand(4.0), egui::CornerRadius::same(3), Color32::WHITE);
        }
        let output = ui
            .scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.visuals_mut().selection.bg_fill = theme::pal().accent.gamma_multiply(0.28);
                ui.visuals_mut().text_cursor.stroke.color = Color32::from_rgb(0x1c, 0x20, 0x2e);
                egui::TextEdit::multiline(&mut buffer)
                    .id(id)
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .background_color(Color32::TRANSPARENT)
                    .desired_rows(1)
                    .desired_width(size.x)
                    .min_size(size)
                    .layouter(&mut layouter)
                    .show(ui)
            })
            .inner;
        let response = &output.response.response;
        if !response.has_focus() && ctx.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(&ctx) {
            response.request_focus();
        }
        if let Some(range) = output.cursor_range {
            let range = range.as_sorted_char_range();
            let range = range.start.0..range.end.0;
            if range != editing.selected && buffer == change.rich.text {
                // The caret moved: what is typed next takes the style found there.
                editing.typing = None;
            }
            editing.selected = range;
        }
        if buffer != change.rich.text {
            change.rich.retype(&buffer, editing.typing);
            self.epoch += 1;
            self.dirty = true;
            if let Target::Item(id) = editing.target
                && let Some(item) = self.item_mut(id)
            {
                item.text = buffer;
                item.fit_text();
            }
        }
        editing.change = change;
        self.editing = Some(editing);
    }

    /// Format of what the text controls act on: the selected characters, a paragraph, or a new text item.
    pub(super) fn look(&self) -> Option<Look> {
        let page = self.cur();
        let objects = page.objects.clone().unwrap_or_default();
        let of = |style: Style| Look {
            font: match style.font {
                FontSrc::Choice(choice) => Some(choice),
                FontSrc::Page(_) => None,
            },
            size: style.size,
            bold: objects.substitute(&style).1,
            italic: objects.substitute(&style).2,
            color: style.color,
        };
        if let Some(editing) = &self.editing {
            let at = if editing.selected.is_empty() { editing.selected.start.saturating_sub(1) } else { editing.selected.start };
            return editing.typing.or_else(|| editing.change.rich.style_at(at)).map(of);
        }
        self.selection.iter().find_map(|target| match target {
            Target::Item(id) => {
                let item = self.item(*id).filter(|i| i.kind == ItemKind::Text)?;
                Some(Look { font: Some(item.font), size: item.size, bold: item.bold, italic: item.italic, color: item.color })
            }
            Target::Object(index) => page.text_of(*index)?.rich.style_at(0).map(of),
        })
    }

    /// Changes the format of the selected characters, or of every selected piece of text.
    pub(super) fn restyle(&mut self, ctx: &egui::Context, key: &str, change: impl Fn(&mut Style)) {
        let objects = self.cur().objects.clone().unwrap_or_default();
        // Bold and italic need another font file, so text in the document's own font moves to its closest match.
        let apply = |style: &mut Style| {
            let was = *style;
            change(style);
            if (was.bold, was.italic) != (style.bold, style.italic) && was.font == style.font {
                style.font = FontSrc::Choice(objects.substitute(&was).0);
            }
        };
        let live_item = match &mut self.editing {
            Some(editing) if matches!(editing.target, Target::Object(_)) => {
                if editing.selected.is_empty() {
                    let at = editing.selected.start.saturating_sub(1);
                    if let Some(mut style) = editing.typing.or_else(|| editing.change.rich.style_at(at)) {
                        apply(&mut style);
                        editing.typing = Some(style);
                    }
                } else {
                    editing.change.rich.restyle(editing.selected.clone(), apply);
                }
                return;
            }
            Some(editing) => Some(editing.target),
            None => None,
        };
        let before = self.snapshot();
        for target in live_item.map(|t| vec![t]).unwrap_or_else(|| self.selection.clone()) {
            match target {
                Target::Item(id) => {
                    let Some(item) = self.item_mut(id).filter(|i| i.kind.has_text()) else { continue };
                    let mut style = Style { font: FontSrc::Choice(item.font), size: item.size, color: item.color, alpha: 255, bold: item.bold, italic: item.italic, stretch: 1.0 };
                    change(&mut style);
                    if let FontSrc::Choice(font) = style.font {
                        item.font = font;
                    }
                    (item.size, item.color, item.bold, item.italic) = (style.size, style.color, style.bold, style.italic);
                    item.fit_text();
                    let item = item.clone();
                    let d = &mut self.defaults;
                    (d.font, d.size, d.bold, d.italic, d.color) = (item.font, item.size, item.bold, item.italic, item.color);
                    if let Some(editing) = &mut self.editing {
                        editing.change = item.block().change();
                    }
                }
                Target::Object(index) => {
                    let Some(mut text) = self.cur().text_of(index) else { continue };
                    text.rich.restyle(0..text.rich.len(), apply);
                    self.cur_mut().edit_mut(index).text = Some(text);
                }
            }
        }
        if before.pages[self.page].items != self.cur().items || before.pages[self.page].edits != self.cur().edits {
            self.commit_merged(before, key, ctx);
        }
    }

    pub(super) fn toggle_style(&mut self, ctx: &egui::Context, bold: bool) {
        let Some(look) = self.look() else { return };
        self.merge = None;
        if bold {
            self.restyle(ctx, "bold", |s| s.bold = !look.bold);
        } else {
            self.restyle(ctx, "italic", |s| s.italic = !look.italic);
        }
        self.merge = None;
    }

    /// Alignment and line spacing of the paragraph being worked on.
    pub(super) fn paragraph(&self) -> Option<(TextAlign, f32)> {
        if let Some(editing) = &self.editing
            && let Target::Object(_) = editing.target
        {
            return Some((editing.change.align, editing.change.leading));
        }
        self.selection.iter().find_map(|target| match target {
            Target::Item(id) => self.item(*id).filter(|i| i.kind == ItemKind::Text).map(|i| (i.align, i.leading)),
            Target::Object(index) => self.cur().text_of(*index).map(|t| (t.align, t.leading)),
        })
    }

    pub(super) fn set_paragraph(&mut self, ctx: &egui::Context, align: TextAlign, leading: f32) {
        if let Some(editing) = &mut self.editing
            && let Target::Object(_) = editing.target
        {
            (editing.change.align, editing.change.leading) = (align, leading);
            return;
        }
        let before = self.snapshot();
        for target in self.selection.clone() {
            match target {
                Target::Item(id) => {
                    if let Some(item) = self.item_mut(id).filter(|i| i.kind == ItemKind::Text) {
                        (item.align, item.leading) = (align, leading);
                        item.fit_text();
                    }
                }
                Target::Object(index) => {
                    if let Some(mut text) = self.cur().text_of(index) {
                        (text.align, text.leading) = (align, leading);
                        self.cur_mut().edit_mut(index).text = Some(text);
                    }
                }
            }
        }
        self.commit_merged(before, "paragraph", ctx);
    }
}

fn store_selection(ctx: &egui::Context, id: egui::Id, range: &std::ops::Range<usize>) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end))));
    state.store(ctx, id);
}
