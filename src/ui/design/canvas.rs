//! The slide being edited: choosing, moving, resizing, turning, cropping and drawing layers.

use egui::{Color32, CornerRadius, CursorIcon, Id, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Shape as Mark, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::{Designer, Section, Side, Tool, typing};
use crate::design::pptx_in::line_between;
use crate::design::{Fill, Ink, Item, Kind, P, bounds_of, library, new_id};
use crate::ui::app::{App, ToastKind};
use crate::ui::icons::Icon;
use crate::ui::theme::pal;
use crate::ui::widgets;

const MARGIN: f32 = 48.0;
/// Distance in screen points at which edges catch each other.
const CATCH: f32 = 6.0;

pub struct View {
    /// Screen points per unit.
    pub scale: f32,
    /// Middle of the slide relative to the middle of the window.
    pan: Vec2,
    fitted: bool,
    zoomed: f64,
    /// Shown part of the screen and corner of the slide in the last frame.
    pub window: Rect,
    pub origin: Pos2,
}

impl Default for View {
    fn default() -> Self {
        Self { scale: 0.5, pan: Vec2::ZERO, fitted: true, zoomed: 0.0, window: Rect::NOTHING, origin: Pos2::ZERO }
    }
}

impl View {
    pub fn fit(&mut self) {
        self.fitted = true;
    }

    pub fn zoom_by(&mut self, k: f32, now: f64) {
        self.zoom_at(k, self.window.center(), now);
    }

    fn zoom_at(&mut self, k: f32, at: Pos2, now: f64) {
        let scale = (self.scale * k).clamp(0.04, 12.0);
        let k = scale / self.scale;
        let from = at - self.window.center();
        self.pan = from + (self.pan - from) * k;
        self.scale = scale;
        self.fitted = false;
        self.zoomed = now;
    }

    pub fn to_slide(&self, p: Pos2) -> P {
        [(p.x - self.origin.x) / self.scale, (p.y - self.origin.y) / self.scale]
    }

    pub fn to_screen(&self, p: P) -> Pos2 {
        pos2(self.origin.x + p[0] * self.scale, self.origin.y + p[1] * self.scale)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle {
    Size(i8, i8),
    Turn,
    End(bool),
    Column(usize),
}

pub enum Drag {
    /// Pressed, but not moved far enough to be a drag.
    Pressed { at: Pos2, id: u64, again: bool, adding: bool },
    Move { from: P, items: Vec<(u64, f32, f32)>, bounds: [f32; 4] },
    Grab { handle: Handle, from: P, items: Vec<Item>, bounds: [f32; 4] },
    Marquee { from: P, before: Vec<u64> },
    Pan,
    Ink(Vec<P>),
    Erase,
    Type,
    Crop { from: P, crop: [f32; 4] },
}

/// Whether a point of the slide is on a layer.
pub fn contains(item: &Item, p: P, slack: f32) -> bool {
    let q = item.local(p);
    q[0] >= -slack && q[1] >= -slack && q[0] <= item.w + slack && q[1] <= item.h + slack
}

impl Designer {
    /// Topmost visible layer at a point.
    fn hit(&self, p: P) -> Option<&Item> {
        let slack = 3.0 / self.view.scale;
        self.slide().items.iter().rev().filter(|i| !i.hidden).find(|i| match &i.kind {
            // Only near the line itself, not in its whole box.
            Kind::Line(l) => {
                let q = i.local(p);
                let reach = (l.stroke.width * 0.8).max(7.0 / self.view.scale);
                let run = crate::design::shape::flatten(&crate::design::line_path(l.way, i.w, i.h, i.angle), 1.0);
                run.iter().flat_map(|l| l.0.windows(2)).any(|s| {
                    let d = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
                    let t = (((q[0] - s[0][0]) * d[0] + (q[1] - s[0][1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6)).clamp(0.0, 1.0);
                    (q[0] - s[0][0] - d[0] * t).hypot(q[1] - s[0][1] - d[1] * t) < reach
                })
            }
            Kind::Ink(ink) => {
                let q = i.local(p);
                let reach = (ink.width * 0.7).max(7.0 / self.view.scale);
                ink.points.iter().any(|s| (s[0] * i.w - q[0]).hypot(s[1] * i.h - q[1]) < reach)
            }
            _ => contains(i, p, slack),
        })
    }

    fn handles(&self) -> Vec<(Handle, Pos2)> {
        let chosen: Vec<&Item> = self.picked().filter(|i| !i.hidden).collect();
        if chosen.is_empty() || chosen.iter().any(|i| i.locked) || self.typing.is_some() || self.cropping.is_some() || self.tool != Tool::Select {
            return Vec::new();
        }
        let at = |p: P| self.view.to_screen(p);
        let mut out = Vec::new();
        if let [item] = chosen[..] {
            if let Kind::Line(_) = item.kind {
                return vec![(Handle::End(false), at(item.place([0.0, item.h / 2.0]))), (Handle::End(true), at(item.place([item.w, item.h / 2.0])))];
            }
            let small = item.w.min(item.h) * self.view.scale < 34.0;
            for (x, y) in [(0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let side = x == 0 || y == 0;
                let skip = match item.kind {
                    Kind::Text(_) => x == 0,
                    Kind::Icon(_) | Kind::Ink(_) => side,
                    _ => side && small,
                };
                if !skip {
                    out.push((Handle::Size(x, y), at(item.place([item.w * (x as f32 + 1.0) / 2.0, item.h * (y as f32 + 1.0) / 2.0]))));
                }
            }
            if let Kind::Table(t) = &item.kind {
                for c in 1..t.columns.len() {
                    out.push((Handle::Column(c), at(item.place([t.column(c).0 * item.w, item.h / 2.0]))));
                }
            }
            let (foot, middle) = (at(item.place([item.w / 2.0, item.h])), at(item.center()));
            let down = (foot - middle).normalized();
            out.push((Handle::Turn, foot + if down.is_finite() && down != Vec2::ZERO { down } else { vec2(0.0, 1.0) } * 26.0));
        } else {
            let b = self.bounds(&self.selection);
            for (x, y) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                out.push((Handle::Size(x, y), at([if x < 0 { b[0] } else { b[2] }, if y < 0 { b[1] } else { b[3] }])));
            }
            out.push((Handle::Turn, at([(b[0] + b[2]) / 2.0, b[3]]) + vec2(0.0, 26.0)));
        }
        out
    }

    fn handle_at(&self, p: Pos2) -> Option<Handle> {
        self.handles().into_iter().rev().find(|(h, at)| match h {
            Handle::Column(_) => {
                let item = self.first();
                (p.x - at.x).abs() < 4.0 && item.is_some_and(|i| i.angle == 0.0 && (p.y - at.y).abs() < i.h * self.view.scale / 2.0)
            }
            _ => at.distance(p) < 10.0,
        })
        .map(|h| h.0)
    }

    /// Nearest line of the slide or of another layer for one of the values. Returns the way to it and the line.
    fn snap(&self, values: &[f32], axis: usize, without: &[u64]) -> Option<(f32, f32)> {
        let whole = self.d().size[axis];
        let mut lines = vec![0.0, whole / 2.0, whole];
        for i in self.slide().items.iter().filter(|i| !i.hidden && !without.contains(&i.id)) {
            let b = i.bounds();
            lines.extend([b[axis], (b[axis] + b[axis + 2]) / 2.0, b[axis + 2]]);
        }
        let near = CATCH / self.view.scale;
        values.iter().flat_map(|v| lines.iter().map(move |l| (l - v, *l))).filter(|d| d.0.abs() < near).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    }

    pub(super) fn canvas(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        let p = pal();
        let window = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(window, Sense::click_and_drag());
        let painter = ui.painter_at(window);
        let now = ctx.input(|i| i.time);
        self.view.window = window;
        let size = self.d().size;
        if self.view.fitted {
            self.view.pan = Vec2::ZERO;
            self.view.scale = ((window.width() - 2.0 * MARGIN) / size[0]).min((window.height() - 2.0 * MARGIN) / size[1]).max(0.03);
        }
        if response.contains_pointer() {
            let (scroll, pinch, at) = ctx.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
            if let (Some(id), true) = (self.cropping, scroll.y != 0.0 || pinch != 1.0) {
                self.zoom_crop(id, pinch * (scroll.y * 0.003).exp());
            } else {
                if pinch != 1.0 {
                    self.view.zoom_at(pinch, at.unwrap_or(window.center()), now);
                }
                if scroll != Vec2::ZERO {
                    self.view.pan += scroll;
                    self.view.fitted = false;
                }
            }
        }
        // The slide never gets completely lost.
        let half = vec2(size[0], size[1]) * self.view.scale / 2.0;
        let reach = window.size() / 2.0 + half - Vec2::splat(60.0);
        self.view.pan = self.view.pan.clamp(-reach, reach);
        let ppp = ctx.pixels_per_point();
        let corner = window.center() + self.view.pan - half;
        self.view.origin = pos2((corner.x * ppp).round() / ppp, (corner.y * ppp).round() / ppp);
        let settling = now - self.view.zoomed < 0.18;
        self.paint.hold = settling || matches!(self.drag, Some(Drag::Grab { handle: Handle::Turn, .. }));
        if settling {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        self.typing_keys(ui);
        let guides = self.pointer(ui, &response, app);

        // The slide and its layers.
        let (origin, scale) = (self.view.origin, self.view.scale);
        let rect = Rect::from_min_size(origin, vec2(size[0], size[1]) * scale);
        painter.add(egui::Shadow { offset: [0, 4], blur: 22, spread: 0, color: Color32::from_black_alpha(if app.dark { 110 } else { 38 }) }.as_shape(rect, CornerRadius::ZERO));
        let cropping = self.cropping;
        {
            let design = self.design.as_ref().expect("open");
            let slide = &design.slides[self.page];
            let inner = painter.with_clip_rect(rect.intersect(window));
            let playing = self.preview.is_some();
            if !playing {
                self.paint.back(&inner, slide, design, rect, Color32::WHITE);
            }
            for item in slide.items.iter().filter(|i| !i.hidden && !playing) {
                if cropping == Some(item.id) {
                    // The whole picture shows faintly around the part that is used.
                    if let Kind::Picture(pic) = &item.kind {
                        let mut whole = item.clone();
                        whole.id = item.id ^ 0x5a5a;
                        whole.shadow = None;
                        whole.opacity = 0.35;
                        whole.w = item.w / pic.crop[2];
                        whole.h = item.h / pic.crop[3];
                        let left = if item.flip[0] { 1.0 - pic.crop[0] - pic.crop[2] } else { pic.crop[0] };
                        let top = if item.flip[1] { 1.0 - pic.crop[1] - pic.crop[3] } else { pic.crop[1] };
                        let middle = item.place([whole.w * (0.5 - left), whole.h * (0.5 - top)]);
                        whole.x = middle[0] - whole.w / 2.0;
                        whole.y = middle[1] - whole.h / 2.0;
                        whole.kind = Kind::Picture(crate::design::Picture { asset: pic.asset.clone(), adjust: pic.adjust, ..Default::default() });
                        self.paint.layer(&painter, &whole, &design.assets, origin, scale, Default::default());
                    }
                }
                if self.typing.as_ref().is_some_and(|t| t.id == item.id) && item.text().is_some_and(|t| t.curve != 0.0) {
                    let mut straight = item.straight();
                    straight.id = item.id ^ 0x3c3c;
                    self.paint.layer(&inner, &straight, &design.assets, origin, scale, Default::default());
                    continue;
                }
                self.paint.layer(&inner, item, &design.assets, origin, scale, Default::default());
            }
        }
        let shown = painter.with_clip_rect(rect.intersect(window));
        self.play(&shown, rect, scale);
        if let Some(Drag::Ink(points)) = &self.drag {
            let (color, width) = self.pen;
            let (width, alpha) = if self.tool == Tool::Marker { (width * 3.0, 0.45) } else { (width, 1.0) };
            let line: Vec<Pos2> = points.iter().map(|q| self.view.to_screen(*q)).collect();
            painter.add(Mark::line(line, Stroke::new((width * scale).max(1.0), crate::ui::theme::rgb(color).gamma_multiply(alpha))));
        }
        self.marks(&painter, &response);
        for (axis, at) in guides {
            let stroke = Stroke::new(1.0, Color32::from_rgb(236, 72, 153));
            let s = self.view.to_screen([at, at]);
            if axis == 0 { painter.vline(s.x, window.y_range(), stroke) } else { painter.hline(window.x_range(), s.y, stroke) };
        }
        if self.slide().items.is_empty() && self.drag.is_none() && self.carry.is_none() {
            let ink = if matches!(&self.slide().fill, Fill::Solid(c) if (c[0] as u32 + c[1] as u32 + c[2] as u32) < 380) { Color32::from_white_alpha(120) } else { Color32::from_black_alpha(90) };
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Choose a layout, or drag something here", egui::FontId::proportional(15.0), ink);
        }
        self.paint_typing(&painter, origin, scale);
        let quiet = self.drag.as_ref().is_none_or(|d| matches!(d, Drag::Pressed { .. }));
        if quiet && self.typing.is_none() && self.tool == Tool::Select && !self.selection.is_empty() && self.carry.is_none() && app.modal.is_none() {
            self.toolbar(ui, window);
        }
        self.drop_carry(&ctx);
        // Files over the window.
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            painter.rect(window.shrink(8.0), CornerRadius::same(12), p.accent.gamma_multiply(0.12), Stroke::new(2.0, p.accent), StrokeKind::Inside);
        }
    }

    /// Frames, handles and the outline of the layer under the pointer.
    fn marks(&self, painter: &Painter, response: &egui::Response) {
        let p = pal();
        let accent = p.accent;
        let at = |q: P| self.view.to_screen(q);
        let outline = |item: &Item, stroke: Stroke| painter.add(Mark::closed_line(item.corners().map(at).to_vec(), stroke));
        let busy = matches!(self.drag, Some(Drag::Move { .. } | Drag::Grab { .. } | Drag::Pan | Drag::Ink(_) | Drag::Erase));
        if !busy && self.tool == Tool::Select && self.cropping.is_none() && self.carry.is_none()
            && let Some(item) = response.hover_pos().and_then(|q| self.hit(self.view.to_slide(q))).filter(|i| !self.selection.contains(&i.id))
        {
            for id in self.with_group(item.id) {
                if let Some(i) = self.slide().item(id) {
                    outline(i, Stroke::new(1.5, accent.gamma_multiply(0.55)));
                }
            }
        }
        let chosen: Vec<&Item> = self.picked().collect();
        for i in &chosen {
            if !matches!(i.kind, Kind::Line(_)) {
                outline(i, Stroke::new(if chosen.len() > 1 { 1.0 } else { 1.8 }, if i.locked { p.weak } else { accent }));
            }
        }
        if chosen.len() > 1 {
            let b = self.bounds(&self.selection);
            painter.rect_stroke(Rect::from_two_pos(at([b[0], b[1]]), at([b[2], b[3]])), CornerRadius::ZERO, Stroke::new(1.5, accent), StrokeKind::Middle);
        }
        if matches!(self.drag, Some(Drag::Move { .. })) {
            return;
        }
        for (h, q) in self.handles() {
            match h {
                Handle::Column(_) => {}
                Handle::Turn => {
                    painter.circle(q, 10.0, Color32::WHITE, Stroke::new(1.0, Color32::from_black_alpha(60)));
                    crate::ui::icons::paint(painter, Rect::from_center_size(q, Vec2::splat(13.0)), Icon::RotateCw, Color32::from_gray(50));
                }
                Handle::Size(x, y) if x == 0 || y == 0 => {
                    let turn = chosen[0].angle.to_radians() + if y == 0 { std::f32::consts::FRAC_PI_2 } else { 0.0 };
                    let along = Vec2::angled(turn) * 7.0;
                    painter.line_segment([q - along, q + along], Stroke::new(7.0, Color32::from_black_alpha(70)));
                    painter.line_segment([q - along, q + along], Stroke::new(5.0, Color32::WHITE));
                    painter.circle_filled(q - along, 2.5, Color32::WHITE);
                    painter.circle_filled(q + along, 2.5, Color32::WHITE);
                }
                _ => {
                    painter.circle(q, 6.0, Color32::WHITE, Stroke::new(1.5, accent));
                }
            }
        }
        if let (Some(Drag::Marquee { from, .. }), Some(q)) = (&self.drag, painter.ctx().input(|i| i.pointer.latest_pos())) {
            painter.rect(Rect::from_two_pos(at(*from), q), CornerRadius::same(2), accent.gamma_multiply(0.14), Stroke::new(1.0, accent), StrokeKind::Middle);
        }
        // Size or angle next to the pointer.
        if let (Some(Drag::Grab { handle, .. }), Some(q), Some(i)) = (&self.drag, painter.ctx().input(|i| i.pointer.latest_pos()), self.first()) {
            let text = match handle {
                Handle::Turn => format!("{:.0}°", (i.angle + 180.0).rem_euclid(360.0) - 180.0),
                Handle::Column(_) => return,
                Handle::End(_) => format!("{:.0}", i.w),
                _ => format!("{:.0} × {:.0}", i.w, i.h),
            };
            let galley = painter.layout_no_wrap(text, egui::FontId::proportional(11.5), Color32::WHITE);
            let r = Rect::from_min_size(q + vec2(16.0, 18.0), galley.size() + vec2(14.0, 8.0));
            painter.rect_filled(r, CornerRadius::same(6), Color32::from_black_alpha(200));
            painter.galley(r.min + vec2(7.0, 4.0), galley, Color32::WHITE);
        }
    }

    /// Everything the mouse does. Returns the lines that things were caught by.
    fn pointer(&mut self, ui: &mut Ui, response: &egui::Response, app: &mut App) -> Vec<(usize, f32)> {
        let ctx = ui.ctx().clone();
        let (at, delta, pressed, down, middle, space, m) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.delta(), i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.button_down(PointerButton::Middle), i.key_down(Key::Space), i.modifiers));
        let Some(at) = at else { return Vec::new() };
        let p = self.view.to_slide(at);
        let mine = response.is_pointer_button_down_on();
        let space = space && self.typing.is_none() && !ctx.egui_wants_keyboard_input();
        if middle && mine && self.drag.is_none() {
            self.drag = Some(Drag::Pan);
        } else if pressed && mine {
            if self.typing.is_none() {
                ctx.memory_mut(|m| m.focused().inspect(|f| m.surrender_focus(*f)));
            }
            self.press(at, p, m, space);
        }
        if response.secondary_clicked() {
            self.finish_typing();
            let id = self.hit(p).map(|i| i.id);
            match id {
                Some(id) if !self.selection.contains(&id) => self.select(self.with_group(id)),
                None => self.select(Vec::new()),
                _ => {}
            }
        }
        if response.double_clicked() && self.tool == Tool::Select {
            self.double(p);
        }
        response.context_menu(|ui| self.menu(ui, app));

        // The pointer shows what a press would do.
        if response.hovered() || self.drag.is_some() {
            let over = match &self.drag {
                Some(Drag::Grab { handle, .. }) => Some(*handle),
                None | Some(Drag::Pressed { .. }) => self.handle_at(at),
                _ => None,
            };
            let turn = self.first().filter(|_| self.selection.len() == 1).map(|i| i.angle).unwrap_or(0.0);
            let icon = match (&self.drag, over) {
                (Some(Drag::Pan), _) => CursorIcon::Grabbing,
                _ if space => CursorIcon::Grab,
                (Some(Drag::Move { .. }), _) => CursorIcon::Move,
                (Some(Drag::Crop { .. }), _) => CursorIcon::Grabbing,
                (_, Some(Handle::Turn)) => CursorIcon::Alias,
                (_, Some(Handle::End(_))) => CursorIcon::Crosshair,
                (_, Some(Handle::Column(_))) => CursorIcon::ResizeColumn,
                (_, Some(Handle::Size(x, y))) => {
                    let angle = (y as f32).atan2(x as f32).to_degrees() + turn;
                    match ((angle.rem_euclid(180.0) + 22.5) / 45.0) as i32 % 4 {
                        0 => CursorIcon::ResizeHorizontal,
                        1 => CursorIcon::ResizeNwSe,
                        2 => CursorIcon::ResizeVertical,
                        _ => CursorIcon::ResizeNeSw,
                    }
                }
                _ if self.tool != Tool::Select => CursorIcon::Crosshair,
                _ if self.cropping.is_some() => CursorIcon::Grab,
                _ => match self.hit(p) {
                    Some(i) if self.typing.as_ref().is_some_and(|t| t.id == i.id) => CursorIcon::Text,
                    Some(i) if !i.locked => CursorIcon::Move,
                    _ => CursorIcon::Default,
                },
            };
            ctx.set_cursor_icon(icon);
        }

        let mut guides = Vec::new();
        let Some(drag) = self.drag.take() else { return guides };
        if !(down || middle) {
            self.release(drag, p);
            return guides;
        }
        self.drag = Some(match drag {
            Drag::Pressed { at: start, id, again, adding } => {
                if start.distance(at) < 4.0 {
                    Drag::Pressed { at: start, id, again, adding }
                } else {
                    if m.alt {
                        let copies = crate::design::fresh(&self.picked().cloned().collect::<Vec<_>>());
                        let ids = copies.iter().map(|i| i.id).collect();
                        self.slide_mut().items.extend(copies);
                        self.selection = ids;
                    }
                    let items: Vec<_> = self.picked().filter(|i| !i.locked).map(|i| (i.id, i.x, i.y)).collect();
                    let ids: Vec<u64> = items.iter().map(|i| i.0).collect();
                    if ids.is_empty() { Drag::Marquee { from: self.view.to_slide(start), before: Vec::new() } } else { Drag::Move { from: self.view.to_slide(start), bounds: self.bounds(&ids), items } }
                }
            }
            Drag::Move { from, items, bounds } => {
                let mut d = [p[0] - from[0], p[1] - from[1]];
                if m.shift {
                    let small = if d[0].abs() > d[1].abs() { 1 } else { 0 };
                    d[small] = 0.0;
                }
                if !m.command {
                    let ids: Vec<u64> = items.iter().map(|i| i.0).collect();
                    for a in 0..2 {
                        if m.shift && d[a] == 0.0 {
                            continue;
                        }
                        let (low, high) = (bounds[a] + d[a], bounds[a + 2] + d[a]);
                        if let Some((way, line)) = self.snap(&[low, (low + high) / 2.0, high], a, &ids) {
                            d[a] += way;
                            guides.push((a, line));
                        }
                    }
                }
                for (id, x, y) in &items {
                    if let Some(i) = self.slide_mut().item_mut(*id) {
                        (i.x, i.y) = (x + d[0], y + d[1]);
                    }
                }
                Drag::Move { from, items, bounds }
            }
            Drag::Grab { handle, from, items, bounds } => {
                self.grab(handle, from, p, &items, bounds, m, &mut guides);
                Drag::Grab { handle, from, items, bounds }
            }
            Drag::Marquee { from, before } => {
                let (low, high) = ([from[0].min(p[0]), from[1].min(p[1])], [from[0].max(p[0]), from[1].max(p[1])]);
                let mut ids = before.clone();
                for i in self.slide().items.iter().filter(|i| !i.hidden && !i.locked) {
                    let b = i.bounds();
                    if b[0] < high[0] && b[2] > low[0] && b[1] < high[1] && b[3] > low[1] {
                        ids.extend(self.with_group(i.id));
                    }
                }
                ids.sort_unstable();
                ids.dedup();
                self.selection = ids;
                Drag::Marquee { from, before }
            }
            Drag::Pan => {
                self.view.pan += delta;
                self.view.fitted = false;
                Drag::Pan
            }
            Drag::Ink(mut points) => {
                if points.last().is_none_or(|l| (l[0] - p[0]).hypot(l[1] - p[1]) * self.view.scale > 1.5) {
                    points.push(p);
                }
                Drag::Ink(points)
            }
            Drag::Erase => {
                let reach = 10.0 / self.view.scale;
                self.slide_mut().items.retain(|i| match &i.kind {
                    Kind::Ink(ink) if !i.locked => {
                        let q = i.local(p);
                        !ink.points.iter().any(|s| (s[0] * i.w - q[0]).hypot(s[1] * i.h - q[1]) < reach + ink.width / 2.0)
                    }
                    _ => true,
                });
                Drag::Erase
            }
            Drag::Type => {
                self.type_at(p, true);
                Drag::Type
            }
            Drag::Crop { from, crop } => {
                if let Some(item) = self.cropping.and_then(|id| self.slide_mut().item_mut(id)) {
                    let (a, b) = (item.local(from), item.local(p));
                    let flip = item.flip.map(|f| if f { -1.0 } else { 1.0 });
                    let (w, h) = (item.w, item.h);
                    if let Kind::Picture(pic) = &mut item.kind {
                        pic.crop[0] = (crop[0] - (b[0] - a[0]) / w * crop[2] * flip[0]).clamp(0.0, 1.0 - crop[2]);
                        pic.crop[1] = (crop[1] - (b[1] - a[1]) / h * crop[3] * flip[1]).clamp(0.0, 1.0 - crop[3]);
                    }
                }
                Drag::Crop { from, crop }
            }
        });
        guides
    }

    fn press(&mut self, at: Pos2, p: P, m: Modifiers, space: bool) {
        if space {
            self.drag = Some(Drag::Pan);
            return;
        }
        match self.tool {
            Tool::Pen | Tool::Marker => {
                self.drag = Some(Drag::Ink(vec![p]));
                return;
            }
            Tool::Eraser => {
                self.drag = Some(Drag::Erase);
                return;
            }
            Tool::Select => {}
        }
        if let Some(t) = &self.typing {
            if self.slide().item(t.id).is_some_and(|i| contains(i, p, 4.0 / self.view.scale)) {
                self.type_at(p, m.shift);
                self.drag = Some(Drag::Type);
                return;
            }
            self.finish_typing();
        }
        if let Some(id) = self.cropping {
            if let Some(Kind::Picture(pic)) = self.slide().item(id).filter(|i| contains(i, p, 0.0)).map(|i| &i.kind) {
                self.drag = Some(Drag::Crop { from: p, crop: pic.crop });
                return;
            }
            self.cropping = None;
        }
        if let Some(handle) = self.handle_at(at) {
            let items: Vec<Item> = self.picked().cloned().collect();
            self.drag = Some(Drag::Grab { handle, from: p, bounds: self.bounds(&self.selection), items });
            return;
        }
        let Some(id) = self.hit(p).map(|i| i.id) else {
            if !m.shift {
                self.select(Vec::new());
                self.inside = None;
            }
            self.drag = Some(Drag::Marquee { from: p, before: self.selection.clone() });
            return;
        };
        // Leaving the opened group closes it.
        if self.inside.is_some() && self.slide().item(id).and_then(|i| i.group) != self.inside {
            self.inside = None;
        }
        let ids = self.with_group(id);
        let had = self.selection.contains(&id);
        let again = had && self.selection.len() == 1;
        let adding = m.shift || m.command;
        if adding {
            let mut now = self.selection.clone();
            if had { now.retain(|i| !ids.contains(i)) } else { now.extend(ids) }
            self.select(now);
        } else if !had {
            self.select(ids);
        }
        if self.selection.contains(&id) {
            self.drag = Some(Drag::Pressed { at, id, again, adding });
        }
    }

    fn release(&mut self, drag: Drag, p: P) {
        match drag {
            // A second click on a text starts typing.
            Drag::Pressed { id, again: true, adding: false, .. } if self.slide().item(id).is_some_and(|i| matches!(i.kind, Kind::Text(_)) && !i.locked) => self.begin_typing(id, Some(p)),
            Drag::Pressed { id, adding: false, .. } if self.selection.len() > 1 => {
                // A click on one of several chosen layers leaves only that one.
                let ids = self.with_group(id);
                if ids.len() < self.selection.len() {
                    self.select(ids);
                }
            }
            Drag::Ink(points) => {
                let (color, width) = self.pen;
                let marker = self.tool == Tool::Marker;
                let width = if marker { width * 3.0 } else { width };
                let b = bounds_of(&points);
                let (w, h) = ((b[2] - b[0]).max(1.0), (b[3] - b[1]).max(1.0));
                let mut points: Vec<P> = points.iter().map(|q| [(q[0] - b[0]) / w, (q[1] - b[1]) / h]).collect();
                if points.len() == 1 {
                    points.push([points[0][0] + 0.5, points[0][1]]);
                }
                let item = Item { opacity: if marker { 0.45 } else { 1.0 }, ..Item::new(b[0], b[1], w, h, Kind::Ink(Ink { points, color, width })) };
                self.slide_mut().items.push(item);
            }
            _ => {}
        }
    }

    fn double(&mut self, p: P) {
        if self.typing.is_some() {
            return self.select_word();
        }
        let Some(item) = self.hit(p).cloned() else {
            if self.cropping.is_none() {
                self.side = Side::Edit;
            }
            return;
        };
        if item.locked {
            return;
        }
        // The first double-click opens a group, the next one works on the layer in it.
        if item.group.is_some() && self.inside != item.group {
            self.inside = item.group;
            self.select(vec![item.id]);
            return;
        }
        match &item.kind {
            Kind::Text(_) | Kind::Shape(_) | Kind::Table(_) => self.begin_typing(item.id, Some(p)),
            Kind::Picture(pic) if !pic.asset.is_empty() => {
                self.select(vec![item.id]);
                self.cropping = Some(item.id);
            }
            Kind::Picture(_) => self.section = Section::Pictures,
            _ => self.side = Side::Edit,
        }
        self.drag = None;
    }

    /// Resizes or turns what was grabbed.
    #[allow(clippy::too_many_arguments)]
    fn grab(&mut self, handle: Handle, from: P, p: P, items: &[Item], bounds: [f32; 4], m: Modifiers, guides: &mut Vec<(usize, f32)>) {
        let put = |s: &mut Self, item: Item| {
            if let Some(i) = s.slide_mut().item_mut(item.id) {
                *i = item;
            }
        };
        let least = 6.0 / self.view.scale.max(0.2);
        match (handle, items) {
            (Handle::Turn, _) => {
                let c = if let [i] = items { i.center() } else { [(bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0] };
                let angle = |q: P| (q[1] - c[1]).atan2(q[0] - c[0]).to_degrees();
                let mut turn = angle(p) - angle(from);
                let base = if let [i] = items { i.angle } else { 0.0 };
                let whole = base + turn;
                let step = if m.shift { 15.0 } else { 45.0 };
                let near = (whole / step).round() * step;
                if m.shift || (!m.command && (whole - near).abs() < 3.0) {
                    turn = near - base;
                }
                let (sin, cos) = turn.to_radians().sin_cos();
                for i in items {
                    let q = i.center();
                    let (x, y) = (q[0] - c[0], q[1] - c[1]);
                    let to = [c[0] + x * cos - y * sin, c[1] + x * sin + y * cos];
                    put(self, Item { x: to[0] - i.w / 2.0, y: to[1] - i.h / 2.0, angle: (i.angle + turn).rem_euclid(360.0), ..i.clone() });
                }
            }
            (Handle::End(last), [item]) => {
                let Kind::Line(line) = &item.kind else { return };
                let mut ends = [item.place([0.0, item.h / 2.0]), item.place([item.w, item.h / 2.0])];
                let fixed = ends[1 - last as usize];
                let mut to = p;
                if m.shift {
                    let (x, y) = (p[0] - fixed[0], p[1] - fixed[1]);
                    let a = (y.atan2(x).to_degrees() / 15.0).round() * 15.0;
                    let r = x.hypot(y);
                    to = [fixed[0] + r * a.to_radians().cos(), fixed[1] + r * a.to_radians().sin()];
                } else if !m.command {
                    // Straight lines come easily.
                    for a in 0..2 {
                        if (to[a] - fixed[a]).abs() < CATCH / self.view.scale {
                            to[a] = fixed[a];
                        }
                    }
                }
                ends[last as usize] = to;
                let new = line_between(ends[0], ends[1], line.clone());
                put(self, Item { x: new.x, y: new.y, w: new.w, h: new.h, angle: new.angle, ..item.clone() });
            }
            (Handle::Column(c), [item]) => {
                let mut item = item.clone();
                let x = item.local(p)[0] / item.w;
                if let Kind::Table(t) = &mut item.kind {
                    let sum: f32 = t.columns.iter().sum();
                    let (left, both) = (t.column(c - 1).0, t.column(c - 1).1 + t.column(c).1);
                    let w = (x - left).clamp(both.min(0.04), (both - 0.04).max(both.min(0.04)));
                    t.columns[c - 1] = w * sum;
                    t.columns[c] = (both - w) * sum;
                }
                item.fit();
                put(self, item);
            }
            (Handle::Size(hx, hy), [o]) => {
                let corner = hx != 0 && hy != 0;
                let text = matches!(o.kind, Kind::Text(_));
                let keeps = matches!(o.kind, Kind::Picture(_) | Kind::Icon(_) | Kind::Ink(_));
                let prop = corner && (text || keeps != m.shift);
                let mut to = p;
                if o.angle == 0.0 && !prop && !m.command {
                    for (a, h) in [hx, hy].into_iter().enumerate() {
                        if h != 0 && let Some((way, line)) = self.snap(&[to[a]], a, &[o.id]) {
                            to[a] += way;
                            guides.push((a, line));
                        }
                    }
                }
                let (a, b) = (o.local(from), o.local(to));
                let mut w = if hx != 0 { (o.w + (b[0] - a[0]) * hx as f32).max(least) } else { o.w };
                let mut h = if hy != 0 { (o.h + (b[1] - a[1]) * hy as f32).max(least) } else { o.h };
                let mut n = o.clone();
                if prop {
                    let k = (w / o.w).max(h / o.h).max(least / o.w.min(o.h).max(least));
                    if text {
                        n.scale(k, [0.0, 0.0]);
                    }
                    (w, h) = (o.w * k, o.h * k);
                }
                (n.w, n.h) = (w, h);
                if let Kind::Picture(pic) = &mut n.kind {
                    pic.crop = refit(pic.crop, [o.w, o.h], [w, h]);
                }
                n.fit();
                // The opposite side stays where it is. Text grows downwards.
                let hold = |i: &Item| {
                    let y = match hy {
                        1 => 0.0,
                        -1 => i.h,
                        _ if text => 0.0,
                        _ => i.h / 2.0,
                    };
                    i.place([i.w * (1.0 - hx as f32) / 2.0, y])
                };
                let (want, is) = (hold(o), hold(&n));
                n.x += want[0] - is[0];
                n.y += want[1] - is[1];
                put(self, n);
            }
            (Handle::Size(hx, hy), _) => {
                let hold = [if hx > 0 { bounds[0] } else { bounds[2] }, if hy > 0 { bounds[1] } else { bounds[3] }];
                let (w, h) = ((bounds[2] - bounds[0]).max(1.0), (bounds[3] - bounds[1]).max(1.0));
                let k = ((w + (p[0] - from[0]) * hx as f32) / w).max((h + (p[1] - from[1]) * hy as f32) / h).max(0.03);
                for i in items {
                    let mut i = i.clone();
                    i.scale(k, hold);
                    put(self, i);
                }
            }
            _ => {}
        }
    }

    pub(super) fn zoom_crop(&mut self, id: u64, k: f32) {
        let Some(item) = self.slide().item(id) else { return };
        let Kind::Picture(pic) = &item.kind else { return };
        let Some(asset) = self.d().assets.get(&pic.asset) else { return };
        let most = super::cover(asset.size[0] as f32 / asset.size[1] as f32, item.w / item.h);
        let c = pic.crop;
        let w = (c[2] / k).clamp(most[2] * 0.08, most[2]);
        let h = most[3] * w / most[2];
        let new = [(c[0] + (c[2] - w) / 2.0).clamp(0.0, 1.0 - w), (c[1] + (c[3] - h) / 2.0).clamp(0.0, 1.0 - h), w, h];
        if let Some(Kind::Picture(pic)) = self.slide_mut().item_mut(id).map(|i| &mut i.kind) {
            pic.crop = new;
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Menus

    fn toolbar(&mut self, ui: &mut Ui, window: Rect) {
        let ids = self.selection.clone();
        let b = self.bounds(&ids);
        let (top, bottom) = (self.view.to_screen([(b[0] + b[2]) / 2.0, b[1]]), self.view.to_screen([0.0, b[3]]).y);
        let y = if top.y - 52.0 > window.top() + 4.0 { top.y - 52.0 } else { (bottom + 44.0).min(window.bottom() - 44.0) };
        let locked = self.picked().all(|i| i.locked);
        let grouped = self.first().and_then(|i| i.group).filter(|g| self.picked().all(|i| i.group == Some(*g)) && self.inside.is_none());
        let single = self.first().filter(|_| ids.len() == 1).cloned();
        let mut act = None;
        let area = egui::Area::new(Id::unique("design-toolbar")).order(egui::Order::Middle).pivot(egui::Align2::CENTER_TOP).fixed_pos(pos2(top.x, y)).constrain_to(window.shrink(6.0));
        area.show(ui.ctx(), |ui| {
            let p = pal();
            egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(11)).inner_margin(egui::Margin::same(4)).shadow(egui::Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(45) }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let mut button = |icon: Icon, tip: &str, what: &'static str| {
                        if widgets::icon_button(ui, icon, tip, true).clicked() {
                            act = Some(what);
                        }
                    };
                    if !locked {
                        match single.as_ref().map(|i| &i.kind) {
                            Some(Kind::Text(_) | Kind::Shape(_) | Kind::Table(_)) => button(Icon::Pencil, "Type (double-click)", "type"),
                            Some(Kind::Picture(p)) if !p.asset.is_empty() => button(Icon::Crop, "Choose the visible part (double-click)", "crop"),
                            Some(Kind::Picture(_)) => button(Icon::Image, "Choose a picture", "picture"),
                            _ => {}
                        }
                        if grouped.is_some() {
                            button(Icon::Ungroup, "Ungroup (Ctrl+Shift+G)", "ungroup");
                        } else if ids.len() > 1 {
                            button(Icon::Group, "Group (Ctrl+G)", "group");
                        }
                        button(Icon::BringFront, "One layer up (Ctrl+])", "up");
                        button(Icon::SendBack, "One layer down (Ctrl+[)", "down");
                    }
                    button(Icon::Copy, "Duplicate (Ctrl+D)", "copy");
                    button(if locked { Icon::Unlock } else { Icon::Lock }, if locked { "Unlock" } else { "Lock, so that it cannot be moved" }, "lock");
                    if !locked {
                        button(Icon::Trash, "Delete (Del)", "delete");
                    }
                });
            });
        });
        let Some(act) = act else { return };
        match act {
            "type" => self.begin_typing(ids[0], None),
            "crop" => self.cropping = Some(ids[0]),
            "picture" => self.section = Section::Pictures,
            "ungroup" => self.ungroup(),
            "group" => self.group(),
            "up" => self.restack(true, false),
            "down" => self.restack(false, false),
            "copy" => self.duplicate(),
            "lock" => self.lock(!locked),
            _ => self.delete(),
        }
    }

    pub(super) fn lock(&mut self, on: bool) {
        let ids = self.selection.clone();
        self.slide_mut().items.iter_mut().filter(|i| ids.contains(&i.id)).for_each(|i| i.locked = on);
    }

    fn menu(&mut self, ui: &mut Ui, app: &mut App) {
        widgets::menu_setup(ui, 246.0);
        let n = self.selection.len();
        let some = n > 0;
        let ctx = ui.ctx().clone();
        let locked = some && self.picked().all(|i| i.locked);
        if some {
            if widgets::command(ui, Icon::Scissors, "Cut", "Ctrl+X", !locked) {
                self.copy(&ctx);
                self.delete();
            }
            if widgets::command(ui, Icon::Copy, "Copy", "Ctrl+C", true) {
                self.copy(&ctx);
            }
        }
        if widgets::command(ui, Icon::Clipboard, "Paste", "Ctrl+V", !self.clip.items.is_empty()) {
            self.paste(super::CLIP_MARK);
        }
        if !some {
            if widgets::command(ui, Icon::Check, "Select everything", "Ctrl+A", true) {
                let ids = self.slide().items.iter().filter(|i| !i.locked && !i.hidden).map(|i| i.id).collect();
                self.select(ids);
            }
            if widgets::command(ui, Icon::Fit, "Fit into the window", "Ctrl+0", true) {
                self.view.fit();
            }
            return;
        }
        if widgets::command(ui, Icon::Plus, "Duplicate", "Ctrl+D", true) {
            self.duplicate();
        }
        widgets::menu_line(ui);
        for (icon, label, keys, up, all) in [
            (Icon::BringFront, "Bring to the front", "Ctrl+Shift+]", true, true),
            (Icon::ArrowUp, "One layer up", "Ctrl+]", true, false),
            (Icon::ArrowDown, "One layer down", "Ctrl+[", false, false),
            (Icon::SendBack, "Send to the back", "Ctrl+Shift+[", false, true),
        ] {
            if widgets::command(ui, icon, label, keys, !locked) {
                self.restack(up, all);
            }
        }
        widgets::menu_line(ui);
        if n > 1 && widgets::command(ui, Icon::Group, "Group", "Ctrl+G", !locked) {
            self.group();
        }
        if self.picked().any(|i| i.group.is_some()) && widgets::command(ui, Icon::Ungroup, "Ungroup", "Ctrl+Shift+G", !locked) {
            self.ungroup();
        }
        if widgets::command(ui, if locked { Icon::Unlock } else { Icon::Lock }, if locked { "Unlock" } else { "Lock" }, "", true) {
            self.lock(!locked);
        }
        if n == 1 && widgets::command(ui, Icon::Palette, "Copy the style", "Ctrl+Alt+C", true) {
            self.copy_style();
        }
        if widgets::command(ui, Icon::Palette, "Paste the style", "Ctrl+Alt+V", self.style.is_some() && !locked) {
            self.paste_style();
        }
        if widgets::command(ui, Icon::Star, "Save as my component", "", true) {
            self.keep_component(app);
        }
        let photo = self.first().filter(|_| n == 1).and_then(|i| if let Kind::Picture(p) = &i.kind { Some(p.asset.clone()) } else { None }).filter(|a| !a.is_empty());
        if let Some(asset) = photo
            && widgets::command(ui, Icon::Image, "Use as the background", "", !locked)
        {
            self.delete();
            self.slide_mut().picture = asset;
        }
        widgets::menu_line(ui);
        if widgets::command(ui, Icon::Trash, "Delete", "Del", !locked) {
            self.delete();
        }
    }

    pub(super) fn keep_component(&mut self, app: &mut App) {
        let items: Vec<Item> = self.picked().cloned().collect();
        let words = items.iter().filter_map(|i| i.text()).map(|t| t.string()).find(|t| !t.trim().is_empty());
        let name: String = items.iter().map(|i| i.name.clone()).find(|n| !n.is_empty()).or(words).unwrap_or_else(|| items[0].label()).lines().next().unwrap_or("Component").chars().take(40).collect();
        match library::save_component(&name, &items, self.d(), &self.sketches) {
            Ok(()) => {
                self.components = None;
                self.paint.forget_art("mine");
                app.notify(format!("\"{name}\" is now in Elements, under My components."), ToastKind::Success);
            }
            Err(e) => app.notify(format!("The component could not be saved: {e:#}"), ToastKind::Error),
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Dragging out of the panels

    pub(super) fn carry_ghost(&mut self, ctx: &egui::Context) {
        let Some(carry) = &self.carry else { return };
        let Some(at) = ctx.input(|i| i.pointer.latest_pos()) else { return };
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        let b = bounds_of(&carry.items.iter().flat_map(|i| i.corners()).collect::<Vec<_>>());
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("design-carry")));
        let scale = self.view.scale;
        let origin = at - vec2(b[0] + b[2], b[1] + b[3]) / 2.0 * scale;
        let design = self.design.as_ref().expect("open");
        let faint = super::paint::Pose { alpha: 0.8, ..Default::default() };
        for item in &carry.items {
            self.paint.layer(&painter, item, &design.assets, origin, scale, faint);
        }
        if ctx.input(|i| !i.pointer.primary_down()) {
            self.carry = None;
        }
    }

    fn drop_carry(&mut self, ctx: &egui::Context) {
        let (released, at) = ctx.input(|i| (i.pointer.primary_released(), i.pointer.latest_pos()));
        if !released || !at.is_some_and(|p| self.view.window.contains(p)) {
            return;
        }
        let (Some(carry), Some(at)) = (self.carry.take(), at) else { return };
        let p = self.view.to_slide(at);
        if let [Item { kind: Kind::Picture(pic), .. }] = &carry.items[..]
            && !pic.asset.is_empty()
        {
            let key = pic.asset.clone();
            return self.place_picture(&key, Some(p));
        }
        self.add(carry.items.into_iter().map(|i| Item { id: new_id(), ..i }).collect(), Some(p));
    }

    pub fn drop_point(&self, ctx: &egui::Context) -> Option<P> {
        ctx.input(|i| i.pointer.latest_pos()).filter(|p| self.view.window.contains(*p)).map(|p| self.view.to_slide(p))
    }

    /// Cell of the chosen table that is being typed in, for adding rows next to it.
    pub(super) fn table_cell(&self) -> Option<(usize, usize)> {
        self.typing.as_ref().and_then(|t: &typing::Typing| t.cell)
    }
}

/// Part of a picture after its frame got new proportions: nothing is stretched.
fn refit(crop: [f32; 4], old: P, new: P) -> [f32; 4] {
    let (w, h) = (crop[2] * new[0] / old[0], crop[3] * new[1] / old[1]);
    if (new[0] / old[0] - new[1] / old[1]).abs() < 1e-4 {
        return crop;
    }
    let f = (1.0 / w).min(1.0 / h).min(1.0);
    let (w, h) = (w * f, h * f);
    [(crop[0] + (crop[2] - w) / 2.0).clamp(0.0, 1.0 - w), (crop[1] + (crop[3] - h) / 2.0).clamp(0.0, 1.0 - h), w, h]
}
