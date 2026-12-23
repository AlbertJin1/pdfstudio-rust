//! How a slide comes in while presenting: which layers wait for a click, how they move, and which layers of two
//! slides are the same thing in another place.

use std::collections::{HashMap, HashSet};

use super::{Entrance, Item, Kind, Motion, Slide};

/// When the layers of a slide come in: the click each one waits for, and its turn within that step.
#[derive(Default)]
pub struct Steps {
    at: HashMap<u64, (usize, usize)>,
    /// Clicks until everything is there.
    pub clicks: usize,
    /// Seconds each step takes.
    last: Vec<f32>,
}

const TURN: f32 = 0.09;
const LENGTH: f32 = 0.55;

impl Steps {
    pub fn of(slide: &Slide) -> Steps {
        let mut out = Steps { last: vec![0.0], ..Default::default() };
        let (mut turn, mut group) = (0, None);
        for i in slide.items.iter().filter(|i| !i.hidden && i.entrance != Entrance::None) {
            // A group comes in as one.
            if i.on_click && (i.group.is_none() || i.group != group) {
                out.clicks += 1;
                turn = 0;
                out.last.push(0.0);
            }
            group = i.group;
            out.at.insert(i.id, (out.clicks, turn));
            let end = turn as f32 * TURN + i.delay + LENGTH;
            out.last[out.clicks] = out.last[out.clicks].max(end);
            turn += 1;
        }
        out
    }

    /// How far a layer has come in, 0 to 1, when `done` clicks were made and the last was `t` seconds ago.
    pub fn progress(&self, item: &Item, done: usize, t: f32) -> f32 {
        let Some((step, turn)) = self.at.get(&item.id) else { return 1.0 };
        match step.cmp(&done) {
            std::cmp::Ordering::Less => 1.0,
            std::cmp::Ordering::Greater => 0.0,
            std::cmp::Ordering::Equal => ((t - *turn as f32 * TURN - item.delay) / LENGTH).clamp(0.0, 1.0),
        }
    }

    pub fn length(&self, step: usize) -> f32 {
        self.last.get(step).copied().unwrap_or(0.0)
    }
}

/// How a layer is shown at a moment. Shifts are in units of the slide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub alpha: f32,
    pub shift: [f32; 2],
    pub grow: f32,
    pub turn: f32,
    /// Share that is uncovered, from the left.
    pub cut: f32,
    /// Another place for the layer: left, top, width, height and angle.
    pub place: Option<[f32; 5]>,
}

impl Default for Pose {
    fn default() -> Self {
        Self { alpha: 1.0, shift: [0.0; 2], grow: 1.0, turn: 0.0, cut: 1.0, place: None }
    }
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// A layer that has come in by `t` (0 to 1). `unit` is 1 on a slide 1080 units high.
pub fn entering(entrance: Entrance, t: f32, unit: f32) -> Pose {
    if t >= 1.0 || entrance == Entrance::None {
        return Pose::default();
    }
    let e = ease(t);
    let away = (1.0 - e) * 90.0 * unit;
    let base = Pose { alpha: if t <= 0.0 { 0.0 } else { e }, ..Default::default() };
    match entrance {
        Entrance::Rise => Pose { shift: [0.0, away], ..base },
        Entrance::Drop => Pose { shift: [0.0, -away], ..base },
        Entrance::Pan => Pose { shift: [-away * 1.4, 0.0], ..base },
        Entrance::FromRight => Pose { shift: [away * 1.4, 0.0], ..base },
        Entrance::Pop => {
            // A little too large, then back.
            let u = t - 1.0;
            Pose { grow: (1.0 + 2.7 * u * u * u + 1.7 * u * u).max(0.05), ..base }
        }
        Entrance::Shrink => Pose { grow: 1.0 + (1.0 - e) * 0.6, ..base },
        Entrance::Spin => Pose { grow: 0.4 + 0.6 * e, turn: (e - 1.0) * 180.0, ..base },
        Entrance::Wipe => Pose { alpha: if t <= 0.0 { 0.0 } else { 1.0 }, cut: e, ..base },
        Entrance::Fade | Entrance::None => base,
    }
}

/// Movement that goes on for as long as the slide is shown.
pub fn moving(motion: Motion, t: f32, unit: f32) -> Pose {
    let wave = |seconds: f32| (t / seconds * std::f32::consts::TAU).sin();
    match motion {
        Motion::None => Pose::default(),
        Motion::Pulse => Pose { grow: 1.0 + 0.045 * wave(1.6), ..Default::default() },
        Motion::Float => Pose { shift: [0.0, wave(3.4) * 14.0 * unit], ..Default::default() },
        Motion::Sway => Pose { turn: wave(2.6) * 4.0, ..Default::default() },
        Motion::Spin => Pose { turn: (t * 40.0) % 360.0, ..Default::default() },
        Motion::Blink => Pose { alpha: 0.65 + 0.35 * wave(1.8), ..Default::default() },
    }
}

impl Pose {
    pub fn and(self, o: Pose) -> Pose {
        Pose { alpha: self.alpha * o.alpha, shift: [self.shift[0] + o.shift[0], self.shift[1] + o.shift[1]], grow: self.grow * o.grow, turn: self.turn + o.turn, cut: self.cut.min(o.cut), place: self.place.or(o.place) }
    }
}

/// Layers that are on both slides, as pairs of their ids: old, new.
pub fn pairs(old: &Slide, new: &Slide) -> Vec<(u64, u64)> {
    let same = std::mem::discriminant::<Kind>;
    let words = |i: &Item| i.text().map(|t| t.string().trim().to_string()).filter(|t| !t.is_empty());
    let asset = |i: &Item| if let Kind::Picture(p) = &i.kind { Some(p.asset.clone()) } else { None };
    let tests: [&dyn Fn(&Item, &Item) -> bool; 5] = [
        &|a, b| !a.name.is_empty() && a.name == b.name,
        &|a, b| a.kind == b.kind,
        &|a, b| words(a).is_some() && words(a) == words(b),
        &|a, b| asset(a).is_some() && asset(a) == asset(b),
        &|a, b| matches!((&a.kind, &b.kind), (Kind::Shape(x), Kind::Shape(y)) if x.text.is_empty() && y.text.is_empty() && x.kind == y.kind && x.fill == y.fill),
    ];
    let mut out = Vec::new();
    let (mut from, mut to) = (HashSet::new(), HashSet::new());
    for test in tests {
        for b in new.items.iter().filter(|i| !i.hidden) {
            if to.contains(&b.id) {
                continue;
            }
            if let Some(a) = old.items.iter().find(|a| !a.hidden && !from.contains(&a.id) && same(&a.kind) == same(&b.kind) && test(a, b)) {
                from.insert(a.id);
                to.insert(b.id);
                out.push((a.id, b.id));
            }
        }
    }
    out
}

/// Place between two layers.
pub fn between(a: &Item, b: &Item, t: f32) -> [f32; 5] {
    let mix = |x: f32, y: f32| x + (y - x) * t;
    let (ca, cb) = (a.center(), b.center());
    let (w, h) = (mix(a.w, b.w), mix(a.h, b.h));
    // The short way round.
    let turn = (b.angle - a.angle + 540.0).rem_euclid(360.0) - 180.0;
    [mix(ca[0], cb[0]) - w / 2.0, mix(ca[1], cb[1]) - h / 2.0, w, h, a.angle + turn * t]
}
