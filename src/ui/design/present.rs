//! Showing the slides: on the whole screen, in the window, or on a second screen with notes for the speaker on the first.

use std::collections::HashMap;
use std::time::Instant;

use egui::{Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Key, Layout, Margin, Modifiers, Painter, PointerButton, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};

use super::Designer;
use super::paint::Paint;
use super::panels::picture;
use crate::design::show::{self, Pose, Steps};
use crate::design::{Design, Item, Kind, P, Rgb, Slide, Transition, new_id, pdf};
use crate::ui::icons::Icon;
use crate::ui::theme::{self, pal};
use crate::ui::{anim, widgets, window};

const CHANGE: f64 = 0.5;
const MORPH: f64 = 0.8;
const TITLE: &str = "PDF Studio slides";
/// Long enough ago for everything to be in its place.
const LONG_AGO: f64 = -1000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// The whole screen the app is on.
    Screen,
    /// Inside the window, which stays as it is.
    Window,
    /// The slides on another screen; this one shows notes, the next slide and the time.
    Speaker,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pen {
    Off,
    Laser,
    Draw,
    Erase,
}

struct Stroke2 {
    color: Rgb,
    width: f32,
    points: Vec<P>,
}

pub struct Present {
    way: Way,
    /// Slides that are shown, as indexes into the design.
    order: Vec<usize>,
    at: usize,
    from: Option<usize>,
    /// Clicks made on this slide.
    done: usize,
    /// When the slide and the last step on it came in.
    since: f64,
    stepped: f64,
    clock: Instant,
    /// After the last slide.
    over: bool,
    black: bool,
    notes: bool,
    grid: bool,
    paused: bool,
    moved: f64,
    was_max: bool,
    digits: String,
    pen: Pen,
    ink: Rgb,
    drawn: HashMap<usize, Vec<Stroke2>>,
    drawing: bool,
    /// Where the laser was, with the time.
    trail: Vec<(P, f64)>,
    /// Which of the other screens shows the slides.
    screen: usize,
    note_size: f32,
}

/// What somebody asked for with a key, the mouse or a button.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Next,
    Back,
    To(usize),
    Black,
    Notes,
    Grid,
    Pause,
    Pen(Pen2),
    Clear,
    Screen,
    Stop,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pen2 {
    Laser,
    Draw,
    Erase,
}

impl Present {
    pub fn whole(&self) -> bool {
        self.way != Way::Window
    }

    #[cfg(feature = "uidriver")]
    pub fn describe(&self) -> String {
        format!("{:?} {}/{} click {} {}", self.way, self.at + 1, self.order.len(), self.done, if self.over { "over" } else { "" })
    }

    fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64()
    }

    fn page(&self) -> usize {
        self.order[self.at.min(self.order.len() - 1)]
    }

    fn go(&mut self, to: usize, forward: bool, clicks: usize) {
        let now = self.now();
        self.from = forward.then_some(self.at);
        self.at = to;
        self.over = false;
        // Backwards and by number, slides are just there.
        self.done = clicks;
        self.since = if forward { now } else { LONG_AGO };
        self.stepped = if forward { now } else { LONG_AGO };
        self.trail.clear();
    }

    /// Returns true when presenting ends.
    fn act(&mut self, act: Act, design: &Design) -> bool {
        let now = self.now();
        let pen = |p: &mut Pen, new: Pen| *p = if *p == new { Pen::Off } else { new };
        match act {
            Act::Next if self.black => self.black = false,
            Act::Next if self.over => return true,
            Act::Next => {
                let clicks = Steps::of(&design.slides[self.page()]).clicks;
                if self.done < clicks {
                    self.done += 1;
                    self.stepped = now;
                } else if self.at + 1 < self.order.len() {
                    self.go(self.at + 1, true, 0);
                } else if design.repeat {
                    self.go(0, true, 0);
                    // The change comes from the last slide.
                    self.from = Some(self.order.len() - 1);
                } else {
                    self.over = true;
                }
            }
            Act::Back if self.black => self.black = false,
            Act::Back if self.over => self.over = false,
            Act::Back => {
                if self.done > 0 {
                    self.done -= 1;
                    self.stepped = LONG_AGO;
                } else if self.at > 0 {
                    let to = self.at - 1;
                    let clicks = Steps::of(&design.slides[self.order[to]]).clicks;
                    self.go(to, false, clicks);
                }
            }
            Act::To(i) => {
                self.grid = false;
                self.black = false;
                self.go(i.min(self.order.len() - 1), false, 0);
                self.since = now;
                self.stepped = now;
            }
            Act::Black => self.black = !self.black,
            Act::Notes => self.notes = !self.notes,
            Act::Grid => self.grid = !self.grid,
            Act::Pause => {
                self.paused = !self.paused;
                self.stepped = now;
            }
            Act::Pen(Pen2::Laser) => pen(&mut self.pen, Pen::Laser),
            Act::Pen(Pen2::Draw) => pen(&mut self.pen, Pen::Draw),
            Act::Pen(Pen2::Erase) => pen(&mut self.pen, Pen::Erase),
            Act::Clear => _ = self.drawn.remove(&self.page()),
            Act::Screen => self.screen += 1,
            Act::Stop if self.grid => self.grid = false,
            Act::Stop if self.pen != Pen::Off => self.pen = Pen::Off,
            Act::Stop => return true,
        }
        false
    }

    /// Keys mean the same on both screens.
    fn keys(&mut self, ctx: &egui::Context) -> Option<Act> {
        let pressed = |keys: &[Key]| ctx.input_mut(|i| keys.iter().any(|k| i.consume_key(Modifiers::NONE, *k)));
        for (n, key) in [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9].into_iter().enumerate() {
            if pressed(&[key]) && self.digits.len() < 4 {
                self.digits.push((b'0' + n as u8) as char);
            }
        }
        if pressed(&[Key::Enter]) {
            // A number and Enter goes to that slide of the design.
            return Some(match std::mem::take(&mut self.digits).parse::<usize>() {
                Ok(n) if n > 0 => Act::To(self.order.iter().position(|i| *i + 1 >= n).unwrap_or(self.order.len() - 1)),
                _ => Act::Next,
            });
        }
        let table: [(&[Key], Act); 13] = [
            (&[Key::ArrowRight, Key::ArrowDown, Key::Space, Key::PageDown, Key::N], Act::Next),
            (&[Key::ArrowLeft, Key::ArrowUp, Key::PageUp, Key::Backspace, Key::P], Act::Back),
            (&[Key::Home], Act::To(0)),
            (&[Key::End], Act::To(usize::MAX)),
            (&[Key::B, Key::Period], Act::Black),
            (&[Key::S], Act::Notes),
            (&[Key::G], Act::Grid),
            (&[Key::K], Act::Pause),
            (&[Key::L], Act::Pen(Pen2::Laser)),
            (&[Key::D], Act::Pen(Pen2::Draw)),
            (&[Key::E], Act::Pen(Pen2::Erase)),
            (&[Key::C], Act::Clear),
            (&[Key::Escape, Key::F5], Act::Stop),
        ];
        // The key that started it may still be held down.
        if self.now() < 0.6 {
            pressed(&[Key::F5]);
        }
        let act = table.iter().find(|(keys, _)| pressed(keys)).map(|(_, a)| *a);
        if act.is_some() {
            self.digits.clear();
        }
        act
    }
}

