//! Design Studio: slides, posters and posts with layers, templates and components.

pub mod browse;
mod canvas;
pub mod export;
mod inspect;
mod paint;
mod panels;
mod present;
mod sorter;
mod start;
mod strip;
mod styles;
pub mod tools;
mod typing;

use std::path::{Path, PathBuf};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};

use egui::{Align, CornerRadius, Event, Frame, Key, Layout, Margin, Modifiers, RichText, Stroke, Ui, vec2};

use super::app::{App, ToastKind};
use super::icons::Icon;
use super::jobs::Apply;
use super::theme::{self, pal};
use super::widgets::{self, Kind as Button};
use crate::design::{Asset, Assets, Design, Item, Kind, P, Picture, Slide, State, art, bounds_of, fresh, library, new_id, store, svg};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Section {
    Templates,
    Elements,
    Text,
    Pictures,
    Draw,
    Styles,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Edit,
    Layers,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Pen,
    Marker,
    Eraser,
}

/// Layers on their way from a panel to the slide.
struct Carry {
    items: Vec<Item>,
}

/// What was copied, with the pictures that belong to it. Kept when another design is opened.
#[derive(Default)]
struct Clip {
    items: Vec<Item>,
    assets: Assets,
}

/// Put on the clipboard of Windows so that a paste can tell layers from ordinary text.
const CLIP_MARK: &str = "PDF Studio design layers";

pub struct Designer {
    design: Option<Design>,
    page: usize,
    selection: Vec<u64>,
    /// Group that was opened with a double-click; its layers are chosen one by one.
    inside: Option<u64>,
    undo: Vec<State>,
    redo: Vec<State>,
    known: Option<State>,
    /// Counts changes; `saved` is the count that is on disk.
    changes: u64,
    saved: u64,
    changed_at: f64,
    saving: Option<(u64, Receiver<Result<(), String>>)>,
    typing: Option<typing::Typing>,
    /// Picture whose part is being chosen.
    cropping: Option<u64>,
    view: canvas::View,
    drag: Option<canvas::Drag>,
    carry: Option<Carry>,
    clip: Clip,
    tool: Tool,
    pen: ([u8; 3], f32),
    paint: paint::Paint,
    section: Section,
    side: Side,
    search: String,
    fonts_search: String,
    renaming: Option<(u64, String)>,
    layer_drag: Option<u64>,
    strip_drag: Option<(usize, f32)>,
    start: start::Start,
    present: Option<present::Present>,
    /// The slide playing once in the editor.
    preview: Option<present::Preview>,
    /// Lines drawn while presenting, by slide, until it is decided whether to keep them.
    kept: Option<Vec<(usize, Vec<Item>)>>,
    /// All slides are shown at once, with the chosen ones.
    sorter: Option<sorter::Sorter>,
    /// Pictures for the screen of the speaker.
    console: paint::Paint,
    wheeled: f64,
    components: Option<Vec<library::Entry>>,
    my_templates: Option<Vec<library::Entry>>,
    /// Component whose name is being written.
    naming: Option<(PathBuf, String)>,
    removing: Option<PathBuf>,
    /// What the lists on the left show.
    kind: usize,
    part_group: usize,
    template_group: usize,
    /// The first panel shows layouts instead of templates.
    layouts: bool,
    template_words: String,
    art_group: usize,
    keep_ratio: bool,
    /// Painted pictures that are only sketches so far, by name.
    sketches: HashSet<String>,
    painting: Option<Painting>,
    /// Layer whose look was copied.
    style: Option<Item>,
    /// Component that is open instead of a design, and the design to go back to.
    component: Option<PathBuf>,
    back_to: Option<PathBuf>,
}

/// Threads that paint pictures in their full size.
struct Painting {
    done: Receiver<(String, Arc<Asset>)>,
    stop: Arc<AtomicBool>,
}

impl Drop for Painting {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Default for Designer {
    fn default() -> Self {
        Self {
            design: None,
            page: 0,
            selection: Vec::new(),
            inside: None,
            undo: Vec::new(),
            redo: Vec::new(),
            known: None,
            changes: 0,
            saved: 0,
            changed_at: 0.0,
            saving: None,
            typing: None,
            cropping: None,
            view: Default::default(),
            drag: None,
            carry: None,
            clip: Clip::default(),
            tool: Tool::Select,
            pen: ([220, 60, 60], 8.0),
            paint: Default::default(),
            section: Section::Templates,
            side: Side::Edit,
            search: String::new(),
            fonts_search: String::new(),
            renaming: None,
            layer_drag: None,
            strip_drag: None,
            start: Default::default(),
            present: None,
            preview: None,
            kept: None,
            sorter: None,
            console: Default::default(),
            wheeled: -1000.0,
            components: None,
            my_templates: None,
            keep_ratio: true,
            naming: None,
            removing: None,
            kind: 0,
            part_group: 0,
            template_group: 0,
            layouts: false,
            template_words: String::new(),
            art_group: 0,
            sketches: HashSet::new(),
            painting: None,
            style: None,
            component: None,
            back_to: None,
        }
    }
}

impl Designer {
    pub fn title(&self) -> String {
        self.design.as_ref().map(|d| d.name.clone()).unwrap_or_else(|| "Design Studio".into())
    }

    /// Presenting on the whole of the app's window, so that nothing else is shown.
    pub fn presenting(&self) -> bool {
        self.present.as_ref().is_some_and(|p| p.whole())
    }

    pub fn showing(&self) -> bool {
        self.present.is_some()
    }

