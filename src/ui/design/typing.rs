//! Typing into text, shapes and table cells right on the slide.

use egui::{Color32, Event, EventFilter, Key, Painter, Pos2, Shape, Ui, pos2};

use super::{Designer, Side};
use crate::design::text::Layout;
use crate::design::{Item, Kind, P, Style, Text};

pub struct Typing {
    pub id: u64,
    pub cell: Option<(usize, usize)>,
    pub caret: usize,
    /// Other end of the selection.
    pub anchor: usize,
    /// Style chosen without a selection, for what is typed next.
    next: Option<Style>,
    /// Column kept while moving up and down.
    goal: Option<f32>,
    /// When something was typed last.
    pub typed: f64,
    moved: f64,
}

impl Typing {
    pub fn range(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }
}

/// Text being typed and its box within the layer.
fn field(item: &Item, cell: Option<(usize, usize)>) -> Option<(Text, [f32; 4])> {
    match (&item.kind, cell) {
        (Kind::Table(t), Some((r, c))) if r < t.rows.len() && c < t.columns.len() => {
            let heights = t.heights(item.w, item.h);
            let (x, w) = t.column(c);
            Some((t.cell(r, c), [x * item.w, heights[..r].iter().sum(), w * item.w, heights[r]]))
        }
        // Bent text is straight while it is typed.
        _ => item.text().map(|t| (Text { curve: 0.0, ..t.clone() }, [0.0, 0.0, item.w, item.h])),
    }
}