/// The largest place for a slide in a room.
fn fitted(size: P, room: Rect) -> (Rect, f32) {
    let scale = (room.width() / size[0]).min(room.height() / size[1]).max(0.001);
    // On whole points, so that no edge shines through.
    let area = Rect::from_center_size(room.center(), vec2(size[0], size[1]) * scale);
    (area.translate(area.min.round() - area.min), scale)
}

/// Draws the slide as it is at this moment. Returns true while something moves.
fn draw(paint: &mut Paint, painter: &Painter, design: &Design, show: &Present, area: Rect, scale: f32) -> bool {
    let now = show.now();
    let unit = design.size[0].min(design.size[1]) / 1080.0;
    let slide = &design.slides[show.page()];
    let steps = Steps::of(slide);
    let way = if anim::enabled() { slide.transition } else { Transition::None };
    let old = show.from.map(|i| &design.slides[show.order[i.min(show.order.len() - 1)]]);
    let length = if way == Transition::Morph { MORPH } else { CHANGE };
    let age = now - show.since;
    let t = if old.is_none() || way == Transition::None { 1.0 } else { anim::ease_in_out((age / length).min(1.0) as f32) };
    let painter = painter.with_clip_rect(area.intersect(painter.clip_rect()));
    let white = Color32::WHITE;
    let changing = if way == Transition::None || old.is_none() { 0.0 } else { length * 0.6 };
    let stepped = (now - show.stepped - if show.done == 0 { changing } else { 0.0 }) as f32;
    let moving = |i: &Item| if anim::enabled() { show::moving(i.motion, now as f32, unit) } else { Pose::default() };
    let coming = |i: &Item| {
        let mut p = steps.progress(i, show.done, stepped);
        if !anim::enabled() {
            p = if p > 0.0 || show.done > 0 && steps.progress(i, show.done, 1e6) >= 1.0 || steps.progress(i, show.done, 1e6) >= 1.0 { 1.0 } else { 0.0 };
        }
        show::entering(i.entrance, p, unit).and(moving(i))
    };
    let still = |_: &Item| Pose::default();
    let (w, h) = (area.width(), area.height());
    let mut whole = |painter: &Painter, s: &Slide, at: Vec2, tint: Color32, new: bool| {
        if new { paint.slide(painter, s, design, area.min + at, scale, tint, coming) } else { paint.slide(painter, s, design, area.min + at, scale, tint, still) }
    };
    match old.filter(|_| t < 1.0) {
        None => whole(&painter, slide, Vec2::ZERO, white, true),
        Some(old) => match way {
            Transition::Slide => {
                whole(&painter, old, Vec2::ZERO, white, false);
                whole(&painter, slide, vec2(w * (1.0 - t), 0.0), white, true);
            }
            Transition::Push => {
                whole(&painter, old, vec2(-w * t, 0.0), white, false);
                whole(&painter, slide, vec2(w * (1.0 - t), 0.0), white, true);
            }
            Transition::Up => {
                whole(&painter, old, vec2(0.0, -h * t), white, false);
                whole(&painter, slide, vec2(0.0, h * (1.0 - t)), white, true);
            }
            Transition::Uncover => {
                whole(&painter, slide, Vec2::ZERO, white, true);
                whole(&painter, old, vec2(-w * t, 0.0), white, false);
            }
            Transition::Wipe | Transition::Split | Transition::Blinds => {
                whole(&painter, old, Vec2::ZERO, white, false);
                let parts: Vec<Rect> = match way {
                    Transition::Wipe => vec![Rect::from_min_size(area.min, vec2(w * t, h))],
                    Transition::Split => vec![Rect::from_center_size(area.center(), vec2(w * t, h))],
                    _ => (0..8).map(|i| Rect::from_min_size(area.min + vec2(w / 8.0 * i as f32, 0.0), vec2(w / 8.0 * t, h))).collect(),
                };
                for part in parts {
                    whole(&painter.with_clip_rect(part.intersect(painter.clip_rect())), slide, Vec2::ZERO, white, true);
                }
            }
            Transition::Black => {
                let (s, a) = if t < 0.5 { (old, 1.0 - t * 2.0) } else { (slide, t * 2.0 - 1.0) };
                whole(&painter, s, Vec2::ZERO, white, t >= 0.5);
                painter.rect_filled(area, CornerRadius::ZERO, Color32::BLACK.gamma_multiply(1.0 - a));
            }
            Transition::Zoom => {
                whole(&painter, old, Vec2::ZERO, white, false);
                let k = 0.85 + 0.15 * t;
                let rect = Rect::from_center_size(area.center(), area.size() * k);
                paint.hold = true;
                paint.slide(&painter, slide, design, rect.min, scale * k, white.gamma_multiply(t), coming);
                paint.hold = false;
            }
            Transition::Morph => {
                let pairs = show::pairs(old, slide);
                paint.back(&painter, old, design, area, white);
                paint.back(&painter, slide, design, area, white.gamma_multiply(t));
                for i in old.items.iter().filter(|i| !i.hidden && !pairs.iter().any(|p| p.0 == i.id)) {
                    paint.layer(&painter, i, &design.assets, area.min, scale, Pose { alpha: (1.0 - t * 1.6).max(0.0), ..Default::default() });
                }
                for i in slide.items.iter().filter(|i| !i.hidden) {
                    let Some(a) = pairs.iter().find(|p| p.1 == i.id).and_then(|p| old.item(p.0)) else {
                        paint.layer(&painter, i, &design.assets, area.min, scale, Pose { alpha: ((t - 0.4) / 0.6).max(0.0), ..coming(i) });
                        continue;
                    };
                    let place = Some(show::between(a, i, t));
                    if a.kind == i.kind {
                        let opacity = a.opacity + (i.opacity - a.opacity) * t;
                        paint.layer(&painter, &Item { opacity, ..i.clone() }, &design.assets, area.min, scale, Pose { place, ..Default::default() });
                    } else {
                        // Something about it changed: one turns into the other on the way.
                        paint.layer(&painter, a, &design.assets, area.min, scale, Pose { place, alpha: (2.0 - 2.0 * t).min(1.0), ..Default::default() });
                        paint.layer(&painter, i, &design.assets, area.min, scale, Pose { place, alpha: (2.0 * t).min(1.0), ..Default::default() });
                    }
                }
            }
            _ => {
                whole(&painter, old, Vec2::ZERO, white, false);
                whole(&painter, slide, Vec2::ZERO, white.gamma_multiply(t), true);
            }
        },
    }
    let at = |p: P| pos2(area.left() + p[0] * scale, area.top() + p[1] * scale);
    for s in show.drawn.get(&show.page()).into_iter().flatten() {
        let color = theme::rgb(s.color);
        let points: Vec<Pos2> = s.points.iter().map(|p| at(*p)).collect();
        let r = (s.width * scale / 2.0).max(0.6);
        for end in points.first().into_iter().chain(points.last()) {
            painter.circle_filled(*end, r, color);
        }
        painter.add(egui::Shape::line(points, Stroke::new(r * 2.0, color)));
    }
    let r = 9.0 * unit * scale;
    for (p, when) in &show.trail {
        let left = 1.0 - ((now - when) / 0.35) as f32;
        if left > 0.0 {
            painter.circle_filled(at(*p), r * (0.3 + 0.7 * left), Color32::from_rgb(255, 40, 40).gamma_multiply(left * 0.5));
        }
    }
    if show.pen == Pen::Laser && let Some((p, _)) = show.trail.last() {
        painter.circle_filled(at(*p), r * 2.0, Color32::from_rgb(255, 40, 40).gamma_multiply(0.25));
        painter.circle_filled(at(*p), r, Color32::from_rgb(255, 50, 50));
        painter.circle_filled(at(*p), r * 0.45, Color32::WHITE);
    }
    t < 1.0 || stepped < steps.length(show.done) + 0.1 || anim::enabled() && slide.items.iter().any(|i| !i.hidden && i.motion != crate::design::Motion::None) || show.trail.first().is_some_and(|p| now - p.1 < 0.4)
}