    /// For the log of scripted test runs.
    #[cfg(feature = "uidriver")]
    pub fn describe(&self) -> String {
        let Some(d) = &self.design else { return "design: start screen".into() };
        let layers: Vec<String> = self.slide().items.iter().map(|i| format!("{}{}({:.0},{:.0} {:.0}x{:.0} @{:.0}{})", if self.selection.contains(&i.id) { "*" } else { "" }, i.label().chars().take(18).collect::<String>(), i.x, i.y, i.w, i.h, i.angle, if i.group.is_some() { " g" } else { "" })).collect();
        format!("design: \"{}\" present={} slide {}/{} undo={} saved={} typing={} zoom={:.2} {:?}: {}", d.name, self.present.as_ref().map(|p| p.describe()).unwrap_or_default(), self.page + 1, d.slides.len(), self.undo.len(), self.changes == self.saved, self.typing.is_some(), self.view.scale, d.size, layers.join(" | "))
    }

    fn d(&self) -> &Design {
        self.design.as_ref().expect("a design is open")
    }

    fn d_mut(&mut self) -> &mut Design {
        self.design.as_mut().expect("a design is open")
    }

    fn slide(&self) -> &Slide {
        &self.d().slides[self.page]
    }

    fn slide_mut(&mut self) -> &mut Slide {
        let page = self.page;
        &mut self.d_mut().slides[page]
    }

    pub fn load(&mut self, design: Design) {
        self.close();
        self.known = Some(design.state());
        // Pictures are unpacked in the background, so that the first view of a slide does not wait for them.
        let assets: Vec<_> = design.assets.values().cloned().collect();
        std::thread::spawn(move || assets.iter().for_each(|a| _ = a.levels()));
        self.design = Some(design);
    }

    /// Saves and goes back to the list of designs.
    pub fn close(&mut self) {
        self.save_now();
        *self = Designer {
            clip: std::mem::take(&mut self.clip),
            pen: self.pen,
            style: self.style.take(),
            paint: std::mem::take(&mut self.paint),
            sketches: std::mem::take(&mut self.sketches),
            ..Default::default()
        };
    }