/// Cell of a table at a point of the slide.
pub fn cell_at(item: &Item, p: P) -> Option<(usize, usize)> {
    let Kind::Table(t) = &item.kind else { return None };
    let p = item.local(p);
    let mut y = 0.0;
    let row = t.heights(item.w, item.h).iter().position(|h| {
        y += h;
        p[1] < y
    });
    let column = (0..t.columns.len()).rposition(|c| p[0] >= t.column(c).0 * item.w);
    Some((row.unwrap_or(t.rows.len().checked_sub(1)?), column.unwrap_or(0)))
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn jump(chars: &[(char, Style)], from: usize, back: bool) -> usize {
    let mut i = from;
    if back {
        while i > 0 && !word(chars[i - 1].0) {
            i -= 1;
        }
        while i > 0 && word(chars[i - 1].0) {
            i -= 1;
        }
    } else {
        while i < chars.len() && word(chars[i].0) {
            i += 1;
        }
        while i < chars.len() && !word(chars[i].0) {
            i += 1;
        }
    }
    i
}

impl Designer {
    /// Opens a layer for typing. Without a place, everything is selected.
    pub(super) fn begin_typing(&mut self, id: u64, at: Option<P>) {
        self.finish_typing();
        let Some(item) = self.slide().item(id).filter(|i| !i.locked) else { return };
        let cell = match &item.kind {
            Kind::Table(_) => at.and_then(|p| cell_at(item, p)).or(Some((0, 0))),
            _ => None,
        };
        let Some((text, _)) = field(item, cell) else { return };
        let n = text.string().chars().count();
        self.selection = vec![id];
        self.side = Side::Edit;
        self.typing = Some(Typing { id, cell, caret: n, anchor: 0, next: None, goal: None, typed: 0.0, moved: 0.0 });
        if let Some(p) = at {
            self.type_at(p, false);
        }
    }

    pub(super) fn finish_typing(&mut self) {
        let Some(t) = self.typing.take() else { return };
        // A text box in which nothing was written disappears.
        if self.design.is_some() && self.slide().item(t.id).is_some_and(|i| matches!(&i.kind, Kind::Text(x) if x.string().trim().is_empty())) {
            self.slide_mut().items.retain(|i| i.id != t.id);
            self.selection.retain(|i| *i != t.id);
        }
    }

    fn typed_text(&self) -> Option<(Item, Text, [f32; 4], Layout, f32)> {
        let t = self.typing.as_ref()?;
        let item = self.slide().item(t.id)?;
        let item = &item.straight();
        let (text, rect) = field(item, t.cell)?;
        let layout = text.layout(rect[2]);
        let top = text.top(&layout, rect[3]);
        Some((item.clone(), text, rect, layout, top))
    }

    /// Puts the caret at a point of the slide; `extend` keeps the other end of the selection.
    pub(super) fn type_at(&mut self, p: P, extend: bool) {
        // In a table, a click may lead to another cell.
        if !extend && let Some(t) = &self.typing
            && let Some(cell) = self.slide().item(t.id).and_then(|i| cell_at(i, p))
            && let Some(t) = &mut self.typing
        {
            t.cell = Some(cell);
        }
        let Some((item, _, rect, layout, top)) = self.typed_text() else { return };
        let q = item.local(p);
        let index = layout.index_at(q[0] - rect[0], q[1] - rect[1] - top);
        if let Some(t) = &mut self.typing {
            t.caret = index;
            if !extend {
                t.anchor = index;
            }
            (t.next, t.goal) = (None, None);
        }
    }

    pub(super) fn select_word(&mut self) {
        let Some((_, text, ..)) = self.typed_text() else { return };
        let chars = text.chars();
        if let Some(t) = &mut self.typing {
            let (mut a, mut b) = (t.caret, t.caret);
            while a > 0 && word(chars[a - 1].0) {
                a -= 1;
            }
            while b < chars.len() && word(chars[b].0) {
                b += 1;
            }
            (t.anchor, t.caret) = (a, b);
        }
    }

    /// Style at the caret or of the first chosen text.
    pub(super) fn style_now(&self) -> Option<Style> {
        if let (Some(t), Some((_, text, ..))) = (&self.typing, self.typed_text()) {
            if let Some(next) = &t.next {
                return Some(next.clone());
            }
            let chars = text.chars();
            let at = if t.range().is_empty() { t.caret.saturating_sub(1) } else { t.range().start };
            return Some(chars.get(at).map(|c| c.1.clone()).unwrap_or_else(|| text.style().clone()));
        }
        self.picked().find_map(|i| match &i.kind {
            Kind::Table(t) => Some(t.style.clone()),
            Kind::Shape(s) if s.text.is_empty() && self.selection.len() > 1 => None,
            _ => i.text().map(|t| t.style().clone()),
        })
    }

    /// Changes the look of the selected letters, or of all chosen texts.
    pub(super) fn restyle(&mut self, f: impl Fn(&mut Style)) {
        let now = self.style_now();
        let part = self.typing.as_ref().filter(|t| t.cell.is_none()).map(|t| (t.id, t.range()));
        if let Some((id, range)) = part {
            let whole = self.typed_text().map(|t| t.1.is_empty()).unwrap_or(true);
            if range.is_empty() && !whole {
                if let (Some(t), Some(mut style)) = (&mut self.typing, now) {
                    f(&mut style);
                    t.next = Some(style);
                }
                return;
            }
            if let Some(item) = self.slide_mut().item_mut(id) {
                if let Some(text) = item.text_mut() {
                    let mut chars = text.chars();
                    let mut rest = text.style().clone();
                    if whole {
                        f(&mut rest);
                    }
                    chars[range].iter_mut().for_each(|c| f(&mut c.1));
                    text.set_chars(&chars, &rest);
                }
                item.fit();
            }
            return;
        }
        self.each(|i| match &mut i.kind {
            Kind::Table(t) => f(&mut t.style),
            _ => {
                if let Some(t) = i.text_mut() {
                    t.restyle(&f);
                }
            }
        });
    }

    /// Takes the keys while text is being typed.
    pub(super) fn typing_keys(&mut self, ui: &mut Ui) {
        let Some(id) = self.typing.as_ref().map(|t| t.id) else { return };
        let ctx = ui.ctx().clone();
        let widget = ui.scope_id().with("design-typing");
        ui.interact(egui::Rect::NOTHING, widget, egui::Sense::focusable_noninteractive());
        // Typing goes on after a visit to a colour or font control, but not while a field there has the keys.
        let other = ctx.memory(|m| m.focused().is_some_and(|f| f != widget)) && ctx.egui_wants_keyboard_input();
        if other || egui::Popup::is_any_open(&ctx) {
            return;
        }
        ctx.memory_mut(|m| {
            m.request_focus(widget);
            m.set_focus_lock_filter(widget, EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true });
        });
        let (events, now) = ctx.input(|i| (i.events.clone(), i.time));
        for event in events {
            let Some((_, text, _, layout, _)) = self.typed_text() else { return self.finish_typing() };
            let mut chars = text.chars();
            let Some(t) = &mut self.typing else { return };
            let n = chars.len();
            (t.caret, t.anchor) = (t.caret.min(n), t.anchor.min(n));
            let range = t.range();
            let mut insert: Option<String> = None;
            let mut to: Option<usize> = None;
            let mut cut = None;
            let mut keep_goal = false;
            let mut extend = false;
            match event {
                Event::Text(s) if !s.is_empty() => insert = Some(s),
                Event::Paste(s) if s != super::CLIP_MARK => insert = Some(s.replace('\r', "")),
                Event::Copy | Event::Cut if !range.is_empty() => {
                    ctx.copy_text(chars[range.clone()].iter().map(|c| c.0).collect());
                    if event == Event::Cut {
                        cut = Some(range.clone());
                    }
                }
                Event::Key { key, pressed: true, modifiers: m, .. } => {
                    extend = m.shift;
                    let line = layout.line_of(t.caret);
                    match key {
                        Key::Escape => return self.finish_typing(),
                        Key::Enter if t.cell.is_none() => insert = Some("\n".into()),
                        Key::Tab | Key::Enter if t.cell.is_some() => {
                            let (r, c) = t.cell.unwrap_or_default();
                            let (rows, columns) = match self.slide().item(id).map(|i| &i.kind) {
                                Some(Kind::Table(x)) => (x.rows.len(), x.columns.len()),
                                _ => return,
                            };
                            let at = r * columns + c;
                            let step = if key == Key::Enter { columns } else { 1 };
                            let next = if m.shift { at.checked_sub(step) } else { Some(at + step) }.filter(|a| *a < rows * columns);
                            let Some(next) = next else { continue };
                            let cell = (next / columns, next % columns);
                            let end = self.slide().item(id).and_then(|i| field(i, Some(cell))).map(|f| f.0.string().chars().count()).unwrap_or(0);
                            if let Some(t) = &mut self.typing {
                                (t.cell, t.anchor, t.caret, t.moved) = (Some(cell), 0, end, now);
                            }
                            continue;
                        }
                        Key::Tab => insert = Some("    ".into()),
                        Key::Backspace | Key::Delete => {
                            cut = Some(match (range.is_empty(), key == Key::Backspace, m.command) {
                                (false, ..) => range.clone(),
                                (_, true, true) => jump(&chars, t.caret, true)..t.caret,
                                (_, true, _) => t.caret.saturating_sub(1)..t.caret,
                                (_, _, true) => t.caret..jump(&chars, t.caret, false),
                                _ => t.caret..(t.caret + 1).min(n),
                            });
                        }
                        Key::ArrowLeft if !range.is_empty() && !m.shift => to = Some(range.start),
                        Key::ArrowRight if !range.is_empty() && !m.shift => to = Some(range.end),
                        Key::ArrowLeft => to = Some(if m.command { jump(&chars, t.caret, true) } else { t.caret.saturating_sub(1) }),
                        Key::ArrowRight => to = Some(if m.command { jump(&chars, t.caret, false) } else { (t.caret + 1).min(n) }),
                        Key::ArrowUp | Key::ArrowDown => {
                            let x = t.goal.unwrap_or_else(|| layout.x_of(t.caret));
                            t.goal = Some(x);
                            keep_goal = true;
                            to = Some(match key {
                                Key::ArrowUp if line == 0 => 0,
                                Key::ArrowUp => layout.index_in(line - 1, x),
                                _ if line + 1 == layout.lines.len() => n,
                                _ => layout.index_in(line + 1, x),
                            });
                        }
                        Key::Home => to = Some(if m.command { 0 } else { layout.lines[line].start }),
                        Key::End => {
                            to = Some(if m.command {
                                n
                            } else {
                                let end = layout.lines[line].end;
                                if layout.lines.get(line + 1).is_some_and(|l| l.start == end) { end.saturating_sub(1).max(layout.lines[line].start) } else { end }
                            })
                        }
                        Key::A if m.command => {
                            (t.anchor, t.caret) = (0, n);
                        }
                        Key::B if m.command => self.restyle_flag(|s| &mut s.bold),
                        Key::I if m.command => self.restyle_flag(|s| &mut s.italic),
                        Key::U if m.command => self.restyle_flag(|s| &mut s.underline),
                        _ => {}
                    }
                }
                _ => {}
            }
            let Some(t) = &mut self.typing else { return };
            if let Some(i) = to {
                t.caret = i;
                if !extend {
                    t.anchor = i;
                }
                t.next = None;
                t.moved = now;
                if !keep_goal {
                    t.goal = None;
                }
            }
            if insert.is_none() && cut.is_none() {
                continue;
            }
            let base = text.style().clone();
            let mut style = t.next.take().unwrap_or_else(|| {
                let at = if range.is_empty() { t.caret.checked_sub(1) } else { Some(range.start) };
                at.and_then(|i| chars.get(i)).or(chars.first()).map(|c| c.1.clone()).unwrap_or_else(|| base.clone())
            });
            let gone = cut.unwrap_or(range);
            // An emptied text keeps the look of what was in it.
            if gone.len() == n && let Some(c) = chars.get(gone.start) {
                style = c.1.clone();
            }
            let new: Vec<(char, Style)> = insert.unwrap_or_default().chars().filter(|c| *c == '\n' || !c.is_control()).map(|c| (c, style.clone())).collect();
            t.caret = gone.start + new.len();
            t.anchor = t.caret;
            (t.typed, t.moved, t.goal) = (now, now, None);
            let cell = t.cell;
            chars.splice(gone, new);
            if let Some(item) = self.slide_mut().item_mut(id) {
                match (&mut item.kind, cell) {
                    (Kind::Table(t), Some((r, c))) => t.rows[r][c] = chars.iter().map(|c| c.0).collect(),
                    _ => {
                        if let Some(t) = item.text_mut() {
                            t.set_chars(&chars, &style);
                        }
                    }
                }
                item.fit();
            }
        }
    }

    pub(super) fn restyle_flag(&mut self, f: impl Fn(&mut Style) -> &mut bool) {
        let Some(mut now) = self.style_now() else { return };
        let on = !*f(&mut now);
        self.restyle(|s| *f(s) = on);
    }

    /// Selection and caret on top of the slide.
    pub(super) fn paint_typing(&self, painter: &Painter, origin: Pos2, scale: f32) {
        let (Some(t), Some((item, text, rect, layout, top))) = (&self.typing, self.typed_text()) else { return };
        let ctx = painter.ctx();
        let quad = |a: [f32; 4]| -> Vec<Pos2> {
            [[a[0], a[1]], [a[2], a[1]], [a[2], a[3]], [a[0], a[3]]]
                .map(|p| item.place([p[0] + rect[0], p[1] + rect[1]]))
                .map(|p| pos2(origin.x + p[0] * scale, origin.y + p[1] * scale))
                .to_vec()
        };
        let accent = super::pal().accent;
        let range = t.range();
        for l in &layout.lines {
            if range.start < l.end.max(l.start + 1) && range.end > l.start {
                let at = |i: usize| l.glyphs.get(i.saturating_sub(l.start)).map(|g| g.x).unwrap_or_else(|| l.glyphs.last().map(|g| g.x + g.advance).unwrap_or(l.x));
                let tail = if range.end > l.end { text.style().size * 0.2 } else { 0.0 };
                painter.add(Shape::convex_polygon(quad([at(range.start.max(l.start)), top + l.top, at(range.end.min(l.end)) + tail, top + l.top + l.height]), accent.gamma_multiply(0.35), egui::Stroke::NONE));
            }
        }
        let now = ctx.input(|i| i.time);
        let since = now - t.moved.max(t.typed);
        if since % 1.06 < 0.53 {
            let l = &layout.lines[layout.line_of(t.caret)];
            let x = layout.x_of(t.caret);
            let q = quad([x, top + l.top + l.height * 0.08, x, top + l.top + l.height * 0.92]);
            painter.line_segment([q[0], q[2]], egui::Stroke::new(3.5, Color32::WHITE.gamma_multiply(0.7)));
            painter.line_segment([q[0], q[2]], egui::Stroke::new(1.8, accent));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
    }
}