/// Pen, eraser and laser on a slide. Returns true when they used the mouse.
fn hand(ui: &Ui, show: &mut Present, response: &egui::Response, area: Rect, scale: f32, unit: f32) -> bool {
    if show.pen == Pen::Off {
        return false;
    }
    let now = show.now();
    show.trail.retain(|t| now - t.1 < 0.5);
    let Some(p) = response.hover_pos().or(response.interact_pointer_pos()) else {
        show.drawing = false;
        return true;
    };
    let q = [(p.x - area.left()) / scale, (p.y - area.top()) / scale];
    let down = ui.input(|i| i.pointer.primary_down()) && (response.is_pointer_button_down_on() || show.drawing);
    let page = show.page();
    match show.pen {
        Pen::Laser => {
            if show.trail.last().is_none_or(|t| t.0 != q) {
                show.trail.push((q, now));
            } else if let Some(t) = show.trail.last_mut() {
                t.1 = now;
            }
        }
        Pen::Draw => {
            if down {
                let list = show.drawn.entry(page).or_default();
                if !show.drawing {
                    list.push(Stroke2 { color: show.ink, width: 7.0 * unit, points: vec![q, [q[0] + 0.1, q[1]]] });
                } else if let Some(s) = list.last_mut()
                    && s.points.last().is_none_or(|l| (l[0] - q[0]).hypot(l[1] - q[1]) > 2.0 * unit)
                {
                    s.points.push(q);
                }
            }
            show.drawing = down;
        }
        _ => {
            if down && let Some(list) = show.drawn.get_mut(&page) {
                list.retain(|s| !s.points.iter().any(|a| (a[0] - q[0]).hypot(a[1] - q[1]) < 26.0 * unit));
            }
            show.drawing = down;
        }
    }
    true
}