    /// Writes the open design, or the component that is being changed.
    fn write(design: &Design, component: Option<&Path>, sketches: &HashSet<String>) -> anyhow::Result<()> {
        match component {
            Some(path) => library::save_component_at(path, design, sketches),
            None => library::save(design, sketches),
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Painted pictures

    /// Takes over sketches; their full pictures are painted while work goes on.
    fn take_assets(&mut self, assets: Assets, sketches: Vec<String>) {
        for (name, asset) in assets {
            if !self.d().assets.contains_key(&name) {
                if sketches.contains(&name) {
                    self.sketches.insert(name.clone());
                }
                self.d_mut().assets.insert(name, asset);
            }
        }
    }

    /// Changes colours and fonts at once. Painted pictures follow a moment later.
    fn restyle_design(&mut self, look: crate::design::Look) {
        for (old, new) in self.d_mut().relook(look) {
            if let Some(asset) = self.d().assets.get(&old).cloned().filter(|_| !self.d().assets.contains_key(&new)) {
                self.sketches.insert(new.clone());
                self.d_mut().assets.insert(new, asset);
            }
        }
        self.painting = None;
    }

    fn paint_art(&mut self, ctx: &egui::Context) {
        if let Some(painting) = &self.painting {
            let mut done = Vec::new();
            let over = loop {
                match painting.done.try_recv() {
                    Ok(p) => done.push(p),
                    Err(e) => break e == std::sync::mpsc::TryRecvError::Disconnected,
                }
            };
            for (name, asset) in done {
                self.sketches.remove(&name);
                self.paint.renew(&name);
                self.d_mut().assets.insert(name, asset);
                let now = ctx.input(|i| i.time);
                self.touched(now);
            }
            if over {
                self.painting = None;
            }
            return;
        }
        if self.sketches.is_empty() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        // What is on the slide in front comes first.
        let front: Vec<String> = {
            let one = Design { slides: vec![self.slide().clone()], uploads: Vec::new(), assets: Assets::new(), ..Default::default() };
            one.used().into_iter().map(String::from).collect()
        };
        let mut wanted: Vec<String> = self.d().used().into_iter().filter(|n| self.sketches.contains(*n)).map(String::from).collect();
        if wanted.is_empty() {
            return;
        }
        wanted.sort_by_key(|n| !front.contains(n));
        let (send, done) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (wanted, next) = (Arc::new(wanted), Arc::new(AtomicUsize::new(0)));
        for _ in 0..wanted.len().min(3) {
            let (send, stop, wanted, next, ctx) = (send.clone(), stop.clone(), wanted.clone(), next.clone(), ctx.clone());
            std::thread::spawn(move || {
                while let Some(name) = wanted.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| !stop.load(Ordering::Relaxed)) {
                    if let Some(asset) = art::repaint(name) {
                        asset.levels();
                        let _ = send.send((name.clone(), Arc::new(asset)));
                    }
                    ctx.request_repaint();
                }
                drop(send);
                ctx.request_repaint();
            });
        }
        self.painting = Some(Painting { done, stop });
    }

    /// The design without sketches, for work that needs the full pictures.
    fn settled(&self) -> Design {
        let mut d = self.d().clone();
        d.assets.retain(|name, _| !self.sketches.contains(name));
        d
    }

    // ---------------------------------------------------------------------------------------------------
    // Saving and undo

    /// Writes changes that are not on disk yet. Used when the program or the design is closed.
    pub fn save_now(&mut self) {
        self.finish_typing();
        self.remember(false, self.changed_at);
        if let Some((_, waiting)) = self.saving.take() {
            let _ = waiting.recv();
        }
        if self.changes != self.saved
            && let Some(design) = &self.design
            && Self::write(design, self.component.as_deref(), &self.sketches).is_ok()
        {
            self.saved = self.changes;
        }
    }

    fn autosave(&mut self, ctx: &egui::Context, app: &mut App) {
        let now = ctx.input(|i| i.time);
        if let Some((count, done)) = &self.saving {
            match done.try_recv() {
                Ok(Ok(())) => {
                    self.saved = *count;
                    self.saving = None;
                }
                Ok(Err(e)) => {
                    self.saving = None;
                    self.changed_at = now + 20.0;
                    app.notify(format!("The design could not be saved: {e}"), ToastKind::Error);
                }
                Err(_) => {}
            }
            return;
        }
        if self.changes == self.saved {
            return;
        }
        let wait = self.changed_at + 1.2 - now;
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait + 0.02));
            return;
        }
        let (send, receive) = channel();
        let (design, repaint) = (self.d().clone(), ctx.clone());
        let (component, sketches) = (self.component.clone(), self.sketches.clone());
        std::thread::spawn(move || {
            let _ = send.send(Self::write(&design, component.as_deref(), &sketches).map_err(|e| format!("{e:#}")));
            repaint.request_repaint();
        });
        self.saving = Some((self.changes, receive));
    }

    /// Adds a finished change to the history. Nothing happens while it is still being made.
    fn remember(&mut self, busy: bool, now: f64) {
        let (Some(design), Some(known)) = (&self.design, &self.known) else { return };
        if busy || design.same_as(known) {
            return;
        }
        let state = design.state();
        if let Some(old) = self.known.replace(state) {
            self.undo.push(old);
        }
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.touched(now);
    }

    fn touched(&mut self, now: f64) {
        self.changes += 1;
        self.changed_at = now;
    }

    fn step(&mut self, back: bool, now: f64) {
        self.finish_typing();
        self.cropping = None;
        self.remember(false, now);
        let Some(state) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return };
        let old = self.known.replace(state.clone());
        if let Some(old) = old {
            if back { &mut self.redo } else { &mut self.undo }.push(old);
        }
        // Shows the slide on which something happens.
        let changed = self.d().slides.iter().zip(&state.slides).position(|(a, b)| a != b);
        self.d_mut().restore(state);
        let last = self.d().slides.len() - 1;
        self.page = changed.unwrap_or(self.page).min(last);
        let slide = &self.design.as_ref().expect("open").slides[self.page];
        self.selection.retain(|id| slide.item(*id).is_some());
        self.touched(now);
    }

    fn go_to(&mut self, page: usize) {
        let page = page.min(self.d().slides.len() - 1);
        if page != self.page {
            self.finish_typing();
            self.page = page;
            self.selection.clear();
            self.inside = None;
            self.cropping = None;
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Layers

    fn select(&mut self, ids: Vec<u64>) {
        if ids != self.selection {
            self.finish_typing();
            self.cropping = None;
            self.selection = ids;
        }
    }

    /// A layer with the rest of its group.
    fn with_group(&self, id: u64) -> Vec<u64> {
        let slide = self.slide();
        match slide.item(id).and_then(|i| i.group) {
            Some(g) if self.inside != Some(g) => slide.items.iter().filter(|i| i.group == Some(g)).map(|i| i.id).collect(),
            _ => vec![id],
        }
    }

    fn picked(&self) -> impl Iterator<Item = &Item> {
        self.slide().items.iter().filter(|i| self.selection.contains(&i.id))
    }

    fn first(&self) -> Option<&Item> {
        self.picked().next()
    }

    /// Changes every chosen layer that is not locked.
    fn each(&mut self, mut f: impl FnMut(&mut Item)) {
        let ids = self.selection.clone();
        for item in self.slide_mut().items.iter_mut().filter(|i| ids.contains(&i.id) && !i.locked) {
            f(item);
            item.fit();
        }
    }

    /// Chosen layers that move together: each group is one part.
    fn units(&self) -> Vec<Vec<u64>> {
        let mut out: Vec<(Option<u64>, Vec<u64>)> = Vec::new();
        for i in self.picked().filter(|i| !i.locked) {
            let group = i.group.filter(|g| self.inside != Some(*g));
            match out.iter_mut().find(|u| group.is_some() && u.0 == group) {
                Some(u) => u.1.push(i.id),
                None => out.push((group, vec![i.id])),
            }
        }
        out.into_iter().map(|u| u.1).collect()
    }

    fn bounds(&self, ids: &[u64]) -> [f32; 4] {
        bounds_of(&self.slide().items.iter().filter(|i| ids.contains(&i.id)).flat_map(|i| i.corners()).collect::<Vec<_>>())
    }

    fn shift(&mut self, ids: &[u64], dx: f32, dy: f32) {
        for i in self.slide_mut().items.iter_mut().filter(|i| ids.contains(&i.id) && !i.locked) {
            i.x += dx;
            i.y += dy;
        }
    }

    /// Lines layers up with each other, or a single one with the slide. `side`: left, centre, right, top, middle, bottom.
    fn line_up(&mut self, side: usize) {
        let units = self.units();
        let [w, h] = self.d().size;
        let frame = if units.len() > 1 { self.bounds(&units.concat()) } else { [0.0, 0.0, w, h] };
        for u in units {
            let b = self.bounds(&u);
            let (dx, dy) = match side {
                0 => (frame[0] - b[0], 0.0),
                1 => ((frame[0] + frame[2] - b[0] - b[2]) / 2.0, 0.0),
                2 => (frame[2] - b[2], 0.0),
                3 => (0.0, frame[1] - b[1]),
                4 => (0.0, (frame[1] + frame[3] - b[1] - b[3]) / 2.0),
                _ => (0.0, frame[3] - b[3]),
            };
            self.shift(&u, dx, dy);
        }
    }

    /// Makes the gaps between three or more layers equal.
    fn spread(&mut self, axis: usize) {
        let mut units: Vec<([f32; 4], Vec<u64>)> = self.units().into_iter().map(|u| (self.bounds(&u), u)).collect();
        if units.len() < 3 {
            return;
        }
        units.sort_by(|a, b| (a.0[axis] + a.0[axis + 2]).total_cmp(&(b.0[axis] + b.0[axis + 2])));
        let room = units[units.len() - 1].0[axis + 2] - units[0].0[axis];
        let filled: f32 = units.iter().map(|u| u.0[axis + 2] - u.0[axis]).sum();
        let gap = (room - filled) / (units.len() - 1) as f32;
        let mut at = units[0].0[axis];
        for (b, ids) in units {
            let d = at - b[axis];
            self.shift(&ids, if axis == 0 { d } else { 0.0 }, if axis == 1 { d } else { 0.0 });
            at += b[axis + 2] - b[axis] + gap;
        }
    }

    /// Moves the chosen layers up or down in the stack: one step, or all the way.
    fn restack(&mut self, up: bool, all: bool) {
        let ids = self.selection.clone();
        let items = &mut self.slide_mut().items;
        if all {
            let (chosen, rest): (Vec<Item>, Vec<Item>) = std::mem::take(items).into_iter().partition(|i| ids.contains(&i.id));
            *items = if up { rest.into_iter().chain(chosen).collect() } else { chosen.into_iter().chain(rest).collect() };
            return;
        }
        let n = items.len();
        let order: Vec<usize> = if up { (0..n.saturating_sub(1)).rev().collect() } else { (1..n).collect() };
        for i in order {
            let next = if up { i + 1 } else { i - 1 };
            if ids.contains(&items[i].id) && !ids.contains(&items[next].id) {
                items.swap(i, next);
            }
        }
    }

    fn delete(&mut self) {
        self.finish_typing();
        self.cropping = None;
        let ids = std::mem::take(&mut self.selection);
        self.slide_mut().items.retain(|i| !ids.contains(&i.id) || i.locked);
    }

    fn duplicate(&mut self) {
        let copies: Vec<Item> = self.picked().cloned().collect();
        let mut copies = fresh(&copies);
        let step = self.d().size[0] * 0.015;
        for c in &mut copies {
            c.x += step;
            c.y += step;
            c.locked = false;
        }
        let ids = copies.iter().map(|i| i.id).collect();
        self.slide_mut().items.extend(copies);
        self.select(ids);
    }

    fn group(&mut self) {
        let ids = self.selection.clone();
        if ids.len() < 2 {
            return;
        }
        let id = new_id();
        let items = &mut self.slide_mut().items;
        // The members end up next to each other, where the topmost one is.
        let top = items.iter().rposition(|i| ids.contains(&i.id)).unwrap_or(0);
        let above = items.split_off(top + 1);
        let (chosen, rest): (Vec<Item>, Vec<Item>) = std::mem::take(items).into_iter().partition(|i| ids.contains(&i.id));
        *items = rest.into_iter().chain(chosen.into_iter().map(|i| Item { group: Some(id), ..i })).chain(above).collect();
        self.inside = None;
    }

    fn ungroup(&mut self) {
        let ids = self.selection.clone();
        self.slide_mut().items.iter_mut().filter(|i| ids.contains(&i.id)).for_each(|i| i.group = None);
        self.inside = None;
    }

    fn copy(&mut self, ctx: &egui::Context) {
        let items: Vec<Item> = self.picked().cloned().collect();
        if items.is_empty() {
            return;
        }
        let assets = self.assets_of(&items);
        self.clip = Clip { items, assets };
        // Scripted test runs leave the clipboard alone.
        if !cfg!(feature = "uidriver") {
            ctx.copy_text(CLIP_MARK.into());
        }
    }

    fn assets_of(&self, items: &[Item]) -> Assets {
        items.iter().filter_map(|i| if let Kind::Picture(p) = &i.kind { self.d().assets.get(&p.asset).map(|a| (p.asset.clone(), a.clone())) } else { None }).collect()
    }

    fn copy_style(&mut self) {
        if let Some(i) = self.first() {
            self.style = Some(i.clone());
        }
    }

    /// Gives the chosen layers the colours, fonts and effects of the copied one.
    fn paste_style(&mut self) {
        let Some(from) = self.style.clone() else { return };
        self.finish_typing();
        self.each(|to| {
            to.opacity = from.opacity;
            to.shadow = from.shadow;
            let words = from.text().filter(|t| !t.is_empty() || matches!(from.kind, Kind::Text(_))).cloned();
            match (&mut to.kind, &from.kind) {
                (Kind::Shape(a), Kind::Shape(b)) => {
                    (a.fill, a.border) = (b.fill, b.border);
                    if a.code.is_empty() && b.code.is_empty() {
                        a.radius = b.radius;
                    }
                }
                (Kind::Line(a), Kind::Line(b)) => *a = b.clone(),
                (Kind::Picture(a), Kind::Picture(b)) => (a.mask, a.radius, a.border, a.adjust) = (b.mask, b.radius, b.border, b.adjust),
                (Kind::Icon(a), Kind::Icon(b)) => (a.color, a.weight) = (b.color, b.weight),
                (Kind::Ink(a), Kind::Ink(b)) => (a.color, a.width) = (b.color, b.width),
                (Kind::Table(a), Kind::Table(b)) => {
                    let new = crate::design::Table { rows: a.rows.clone(), columns: a.columns.clone(), ..b.clone() };
                    *a = new;
                }
                (Kind::Chart(a), Kind::Chart(b)) => (a.colors, a.ink, a.font, a.size) = (b.colors.clone(), b.ink, b.font.clone(), b.size),
                _ => {}
            }
            if let (Some(t), Some(w)) = (to.text_mut(), words) {
                let style = w.style().clone();
                t.restyle(|s| *s = style.clone());
                (t.align, t.leading, t.spacing, t.effect, t.curve) = (w.align, w.leading, w.spacing, w.effect, w.curve);
            }
        });
    }

    fn paste(&mut self, text: &str) {
        if text != CLIP_MARK {
            let look = self.d().look.clone();
            let size = self.d().size[0] * 0.022;
            let style = crate::design::Style { font: look.body, size, color: look.colors[2], ..Default::default() };
            let w = self.d().size[0] * 0.5;
            let text: String = text.replace('\r', "").chars().take(20_000).collect();
            self.add(vec![Item::new(0.0, 0.0, w, 10.0, Kind::Text(crate::design::Text::plain(&text, style)))], None);
            return;
        }
        let assets = self.clip.assets.clone();
        self.d_mut().assets.extend(assets);
        let mut items = fresh(&self.clip.items);
        // A copy on the same slide moves aside a little, on another slide it keeps its place.
        let step = self.d().size[0] * 0.015;
        let taken = |s: &Slide, i: &Item| s.items.iter().any(|o| o.x == i.x && o.y == i.y && o.w == i.w);
        while items.iter().any(|i| taken(self.slide(), i)) {
            items.iter_mut().for_each(|i| {
                i.x += step;
                i.y += step;
            });
        }
        let ids = items.iter().map(|i| i.id).collect();
        self.slide_mut().items.extend(items);
        self.select(ids);
    }

    /// Adds layers in the middle of the slide or around a point, and selects them.
    fn add(&mut self, mut items: Vec<Item>, at: Option<P>) {
        self.finish_typing();
        items.iter_mut().for_each(Item::fit);
        let b = bounds_of(&items.iter().flat_map(|i| i.corners()).collect::<Vec<_>>());
        let size = self.d().size;
        let to = at.unwrap_or([size[0] / 2.0, size[1] / 2.0]);
        for i in &mut items {
            i.x += to[0] - (b[0] + b[2]) / 2.0;
            i.y += to[1] - (b[1] + b[3]) / 2.0;
        }
        let ids = items.iter().map(|i| i.id).collect();
        self.slide_mut().items.extend(items);
        self.tool = Tool::Select;
        self.side = Side::Edit;
        self.select(ids);
    }

    /// Things made for a slide of 1920 units, in the size of this design.
    fn sized(&self, mut items: Vec<Item>) -> Vec<Item> {
        let [w, h] = self.d().size;
        let k = (w.max(h) / 1920.0).min(w / 1100.0);
        items.iter_mut().for_each(|i| i.scale(k, [0.0, 0.0]));
        items
    }

    fn add_slide(&mut self, slide: Slide) {
        self.finish_typing();
        let at = self.page + 1;
        self.d_mut().slides.insert(at, slide);
        self.go_to(at);
    }

    fn delete_slide(&mut self, index: usize) {
        self.finish_typing();
        self.selection.clear();
        let slides = &mut self.d_mut().slides;
        slides.remove(index);
        if slides.is_empty() {
            slides.push(Slide::default());
        }
        let last = slides.len() - 1;
        self.page = if index < self.page { self.page - 1 } else { self.page }.min(last);
    }

    // ---------------------------------------------------------------------------------------------------
    // Files

    pub fn takes(path: &Path) -> bool {
        matches!(crate::util::extension(&path.to_string_lossy()).as_str(), "psdesign" | "pptx")
    }

    /// Opens a design, a presentation or the pages of a PDF.
    pub fn open_file(ctx: &egui::Context, app: &mut App, path: PathBuf) {
        let name = crate::util::file_stem(&path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        let kept = path.starts_with(crate::paths::file("designs"));
        app.spawn(ctx, "Opening the design", move |progress| {
            let bytes = std::fs::read(&path)?;
            let mut lost = 0;
            let mut design = match crate::util::extension(&path.to_string_lossy()).as_str() {
                "pptx" => {
                    let (design, n) = crate::design::pptx_in::read(&bytes, &name)?;
                    lost = n;
                    design
                }
                "pdf" => crate::design::pptx_in::read_pdf(&bytes, None, &name, |n, total| progress.step(format!("Page {} of {total}", n + 1), n, total))?,
                _ => store::read(&bytes)?,
            };
            if !kept {
                design.id = format!("{:x}", new_id());
            }
            Ok(Box::new(move |app: &mut App| {
                app.set_mode(super::app::Mode::Design);
                if let Some(d) = app.designer.as_mut() {
                    d.load(design);
                    if !kept {
                        d.touched(0.0);
                    }
                }
                if lost > 0 {
                    app.notify(format!("Opened. {lost} part{} of the presentation, such as charts or old picture formats, could not be taken over.", if lost == 1 { "" } else { "s" }), ToastKind::Info);
                }
            }) as Apply)
        });
    }

    /// Reads pictures in the background and puts them on the slide.
    pub fn add_files(&mut self, ctx: &egui::Context, app: &mut App, paths: Vec<PathBuf>, at: Option<P>) {
        let is_picture = |p: &PathBuf| matches!(crate::util::extension(&p.to_string_lossy()).as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "tif" | "tiff" | "svg");
        if let Some(file) = paths.iter().find(|p| Self::takes(p) || crate::util::extension(&p.to_string_lossy()) == "pdf") {
            return Self::open_file(ctx, app, file.clone());
        }
        let paths: Vec<PathBuf> = paths.into_iter().filter(is_picture).collect();
        if paths.is_empty() || self.design.is_none() || app.busy() {
            return;
        }
        let target = at.or_else(|| self.frame_waiting());
        app.spawn(ctx, "Adding pictures", move |progress| {
            let (mut done, mut drawings, mut errors) = (Vec::new(), Vec::new(), Vec::new());
            for (i, path) in paths.iter().enumerate() {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                progress.step(format!("Reading {name}"), i, paths.len());
                if crate::util::extension(&name) == "svg" {
                    match std::fs::read(path).map_err(anyhow::Error::from).and_then(|b| svg::read(&b, 700.0)) {
                        Ok(items) => drawings.push(items),
                        Err(e) => errors.push(format!("{name}: {e:#}")),
                    }
                    continue;
                }
                match std::fs::read(path).map_err(anyhow::Error::from).and_then(|b| store::asset(&b, &name)) {
                    Ok((key, asset)) => {
                        asset.levels();
                        done.push((key, Arc::new(asset)));
                    }
                    Err(e) => errors.push(format!("{name}: {e:#}")),
                }
            }
            Ok(Box::new(move |app: &mut App| {
                if let Some(d) = app.designer.as_mut().filter(|d| d.design.is_some()) {
                    let done_any = !done.is_empty();
                    for (i, (key, asset)) in done.into_iter().enumerate() {
                        let design = d.d_mut();
                        design.assets.insert(key.clone(), asset);
                        design.uploads.retain(|u| *u != key);
                        design.uploads.insert(0, key.clone());
                        let step = design.size[0] * 0.03 * i as f32;
                        let middle = [design.size[0] / 2.0, design.size[1] / 2.0];
                        let to = target.or((i > 0).then_some(middle)).map(|p| [p[0] + step, p[1] + step]);
                        d.place_picture(&key, to);
                    }
                    if done_any {
                        d.section = Section::Pictures;
                    }
                    for items in drawings {
                        let items = d.sized(items);
                        d.add(items, at);
                    }
                    d.touched(0.0);
                }
                for e in errors {
                    app.notify(e, ToastKind::Error);
                }
            }) as Apply)
        });
    }

    /// Middle of the chosen frame when it has no picture yet.
    fn frame_waiting(&self) -> Option<P> {
        self.design.as_ref()?;
        self.first().filter(|i| free(i)).map(|i| i.center())
    }

    /// Puts a picture into the empty frame at a point, or on the slide as a layer of its own.
    fn place_picture(&mut self, key: &str, at: Option<P>) {
        let Some(asset) = self.d().assets.get(key).cloned() else { return };
        let (w, h) = (asset.size[0] as f32, asset.size[1] as f32);
        // A sample that fills the slide is only replaced when it was chosen.
        let [wide, high] = self.d().size;
        let chosen = self.first().map(|i| i.id);
        let empty = |i: &&Item| free(i) && !i.locked && (chosen == Some(i.id) || i.w * i.h < wide * high * 0.85 || !matches!(&i.kind, Kind::Picture(p) if !p.asset.is_empty()));
        let spot = at.or_else(|| self.frame_waiting());
        let frame = spot.and_then(|p| self.slide().items.iter().rev().filter(empty).find(|i| canvas::contains(i, p, 0.0)).map(|i| i.id));
        if let Some(id) = frame {
            if let Some(item) = self.slide_mut().item_mut(id) {
                let crop = cover(w / h, item.w / item.h);
                if let Kind::Picture(p) = &mut item.kind {
                    p.asset = key.into();
                    p.crop = crop;
                }
            }
            self.select(vec![id]);
            return;
        }
        let size = self.d().size;
        let k = (size[0] * 0.5 / w).min(size[1] * 0.6 / h);
        self.add(vec![Item::new(0.0, 0.0, w * k, h * k, Kind::Picture(Picture { asset: key.into(), ..Default::default() }))], at);
    }

    fn pick_pictures(&mut self, ctx: &egui::Context, app: &mut App) {
        if let Some(files) = crate::ui::FileDialog::new().set_title("Add pictures").add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "svg"]).pick_files() {
            self.add_files(ctx, app, files, None);
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Window

    pub fn show(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        self.paint.frame();
        if self.design.is_none() {
            self.start_screen(ui, app);
            return;
        }
        if self.present.is_some() {
            self.present_screen(ui);
            return;
        }
        if app.modal.is_none() && !app.busy() {
            self.shortcuts(&ctx, app);
            // F5 or Esc may just have changed what is shown.
            if self.present.is_some() || self.design.is_none() {
                ctx.request_repaint();
                return;
            }
        }
        self.top_bar(ui, app);
        if self.design.is_none() || self.present.is_some() {
            ctx.request_repaint();
            return;
        }
        if self.sorter.is_some() {
            self.sorter_screen(ui);
            self.renumber();
            let (down, now) = ctx.input(|i| (i.pointer.any_down(), i.time));
            self.remember(down, now);
            self.paint_art(&ctx);
            self.autosave(&ctx, app);
            return;
        }
        self.rail(ui);
        self.left_panel(ui, app);
        self.right_panel(ui, app);
        self.slide_strip(ui, app);
        egui::CentralPanel::default().frame(Frame::new().fill(pal().canvas)).show(ui, |ui| self.canvas(ui, app));
        self.carry_ghost(&ctx);
        self.ask_about_lines(&ctx);
        let (down, now) = ctx.input(|i| (i.pointer.any_down(), i.time));
        let typed = self.typing.as_ref().is_some_and(|t| now - t.typed < 0.9);
        if typed {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        if !down {
            self.renumber();
        }
        self.remember(down || typed, now);
        self.paint_art(&ctx);
        self.autosave(&ctx, app);
    }

    fn top_bar(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        egui::Panel::top("design-bar").exact_size(52.0).show_separator_line(false).frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(14, 0))).show(ui, |ui| {
            let line = ui.max_rect();
            ui.painter().hline(line.x_range().expand(14.0), line.bottom() - 0.5, Stroke::new(1.0, p.border));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let part = self.component.is_some();
                let (label, hint) = if part { ("Done", "Saves the component and goes back") } else { ("Designs", "Back to all designs. This one is saved.") };
                if widgets::button_ex(ui, Some(Icon::ChevronLeft), label, Button::Ghost, true).on_hover_text(hint).clicked() {
                    let back = self.back_to.take();
                    self.close();
                    if let Some(path) = back {
                        (self.section, self.kind) = (Section::Elements, 3);
                        Self::open_file(&ctx, app, path);
                    }
                    return;
                }
                if part {
                    widgets::badge(ui, "Component", p.accent_text);
                }
                let mut name = self.d().name.clone();
                let edit = widgets::edit_line(ui, &mut name, "Name of the design", 230.0).char_limit(120);
                if ui.add(edit).on_hover_text(if part { "Name of the component" } else { "Name of the design" }).changed() {
                    self.d_mut().name = name;
                    self.touched(now);
                }
                let saved = self.changes == self.saved;
                ui.add(egui::Label::new(RichText::new(if saved { "Saved" } else { "Saving…" }).size(12.0).color(p.weak)).selectable(false)).on_hover_text("Every change is saved by itself in your AppData folder.");
                ui.add_space(6.0);
                if widgets::icon_button(ui, Icon::Undo, "Undo (Ctrl+Z)", !self.undo.is_empty()).clicked() {
                    self.step(true, now);
                }
                if widgets::icon_button(ui, Icon::Redo, "Redo (Ctrl+Y)", !self.redo.is_empty()).clicked() {
                    self.step(false, now);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button_ex(ui, Some(Icon::Download), "Export", Button::Primary, true).on_hover_text("Save as PDF, PowerPoint, pictures or a design file (Ctrl+E)").clicked() {
                        self.export(app);
                    }
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let ways = widgets::icon_button_sized(ui, Icon::ChevronDown, "Other ways to present", true, false, 28.0);
                        egui::Popup::menu(&ways).show(|ui| self.present_menu(ui));
                        if widgets::button_ex(ui, Some(Icon::Play), "Present", Button::Secondary, true).on_hover_text("Show the slides on the whole screen (F5)").clicked() {
                            self.start_presenting(&ctx, present::Way::Screen, false);
                        }
                    });
                    let more = widgets::button_ex(ui, Some(Icon::Wand), "Tools", Button::Secondary, true).on_hover_text("Find and replace, slides from a list, slide numbers, QR codes");
                    egui::Popup::menu(&more).show(|ui| self.tools_menu(ui, app));
                    ui.add_space(8.0);
                    if widgets::icon_button(ui, Icon::Grid, "See all slides (F6)", true).clicked() {
                        self.sort_slides(self.sorter.is_none());
                    }
                    if widgets::icon_button(ui, Icon::Fit, "Fit the slide into the window (Ctrl+0)", true).clicked() {
                        self.view.fit();
                    }
                    if widgets::icon_button(ui, Icon::ZoomIn, "Zoom in (Ctrl+plus)", true).clicked() {
                        self.view.zoom_by(1.2, now);
                    }
                    let zoom = format!("{:.0}%", self.view.scale * ctx.pixels_per_point() * 100.0);
                    ui.add_sized(vec2(46.0, 20.0), egui::Label::new(RichText::new(zoom).size(12.0).color(p.soft)).selectable(false));
                    if widgets::icon_button(ui, Icon::ZoomOut, "Zoom out (Ctrl+minus)", true).clicked() {
                        self.view.zoom_by(1.0 / 1.2, now);
                    }
                });
            });
        });
    }

    fn export(&mut self, app: &mut App) {
        self.finish_typing();
        self.cropping = None;
        app.modal = Some(super::modals::Modal::DesignExport(export::Export::new(&self.settled(), self.page, &app.prefs)));
    }

    fn shortcuts(&mut self, ctx: &egui::Context, app: &mut App) {
        let now = ctx.input(|i| i.time);
        let hit = |key: Key, mods: Modifiers| ctx.input_mut(|i| i.consume_key(mods, key));
        let (ctrl, shift, none) = (Modifiers::COMMAND, Modifiers::SHIFT, Modifiers::NONE);
        for (mods, way, first) in [(shift, present::Way::Screen, true), (ctrl, present::Way::Window, false), (Modifiers::ALT, present::Way::Speaker, false), (none, present::Way::Screen, false)] {
            if hit(Key::F5, mods) {
                return self.start_presenting(ctx, way, first);
            }
        }
        if hit(Key::F6, none) {
            return self.sort_slides(self.sorter.is_none());
        }
        if hit(Key::E, ctrl) {
            return self.export(app);
        }
        if hit(Key::F, ctrl) || hit(Key::H, ctrl) {
            return self.open_tool(app, tools::Tool::find());
        }
        if hit(Key::S, ctrl) {
            self.save_now();
            app.notify("Saved. Use Export for a PDF, PowerPoint or picture file.", ToastKind::Success);
        }
        for (key, k) in [(Key::Plus, 1.2), (Key::Equals, 1.2), (Key::Minus, 1.0 / 1.2)] {
            if hit(key, ctrl) {
                self.view.zoom_by(k, now);
            }
        }
        if hit(Key::Num0, ctrl) {
            self.view.fit();
        }
        // A text field somewhere in the panels keeps its keys.
        if self.typing.is_none() && ctx.egui_wants_keyboard_input() {
            return;
        }
        if hit(Key::Z, ctrl | shift) || hit(Key::Y, ctrl) {
            self.step(false, now);
        }
        if hit(Key::Z, ctrl) {
            self.step(true, now);
        }
        // The view of all slides has keys of its own.
        if self.typing.is_some() || self.sorter.is_some() {
            return;
        }
        if hit(Key::C, ctrl | Modifiers::ALT) {
            self.copy_style();
        }
        if hit(Key::V, ctrl | Modifiers::ALT) {
            self.paste_style();
        }
        if hit(Key::G, ctrl | shift) {
            self.ungroup();
        }
        if hit(Key::G, ctrl) {
            self.group();
        }
        if hit(Key::D, ctrl) {
            if self.selection.is_empty() {
                let copy = self.slide().duplicate();
                self.add_slide(copy);
            } else {
                self.duplicate();
            }
        }
        if hit(Key::A, ctrl) {
            let ids = self.slide().items.iter().filter(|i| !i.locked && !i.hidden).map(|i| i.id).collect();
            self.select(ids);
        }
        if hit(Key::M, ctrl) {
            self.add_slide(crate::design::templates::slide_for(crate::design::templates::Layout::Blank, self.d()));
        }
        for (key, up) in [(Key::CloseBracket, true), (Key::OpenBracket, false)] {
            if hit(key, ctrl | shift) {
                self.restack(up, true);
            }
            if hit(key, ctrl) {
                self.restack(up, false);
            }
        }
        if hit(Key::Delete, none) || hit(Key::Backspace, none) {
            self.delete();
        }
        if hit(Key::PageDown, none) {
            self.go_to(self.page + 1);
        }
        if hit(Key::PageUp, none) {
            self.go_to(self.page.saturating_sub(1));
        }
        for (key, x, y) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] {
            let far = hit(key, shift);
            if far || hit(key, none) {
                if self.selection.is_empty() {
                    let to = if x + y > 0.0 { self.page + 1 } else { self.page.saturating_sub(1) };
                    self.go_to(to);
                } else {
                    let k = if far { 20.0 } else { 2.0 };
                    let ids = self.selection.clone();
                    self.shift(&ids, x * k, y * k);
                }
            }
        }
        if hit(Key::Escape, none) {
            if self.cropping.take().is_some() || std::mem::replace(&mut self.tool, Tool::Select) != Tool::Select {
            } else if self.inside.take().is_none() || self.selection.is_empty() {
                self.selection.clear();
            } else if let Some(id) = self.selection.first().copied() {
                self.selection = self.with_group(id);
            }
        }
        if hit(Key::Enter, none) || hit(Key::F2, none) {
            if let [id] = self.selection[..] {
                self.begin_typing(id, None);
            }
        }
        for (key, i) in [(Key::T, 0), (Key::R, 1), (Key::O, 2), (Key::L, 3)] {
            if hit(key, none) {
                let item = self.quick(i);
                let id = item.id;
                self.add(vec![item], None);
                if i == 0 {
                    self.begin_typing(id, None);
                }
            }
        }
        let events: Vec<Event> = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                Event::Copy => self.copy(ctx),
                Event::Cut => {
                    self.copy(ctx);
                    self.delete();
                }
                Event::Paste(text) => self.paste(&text),
                _ => {}
            }
        }
    }
}