const INKS: [Rgb; 6] = [[235, 45, 45], [255, 196, 0], [30, 190, 95], [40, 130, 255], [255, 255, 255], [20, 20, 24]];

/// Buttons for pens and views, the same on both screens.
fn tools(ui: &mut Ui, show: &mut Present, act: &mut Option<Act>) {
    for (icon, tip, on, a) in [
        (Icon::Pointer, "Laser pointer (L)", show.pen == Pen::Laser, Act::Pen(Pen2::Laser)),
        (Icon::Pencil, "Draw on the slide (D)", show.pen == Pen::Draw, Act::Pen(Pen2::Draw)),
        (Icon::Eraser, "Remove lines (E), all of them (C)", show.pen == Pen::Erase, Act::Pen(Pen2::Erase)),
        (Icon::Grid, "All slides (G)", show.grid, Act::Grid),
        (Icon::Moon, "Black screen (B)", show.black, Act::Black),
    ] {
        if widgets::icon_toggle(ui, icon, tip, on).clicked() {
            *act = Some(a);
        }
    }
    if show.pen == Pen::Draw {
        for ink in INKS {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
            ui.painter().circle(rect.center(), 7.5, theme::rgb(ink), Stroke::new(1.0, pal().btn_border));
            if show.ink == ink {
                ui.painter().circle_stroke(rect.center(), 9.5, Stroke::new(1.5, pal().accent_text));
            }
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                show.ink = ink;
            }
        }
    }
}

/// All slides at once, to jump to one.
fn overview(ui: &mut Ui, paint: &mut Paint, design: &Design, show: &Present, act: &mut Option<Act>) {
    let ctx = ui.ctx().clone();
    let screen = ui.available_rect_before_wrap();
    ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::from_rgb(18, 18, 24));
    let count = show.order.len();
    let room = screen.shrink2(vec2(40.0, 30.0));
    let columns = ((room.width() / 300.0).floor() as usize).clamp(2, 6).min(count.max(2));
    let wide = (room.width() - (columns as f32 - 1.0) * 20.0 - 10.0) / columns as f32;
    let ratio = design.size[1] / design.size[0];
    let (wide, high) = if wide * ratio > room.height() * 0.7 { (room.height() * 0.7 / ratio, room.height() * 0.7) } else { (wide, wide * ratio) };
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(room));
    egui::ScrollArea::vertical().id_salt("present-grid").auto_shrink([false, false]).show(&mut inner, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        for line in (0..count).collect::<Vec<_>>().chunks(columns) {
            let (row, _) = ui.allocate_exact_size(vec2(room.width() - 10.0, high + 40.0), Sense::hover());
            if !ui.is_rect_visible(row) {
                continue;
            }
            for (c, i) in line.iter().enumerate() {
                let rect = Rect::from_min_size(row.min + vec2(3.0 + c as f32 * (wide + 20.0), 4.0), vec2(wide - 4.0, high - 4.0 * ratio));
                let response = ui.interact(rect, egui::Id::unique(("present-grid", *i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                ui.painter().rect_filled(rect, CornerRadius::same(6), Color32::from_gray(40));
                if let Some(t) = paint.thumb(&ctx, &design.slides[show.order[*i]], design, wide.round(), false) {
                    picture(ui, &t, rect, 6);
                }
                let on = *i == show.at;
                if on || response.hovered() {
                    ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(3.0, if on { pal().accent } else { Color32::from_white_alpha(140) }), StrokeKind::Outside);
                }
                ui.painter().text(pos2(rect.center().x, rect.bottom() + 16.0), Align2::CENTER_CENTER, format!("{}", show.order[*i] + 1), FontId::proportional(13.0), Color32::from_gray(200));
                if response.clicked() {
                    *act = Some(Act::To(*i));
                }
            }
        }
    });
}

fn minutes(seconds: f64) -> String {
    let s = seconds as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

impl Designer {
    pub(super) fn start_presenting(&mut self, ctx: &egui::Context, way: Way, first: bool) {
        self.finish_typing();
        self.cropping = None;
        self.drag = None;
        self.preview = None;
        let mut order: Vec<usize> = self.d().slides.iter().enumerate().filter(|(_, s)| !s.skip).map(|(i, _)| i).collect();
        if order.is_empty() {
            order.push(self.page);
        }
        let at = if first { 0 } else { order.iter().position(|i| *i >= self.page).unwrap_or(0) };
        let was_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let way = if way == Way::Speaker && window::other_screens().is_empty() { Way::Screen } else { way };
        self.present = Some(Present {
            way,
            order,
            at,
            from: None,
            done: 0,
            since: 0.0,
            stepped: 0.0,
            clock: Instant::now(),
            over: false,
            black: false,
            notes: false,
            grid: false,
            paused: false,
            moved: 0.0,
            was_max,
            digits: String::new(),
            pen: Pen::Off,
            ink: INKS[0],
            drawn: HashMap::new(),
            drawing: false,
            trail: Vec::new(),
            screen: 0,
            note_size: 18.0,
        });
        window::keep_awake(true);
        // Scripted test runs stay off screen.
        if way == Way::Screen && !window::off_screen() {
            if was_max {
                // Windows keeps a maximized window clear of the taskbar, also on the whole screen.
                window::stay_on_screen();
                window::quick(true);
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            }
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
        }
        ctx.request_repaint();
    }

    /// Ends presenting and brings the window back the way it was.
    pub fn stop_presenting(&mut self, ctx: &egui::Context) {
        let Some(p) = self.present.take() else { return };
        self.go_to(p.page());
        window::keep_awake(false);
        ctx.set_cursor_icon(CursorIcon::Default);
        if p.way == Way::Screen && !window::off_screen() {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            if p.was_max {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(700));
                    window::quick(false);
                });
            }
        }
        let lines: usize = p.drawn.values().map(Vec::len).sum();
        if lines > 0 {
            self.kept = Some(p.drawn.into_iter().map(|(page, list)| (page, list.into_iter().map(|s| ink_item(&s)).collect())).collect());
        }
        ctx.request_repaint();
    }

    /// Asks what to do with lines that were drawn while presenting.
    pub(super) fn ask_about_lines(&mut self, ctx: &egui::Context) {
        let Some(count) = self.kept.as_ref().map(|k| k.iter().map(|(_, l)| l.len()).sum::<usize>()) else { return };
        let mut answer = None;
        egui::Area::new(egui::Id::unique("present-lines")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, 116.0)).show(ctx, |ui| {
            Frame::new().fill(pal().surface).stroke(Stroke::new(1.0, pal().border)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("You drew {count} line{} while presenting.", if count == 1 { "" } else { "s" }));
                    ui.add_space(6.0);
                    if widgets::button_ex(ui, None, "Keep on the slides", widgets::Kind::Primary, true).clicked() {
                        answer = Some(true);
                    }
                    if widgets::button_ex(ui, None, "Remove", widgets::Kind::Secondary, true).clicked() {
                        answer = Some(false);
                    }
                });
            });
        });
        if let Some(keep) = answer {
            let lines = self.kept.take().unwrap_or_default();
            if keep {
                for (page, items) in lines {
                    if let Some(s) = self.d_mut().slides.get_mut(page) {
                        s.items.extend(items);
                    }
                }
            }
        }
    }

    pub(super) fn present_screen(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut acts: Vec<Act> = Vec::new();
        self.console.frame();
        if let Some(show) = &mut self.present {
            acts.extend(show.keys(&ctx));
        }
        match self.present.as_ref().map(|p| p.way) {
            Some(Way::Speaker) => {
                self.console(ui, &mut acts);
                let screens = window::other_screens();
                match screens.get(self.present.as_ref().map(|p| p.screen).unwrap_or(0) % screens.len().max(1)).copied() {
                    Some(screen) => {
                        let ppp = ctx.pixels_per_point();
                        let builder = ViewportBuilder::default()
                            .with_title(TITLE)
                            .with_decorations(false)
                            .with_taskbar(false)
                            .with_active(false)
                            .with_always_on_top()
                            .with_position(pos2(screen[0] as f32, screen[1] as f32) / ppp)
                            .with_inner_size(vec2((screen[2] - screen[0]) as f32, (screen[3] - screen[1]) as f32) / ppp);
                        ctx.show_viewport_immediate(ViewportId::from_hash_of("present-slides"), builder, |ui, _| {
                            // Screens with different scaling need the exact place.
                            window::cover(TITLE, screen);
                            let ctx = ui.ctx().clone();
                            if let Some(show) = &mut self.present {
                                acts.extend(show.keys(&ctx));
                            }
                            self.stage(ui, false, &mut acts);
                            if ctx.input(|i| i.viewport().close_requested()) {
                                acts.push(Act::Stop);
                            }
                        });
                    }
                    // The other screen was unplugged.
                    None => acts.push(Act::Stop),
                }
            }
            _ => self.stage(ui, true, &mut acts),
        }
        // Slides that go on by themselves.
        if let (Some(design), Some(show)) = (&self.design, &mut self.present) {
            let slide = &design.slides[show.page()];
            if slide.seconds > 0.0 && !show.paused && !show.black && !show.grid && !show.over && acts.is_empty() {
                let left = slide.seconds as f64 - (show.now() - show.stepped.max(0.0));
                if left <= 0.0 {
                    acts.push(Act::Next);
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.min(1.0)));
                }
            }
            for act in acts {
                if show.act(act, design) {
                    self.stop_presenting(&ctx);
                    break;
                }
                ctx.request_repaint();
            }
        }
    }

    /// The slide as the audience sees it.
    fn stage(&mut self, ui: &mut Ui, bar_wanted: bool, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        // Below the title bar when it is shown in the window.
        let screen = ui.available_rect_before_wrap();
        ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::BLACK);
        let (Some(design), Some(show)) = (&self.design, &mut self.present) else { return };
        let mut act = None;
        if show.grid && bar_wanted {
            overview(ui, &mut self.console, design, show, &mut act);
            acts.extend(act);
            return;
        }
        let response = ui.allocate_rect(screen, Sense::click_and_drag());
        let now = show.now();
        let (pointer, still, wheel) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.delta() == Vec2::ZERO, i.smooth_scroll_delta().y));
        if !still || response.is_pointer_button_down_on() {
            show.moved = now;
        }
        let (area, scale) = fitted(design.size, screen);
        let slide = &design.slides[show.page()];
        let link = pointer.filter(|_| show.pen == Pen::Off && !show.black && !show.over).and_then(|p| {
            let q = [(p.x - area.left()) / scale, (p.y - area.top()) / scale];
            slide.items.iter().rev().filter(|i| !i.hidden && !i.link.trim().is_empty()).find(|i| super::canvas::contains(i, q, 0.0)).map(|i| i.link.trim().to_string())
        });

        // Buttons at the bottom while the mouse moves.
        let bar = if bar_wanted { anim::value(&ctx, egui::Id::unique("present-bar"), if now - show.moved < 2.2 && !show.drawing { 1.0 } else { 0.0 }, 0.25) } else { 0.0 };
        let mut over_bar = false;
        if bar > 0.01 {
            let total = show.order.len();
            let shown = egui::Area::new(egui::Id::unique("present-bar-area")).order(egui::Order::Foreground).fixed_pos(pos2(screen.center().x, screen.bottom() - 22.0)).pivot(Align2::CENTER_BOTTOM).constrain_to(screen).show(&ctx, |ui| {
                ui.multiply_opacity(bar);
                Frame::new().fill(pal().surface).stroke(Stroke::new(1.0, pal().border)).corner_radius(CornerRadius::same(14)).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if widgets::icon_button(ui, Icon::ChevronLeft, "Back", show.at > 0 || show.done > 0).clicked() {
                            act = Some(Act::Back);
                        }
                        ui.label(RichText::new(format!("{} / {total}", show.at + 1)).size(13.0));
                        if widgets::icon_button(ui, Icon::ChevronRight, "Next (Space)", !show.over).clicked() {
                            act = Some(Act::Next);
                        }
                        ui.separator();
                        tools(ui, show, &mut act);
                        if widgets::icon_toggle(ui, Icon::Note, "Your notes (S)", show.notes).clicked() {
                            act = Some(Act::Notes);
                        }
                        ui.separator();
                        ui.label(RichText::new(minutes(now)).size(12.5).color(pal().weak));
                        if widgets::icon_button(ui, Icon::Close, "End (Esc)", true).clicked() {
                            show.pen = Pen::Off;
                            act = Some(Act::Stop);
                        }
                    });
                });
            });
            over_bar = pointer.is_some_and(|p| shown.response.rect.contains(p));
            if over_bar {
                show.moved = now;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let unit = design.size[0].min(design.size[1]) / 1080.0;
        if show.black || show.over {
            show.trail.clear();
        }
        let used = !over_bar && !show.black && !show.over && hand(ui, show, &response, area, scale, unit);
        if !used && !over_bar && act.is_none() {
            if response.clicked() {
                match &link {
                    // `#3` goes to the third slide.
                    Some(l) if l.starts_with('#') => {
                        if let Some(i) = l[1..].trim().parse::<usize>().ok().and_then(|n| show.order.iter().position(|i| *i + 1 == n)) {
                            act = Some(Act::To(i));
                        }
                    }
                    Some(l) => {
                        let address = pdf::web_address(l);
                        if ["http://", "https://", "mailto:", "tel:"].iter().any(|s| address.to_lowercase().starts_with(s)) {
                            _ = open::that_detached(address);
                        }
                    }
                    None => act = Some(Act::Next),
                }
            } else if response.clicked_by(PointerButton::Secondary) {
                act = Some(Act::Back);
            } else if wheel.abs() > 0.5 {
                // One turn of the wheel is one step, however long it takes to run out.
                if now - self.wheeled > 0.2 {
                    act = Some(if wheel < 0.0 { Act::Next } else { Act::Back });
                }
                self.wheeled = now;
            }
        }
        if now < self.wheeled {
            self.wheeled = LONG_AGO;
        }
        if response.hovered() || over_bar {
            ctx.set_cursor_icon(match show.pen {
                Pen::Laser if !over_bar => CursorIcon::None,
                Pen::Draw | Pen::Erase if !over_bar => CursorIcon::Crosshair,
                _ if now - show.moved > 2.2 => CursorIcon::None,
                _ if link.is_some() => CursorIcon::PointingHand,
                _ => CursorIcon::Default,
            });
        }
        acts.extend(act);
        if show.black {
            return;
        }
        if show.over {
            ui.painter().text(screen.center(), Align2::CENTER_CENTER, "End of the presentation", theme::bold(24.0), Color32::from_gray(220));
            ui.painter().text(screen.center() + vec2(0.0, 34.0), Align2::CENTER_CENTER, "Click to go back to the design", FontId::proportional(15.0), Color32::from_gray(150));
            return;
        }
        if draw(&mut self.paint, ui.painter(), design, show, area, scale) {
            ctx.request_repaint();
        } else if let Some(next) = show.order.get(show.at + 1) {
            // The next slide is made ready, so that it appears at once.
            self.paint.slide(&ui.painter().with_clip_rect(Rect::NOTHING), &design.slides[*next], design, area.min, scale, Color32::WHITE, |_| Pose::default());
        }
        if !show.digits.is_empty() {
            ui.painter().text(screen.right_top() + vec2(-30.0, 24.0), Align2::RIGHT_TOP, format!("{} ⏎", show.digits), theme::bold(26.0), Color32::WHITE);
        }
        if show.notes && bar_wanted {
            let text = if slide.notes.trim().is_empty() { "No notes for this slide." } else { slide.notes.trim() };
            egui::Area::new(egui::Id::unique("present-notes")).order(egui::Order::Foreground).fixed_pos(screen.left_bottom() + vec2(22.0, -22.0)).pivot(Align2::LEFT_BOTTOM).constrain_to(screen).show(&ctx, |ui| {
                Frame::new().fill(Color32::from_rgba_unmultiplied(38, 38, 46, 245)).stroke(Stroke::new(1.0, Color32::from_white_alpha(60))).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(16)).show(ui, |ui| {
                    ui.set_max_width((screen.width() * 0.32).max(260.0));
                    ui.label(RichText::new(text).size(16.0).color(Color32::WHITE));
                });
            });
        }
    }

    /// The screen of the speaker: this slide, the next one, the notes and the time.
    fn console(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        let p = pal();
        let many = window::other_screens().len() > 1;
        let (Some(design), Some(show)) = (&self.design, &mut self.present) else { return };
        let mut act = None;
        let paint = &mut self.console;
        egui::Panel::bottom("speaker-bar").exact_size(60.0).show_separator_line(false).frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(18, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if widgets::button_ex(ui, Some(Icon::ChevronLeft), "Back", widgets::Kind::Secondary, show.at > 0 || show.done > 0).clicked() {
                    act = Some(Act::Back);
                }
                if widgets::button_ex(ui, Some(Icon::ChevronRight), "Next", widgets::Kind::Primary, true).clicked() {
                    act = Some(Act::Next);
                }
                ui.add_space(10.0);
                tools(ui, show, &mut act);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button_ex(ui, Some(Icon::Close), "End", widgets::Kind::Secondary, true).clicked() {
                        show.pen = Pen::Off;
                        show.grid = false;
                        act = Some(Act::Stop);
                    }
                    if many && widgets::button_ex(ui, Some(Icon::Refresh), "Other screen", widgets::Kind::Secondary, true).on_hover_text("Show the slides on the next screen").clicked() {
                        act = Some(Act::Screen);
                    }
                });
            });
        });
        egui::CentralPanel::default().frame(Frame::new().fill(p.bg).inner_margin(Margin::same(20))).show(ui, |ui| {
            let room = ui.max_rect();
            if show.grid {
                overview(ui, paint, design, show, &mut act);
                return;
            }
            let top = Rect::from_min_size(room.min, vec2(room.width(), 34.0));
            let paint_text = ui.painter().clone();
            paint_text.text(top.left_center(), Align2::LEFT_CENTER, minutes(show.now()), theme::bold(26.0), p.text);
            paint_text.text(top.center(), Align2::CENTER_CENTER, format!("Slide {} of {}", show.at + 1, show.order.len()), theme::bold(15.0), p.soft);
            paint_text.text(top.right_center(), Align2::RIGHT_CENTER, chrono::Local::now().format("%-I:%M %p").to_string(), theme::bold(26.0), p.text);
            let body = Rect::from_min_max(pos2(room.left(), top.bottom() + 14.0), room.max);
            let split = body.left() + body.width() * 0.62;
            let left = Rect::from_min_max(body.min, pos2(split - 12.0, body.bottom()));
            let right = Rect::from_min_max(pos2(split + 12.0, body.top()), body.max);
            let (mut area, scale) = fitted(design.size, left);
            area = area.translate(vec2(0.0, left.top() - area.top()));
            let response = ui.allocate_rect(area, Sense::click_and_drag());
            ui.painter().rect_filled(area, CornerRadius::ZERO, Color32::BLACK);
            let unit = design.size[0].min(design.size[1]) / 1080.0;
            if show.over {
                ui.painter().text(area.center(), Align2::CENTER_CENTER, "End of the presentation", theme::bold(18.0), Color32::from_gray(220));
            } else {
                if !hand(ui, show, &response, area, scale, unit) && response.clicked() {
                    act = Some(Act::Next);
                }
                if draw(paint, ui.painter(), design, show, area, scale) {
                    ctx.request_repaint();
                }
                if show.black {
                    ui.painter().rect_filled(area, CornerRadius::ZERO, Color32::from_black_alpha(190));
                    ui.painter().text(area.center(), Align2::CENTER_CENTER, "The screen is black", theme::bold(18.0), Color32::from_gray(220));
                }
            }
            ui.painter().rect_stroke(area, CornerRadius::ZERO, Stroke::new(1.0, p.border), StrokeKind::Outside);
            let slide = &design.slides[show.page()];
            let clicks = Steps::of(slide).clicks;
            if clicks > show.done {
                ui.painter().text(area.left_bottom() + vec2(0.0, 18.0), Align2::LEFT_CENTER, format!("{} more click{} on this slide", clicks - show.done, if clicks - show.done == 1 { "" } else { "s" }), FontId::proportional(13.0), p.weak);
            }

            let next = show.order.get(show.at + 1).or(show.order.first().filter(|_| design.repeat));
            ui.painter().text(right.min, Align2::LEFT_TOP, "NEXT", theme::bold(11.5), p.weak);
            let place = Rect::from_min_max(right.min + vec2(0.0, 22.0), pos2(right.right(), right.top() + 22.0 + right.height() * 0.36));
            let (mut small, _) = fitted(design.size, place);
            small = small.translate(place.min - small.min);
            match next {
                Some(i) => {
                    ui.painter().rect_filled(small, CornerRadius::same(6), p.surface2);
                    if let Some(t) = paint.thumb(&ctx, &design.slides[*i], design, small.width().round(), false) {
                        picture(ui, &t, small, 6);
                    }
                }
                None => {
                    ui.painter().rect(small, CornerRadius::same(6), p.surface2, Stroke::new(1.0, p.border), StrokeKind::Inside);
                    ui.painter().text(small.center(), Align2::CENTER_CENTER, "This is the last slide", FontId::proportional(13.5), p.weak);
                }
            }
            let notes = Rect::from_min_max(pos2(right.left(), place.bottom() + 20.0), right.max);
            let mut panel = ui.new_child(egui::UiBuilder::new().max_rect(notes));
            panel.horizontal(|ui| {
                ui.label(RichText::new("NOTES").font(theme::bold(11.5)).color(p.weak));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button_sized(ui, Icon::Plus, "Larger notes", true, false, 26.0).clicked() {
                        show.note_size = (show.note_size + 2.0).min(44.0);
                    }
                    if widgets::icon_button_sized(ui, Icon::Minus, "Smaller notes", true, false, 26.0).clicked() {
                        show.note_size = (show.note_size - 2.0).max(12.0);
                    }
                });
            });
            egui::ScrollArea::vertical().id_salt(("speaker-notes", show.at)).auto_shrink([false, false]).show(&mut panel, |ui| {
                let none = slide.notes.trim().is_empty();
                ui.label(RichText::new(if none { "No notes for this slide. Write them on the right side of the editor, under Speaker notes." } else { slide.notes.trim() }).size(show.note_size).color(if none { p.weak } else { p.text }));
            });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        acts.extend(act);
    }

    /// Ways to present, under the arrow next to the button.
    pub(super) fn present_menu(&mut self, ui: &mut Ui) {
        widgets::menu_setup(ui, 270.0);
        let ctx = ui.ctx().clone();
        let second = !window::other_screens().is_empty();
        for (icon, label, keys, on, way, first) in [
            (Icon::Play, "From this slide", "F5", true, Way::Screen, false),
            (Icon::Slides, "From the beginning", "Shift+F5", true, Way::Screen, true),
            (Icon::Square, "In this window", "Ctrl+F5", true, Way::Window, false),
            (Icon::Note, "With notes, on a second screen", "Alt+F5", second, Way::Speaker, false),
        ] {
            if widgets::command(ui, icon, label, keys, on) {
                self.start_presenting(&ctx, way, first);
            }
        }
        if !second {
            widgets::menu_line(ui);
            widgets::small(ui, "Connect a second screen to see your notes while the audience sees the slides.");
        }
    }
}