/// True for frames that wait for a picture, also when a sample of a template is in them.
fn free(i: &Item) -> bool {
    matches!(&i.kind, Kind::Picture(p) if p.asset.is_empty() || art::is_sample(&p.asset))
}

/// The largest part of a picture with the proportions of its frame, from the middle.
fn cover(picture: f32, frame: f32) -> [f32; 4] {
    let (w, h) = if picture > frame { (frame / picture, 1.0) } else { (1.0, picture / frame) };
    [(1.0 - w) / 2.0, (1.0 - h) / 2.0, w, h]
}

/// Heading of a part of a panel.
fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(text).font(theme::bold(12.5)).color(pal().text));
    ui.add_space(2.0);
}

/// Frame of a tile in a panel; brighter under the pointer.
fn tile_frame(ui: &Ui, rect: egui::Rect, response: &egui::Response, on: bool) -> f32 {
    let p = pal();
    let t = super::anim::toggle(ui.ctx(), response.id, response.hovered() || response.dragged());
    let edge = if on { p.accent } else { theme::mix(p.border, p.accent, t) };
    ui.painter().rect(rect, CornerRadius::same(10), theme::mix(p.surface2, p.surface, t), Stroke::new(if on { 2.0 } else { 1.0 }, edge), egui::StrokeKind::Inside);
    t
}