/// A line drawn while presenting, as a layer.
fn ink_item(s: &Stroke2) -> Item {
    let b = crate::design::bounds_of(&s.points);
    let (w, h) = ((b[2] - b[0]).max(1.0), (b[3] - b[1]).max(1.0));
    let points = s.points.iter().map(|p| [(p[0] - b[0]) / w, (p[1] - b[1]) / h]).collect();
    Item { id: new_id(), ..Item::new(b[0], b[1], w, h, Kind::Ink(crate::design::Ink { points, color: s.color, width: s.width })) }
}

/// The slide playing once in the editor, to see its transition and animations.
pub struct Preview(Present);

impl Designer {
    pub(super) fn preview(&mut self) {
        self.finish_typing();
        let page = self.page;
        let before = page.checked_sub(1).filter(|_| self.slide().transition != Transition::None);
        let order: Vec<usize> = before.into_iter().chain([page]).collect();
        self.preview = Some(Preview(Present {
            way: Way::Window,
            at: order.len() - 1,
            from: before.map(|_| 0),
            order,
            done: 0,
            since: 0.0,
            stepped: 0.0,
            clock: Instant::now(),
            over: false,
            black: false,
            notes: false,
            grid: false,
            paused: false,
            moved: 0.0,
            was_max: false,
            digits: String::new(),
            pen: Pen::Off,
            ink: INKS[0],
            drawn: HashMap::new(),
            drawing: false,
            trail: Vec::new(),
            screen: 0,
            note_size: 0.0,
        }));
    }

    /// Draws the playing slide instead of the resting one. False when nothing plays.
    pub(super) fn play(&mut self, painter: &Painter, area: Rect, scale: f32) -> bool {
        let Some(Preview(show)) = &mut self.preview else { return false };
        let design = self.design.as_ref().expect("open");
        if show.page() != self.page || self.page >= design.slides.len() || painter.ctx().input(|i| i.pointer.any_pressed()) {
            self.preview = None;
            return false;
        }
        draw(&mut self.paint, painter, design, show, area, scale);
        painter.ctx().request_repaint();
        let slide = &design.slides[self.page];
        let steps = Steps::of(slide);
        let change = if show.from.is_some() && show.done == 0 { MORPH } else { 0.0 };
        let moves = slide.items.iter().any(|i| i.motion != crate::design::Motion::None);
        let last = show.done >= steps.clicks;
        if show.now() - show.stepped > change + steps.length(show.done) as f64 + if last && moves { 3.0 } else { 0.25 } {
            if last {
                self.preview = None;
            } else {
                show.done += 1;
                show.stepped = show.now();
            }
        }
        true
    }
}
