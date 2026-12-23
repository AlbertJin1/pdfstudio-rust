//! Charts, drawn from a small table of numbers.

use serde::{Deserialize, Serialize};

use super::render::Op;
use super::shape::{self, Seg};
use super::text::{Align, Style, Text, VAlign};
use super::{Border, Dash, Fill, P, Rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ChartKind {
    #[default]
    Columns,
    Bars,
    Line,
    Area,
    Pie,
    Donut,
    Stacked,
    StackedBars,
    Combo,
    Radar,
    HalfDonut,
    Rings,
    Funnel,
    Progress,
}

impl ChartKind {
    pub const ALL: [(ChartKind, &'static str); 14] = [
        (ChartKind::Columns, "Columns"),
        (ChartKind::Stacked, "Stacked columns"),
        (ChartKind::Bars, "Bars"),
        (ChartKind::StackedBars, "Stacked bars"),
        (ChartKind::Line, "Line"),
        (ChartKind::Area, "Area"),
        (ChartKind::Combo, "Columns and line"),
        (ChartKind::Radar, "Radar"),
        (ChartKind::Pie, "Pie"),
        (ChartKind::Donut, "Donut"),
        (ChartKind::HalfDonut, "Half donut"),
        (ChartKind::Rings, "Rings"),
        (ChartKind::Funnel, "Funnel"),
        (ChartKind::Progress, "Progress bars"),
    ];

    /// Has one colour for each row instead of one for each series.
    pub fn round(self) -> bool {
        matches!(self, ChartKind::Pie | ChartKind::Donut | ChartKind::HalfDonut | ChartKind::Rings | ChartKind::Funnel | ChartKind::Progress)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Series {
    pub name: String,
    pub values: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chart {
    pub kind: ChartKind,
    pub labels: Vec<String>,
    pub series: Vec<Series>,
    pub colors: Vec<Rgb>,
    pub ink: Rgb,
    pub font: String,
    pub size: f32,
    pub legend: bool,
    pub values: bool,
    pub grid: bool,
    /// Written before and after each number.
    pub unit: [String; 2],
}

impl Default for Chart {
    fn default() -> Self {
        Self {
            kind: ChartKind::Columns,
            labels: ["Jan", "Feb", "Mar", "Apr"].map(String::from).to_vec(),
            series: vec![Series { name: "Series 1".into(), values: vec![12.0, 19.0, 15.0, 24.0] }],
            colors: vec![[80, 90, 220], [240, 140, 60], [40, 170, 140], [220, 80, 120], [130, 140, 160], [240, 200, 70]],
            ink: [60, 64, 76],
            font: "Arial".into(),
            size: 24.0,
            legend: false,
            values: true,
            grid: true,
            unit: Default::default(),
        }
    }
}

/// A round step so that about four lines cover the range.
fn step(range: f32) -> f32 {
    let raw = (range / 4.0).max(1e-6);
    let ten = 10f32.powf(raw.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().map(|m| m * ten).find(|s| *s >= raw * 0.999).unwrap_or(raw)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

impl Chart {
    pub fn round(&self) -> bool {
        self.kind.round()
    }

    pub fn color(&self, i: usize) -> Rgb {
        let n = self.colors.len().max(1);
        let base = self.colors.get(i % n).copied().unwrap_or([90, 100, 220]);
        // Once the colours are used up they come back lighter.
        mix(base, [255; 3], 0.35 * (i / n).min(2) as f32)
    }

    fn number(&self, v: f32) -> String {
        let v = (v * 100.0).round() / 100.0;
        let text = if v.fract() == 0.0 { format!("{:.0}", v.abs()) } else { format!("{:.2}", v.abs()).trim_end_matches('0').to_string() };
        let (whole, rest) = text.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((text.clone(), String::new()));
        let mut grouped = String::new();
        for (i, c) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i) % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(c);
        }
        format!("{}{}{grouped}{rest}{}", if v < 0.0 { "-" } else { "" }, self.unit[0], self.unit[1])
    }

    fn style(&self, bold: bool, color: Rgb) -> Style {
        Style { font: self.font.clone(), size: self.size, color, bold, ..Default::default() }
    }

    pub fn ops(&self, w: f32, h: f32) -> Vec<Op> {
        let mut out = Vec::new();
        let s = self.size;
        let width = |t: &str| Text::plain(t, self.style(false, self.ink)).layout(1e5).lines[0].width;
        let label = |out: &mut Vec<Op>, text: &str, r: [f32; 4], align: Align, bold: bool| {
            if !text.is_empty() {
                out.push(Op::Text { text: Text { align, valign: VAlign::Middle, ..Text::plain(text, self.style(bold, self.ink)) }, rect: r });
            }
        };
        let value = |i: usize, j: usize| self.series.get(i).and_then(|s| s.values.get(j)).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
        let mut bottom = h;
        let names: Vec<&str> = if self.round() { self.labels.iter().map(String::as_str).collect() } else { self.series.iter().map(|s| s.name.as_str()).collect() };
        if self.legend && !names.is_empty() && self.kind != ChartKind::Progress {
            // Entries flow over as many rows as they need.
            let mut rows: Vec<(Vec<usize>, f32)> = vec![(Vec::new(), 0.0)];
            for (i, name) in names.iter().enumerate() {
                let need = width(name) + s * 2.2;
                if rows[rows.len() - 1].1 + need > w && !rows[rows.len() - 1].0.is_empty() {
                    rows.push((Vec::new(), 0.0));
                }
                let row = rows.last_mut().expect("never empty");
                row.0.push(i);
                row.1 += need;
            }
            bottom -= rows.len() as f32 * s * 1.6 + s * 0.3;
            for (r, (entries, total)) in rows.iter().enumerate() {
                let mut x = (w - total + s * 0.8) / 2.0;
                let y = bottom + s * 0.3 + r as f32 * s * 1.6;
                for i in entries {
                    out.push(Op::Fill { path: shape::round_rect(x, y + s * 0.45, s * 0.75, s * 0.75, s * 0.2), fill: Fill::Solid(self.color(*i)), alpha: 1.0 });
                    let text = width(names[*i]);
                    label(&mut out, names[*i], [x + s * 1.1, y, text + s * 0.5, s * 1.6], Align::Left, false);
                    x += text + s * 2.2;
                }
            }
        }
        let count = self.labels.len().max(1);
        // Text on a coloured part.
        let inside = |out: &mut Vec<Op>, text: &str, r: [f32; 4], on: Rgb, align: Align| {
            let light = 0.299 * on[0] as f32 + 0.587 * on[1] as f32 + 0.114 * on[2] as f32 > 150.0;
            let color = if light { [24, 24, 32] } else { [255; 3] };
            if !text.is_empty() {
                out.push(Op::Text { text: Text { align, valign: VAlign::Middle, ..Text::plain(text, self.style(true, color)) }, rect: r });
            }
        };
        // Of a hundred, or of the largest number when there are larger ones.
        let whole = (0..count).map(|j| value(0, j)).fold(100.0, f32::max);
        let track = |out: &mut Vec<Op>, path| out.push(Op::Fill { path, fill: Fill::Solid(self.ink), alpha: 0.12 });
        match self.kind {
            ChartKind::Progress => {
                let slot = bottom / count as f32;
                for j in 0..count {
                    let y = slot * j as f32;
                    let thick = (slot - s * 1.9).clamp(s * 0.25, s * 1.1);
                    let line = y + (slot - thick - s * 1.5) / 2.0;
                    label(&mut out, self.labels.get(j).map(String::as_str).unwrap_or_default(), [0.0, line, w * 0.75, s * 1.4], Align::Left, false);
                    if self.values {
                        label(&mut out, &self.number(value(0, j)), [w * 0.5, line, w * 0.5, s * 1.4], Align::Right, true);
                    }
                    let at = line + s * 1.5;
                    track(&mut out, shape::round_rect(0.0, at, w, thick, thick / 2.0));
                    let long = w * (value(0, j) / whole).clamp(0.0, 1.0);
                    if long > 0.0 {
                        out.push(Op::Fill { path: shape::round_rect(0.0, at, long.max(thick), thick, thick / 2.0), fill: Fill::Solid(self.color(j)), alpha: 1.0 });
                    }
                }
                return out;
            }
            ChartKind::Rings => {
                let r = (w.min(bottom) / 2.0).max(4.0);
                let c = [w / 2.0, bottom / 2.0];
                let step = r * 0.78 / count as f32;
                for j in 0..count {
                    let (far, near) = (r - step * j as f32, r - step * (j as f32 + 0.72));
                    track(&mut out, shape::sector(c, far, near, 0.0, 0.99999));
                    let share = (value(0, j) / whole).clamp(0.0, 0.99999);
                    if share > 0.0 {
                        out.push(Op::Fill { path: shape::sector(c, far, near, 0.0, share), fill: Fill::Solid(self.color(j)), alpha: 1.0 });
                    }
                }
                if self.values && count == 1 {
                    let text = Text { align: Align::Center, valign: VAlign::Middle, ..Text::plain(&self.number(value(0, 0)), Style { size: r * 0.42, ..self.style(true, self.ink) }) };
                    out.push(Op::Text { text, rect: [c[0] - r, c[1] - r, r * 2.0, r * 2.0] });
                } else if self.values {
                    // Numbers stand at the start of their ring.
                    for j in 0..count {
                        let y = c[1] - r + step * (j as f32 + 0.36);
                        label(&mut out, &self.number(value(0, j)), [c[0] - r, y - s * 0.8, r - s * 0.4, s * 1.6], Align::Right, true);
                    }
                }
                return out;
            }
            ChartKind::Funnel => {
                let most = (0..count).map(|j| value(0, j)).fold(1e-6, f32::max);
                let names = if self.legend { 0.0 } else { (self.labels.iter().map(|l| width(l)).fold(0.0, f32::max) + s).min(w * 0.4) };
                let (room, slot) = (w - names, bottom / count as f32);
                let gap = (slot * 0.06).min(8.0);
                let wide = |j: usize| room * (value(0, j) / most).clamp(0.02, 1.0);
                for j in 0..count {
                    let (a, b) = (wide(j), if j + 1 < count { wide(j + 1) } else { wide(j) * 0.8 });
                    let (y, c) = (slot * j as f32, names + room / 2.0);
                    let path = vec![Seg::Move([c - a / 2.0, y]), Seg::Line([c + a / 2.0, y]), Seg::Line([c + b / 2.0, y + slot - gap]), Seg::Line([c - b / 2.0, y + slot - gap]), Seg::Close];
                    out.push(Op::Fill { path, fill: Fill::Solid(self.color(j)), alpha: 1.0 });
                    if self.values {
                        inside(&mut out, &self.number(value(0, j)), [names, y, room, slot - gap], self.color(j), Align::Center);
                    }
                    if names > 0.0 {
                        label(&mut out, self.labels.get(j).map(String::as_str).unwrap_or_default(), [0.0, y, names - s * 0.5, slot - gap], Align::Left, false);
                    }
                }
                return out;
            }
            ChartKind::HalfDonut => {
                let total: f32 = (0..count).map(|j| value(0, j).max(0.0)).sum();
                let edge = if self.values { s * 1.9 } else { 0.0 };
                let r = (w / 2.0 - edge * 1.4).min(bottom - edge).max(4.0);
                let c = [w / 2.0, (bottom + r + edge) / 2.0];
                let mut at = 0.0;
                for j in 0..count {
                    let share = value(0, j).max(0.0) / total.max(1e-6) / 2.0;
                    if share <= 0.0 {
                        continue;
                    }
                    let turn = at - 0.25;
                    out.push(Op::Fill { path: shape::sector(c, r, r * 0.6, turn, turn + share), fill: Fill::Solid(self.color(j)), alpha: 1.0 });
                    if self.values {
                        let (sin, cos) = ((turn + share / 2.0) * std::f32::consts::TAU).sin_cos();
                        let p = [c[0] + sin * (r + s * 1.5), c[1] - cos * (r + s * 0.95)];
                        label(&mut out, &format!("{:.0}%", share * 200.0), [p[0] - s * 2.0, p[1] - s * 0.8, s * 4.0, s * 1.6], Align::Center, true);
                    }
                    at += share;
                }
                return out;
            }
            ChartKind::Radar => {
                let corners = count.max(3);
                let most = (0..self.series.len()).flat_map(|i| (0..count).map(move |j| value(i, j))).fold(0.0, f32::max);
                let unit = step(most.max(1e-3));
                let top = (most / unit).ceil().max(1.0) * unit;
                let r = (w / 2.0 - s * 3.2).min(bottom / 2.0 - s * 1.8).max(4.0);
                let c = [w / 2.0, bottom / 2.0];
                let at = |j: usize, r: f32| {
                    let (sin, cos) = (j as f32 / corners as f32 * std::f32::consts::TAU).sin_cos();
                    [c[0] + sin * r, c[1] - cos * r]
                };
                let around = |f: &dyn Fn(usize) -> f32| {
                    let mut path: Vec<Seg> = (0..corners).map(|j| if j == 0 { Seg::Move(at(j, f(j))) } else { Seg::Line(at(j, f(j))) }).collect();
                    path.push(Seg::Close);
                    path
                };
                if self.grid {
                    let mut lines: Vec<Seg> = (1..=(top / unit).round() as usize).flat_map(|n| around(&|_| r * n as f32 * unit / top)).collect();
                    lines.extend((0..corners).flat_map(|j| [Seg::Move(c), Seg::Line(at(j, r))]));
                    out.push(Op::Stroke { path: lines, border: Border { width: s * 0.06, color: self.ink, dash: Dash::Solid }, round: false, alpha: 0.2 });
                }
                for i in 0..self.series.len() {
                    let path = around(&|j| r * (value(i, j) / top).clamp(0.0, 1.0));
                    out.push(Op::Fill { path: path.clone(), fill: Fill::Solid(self.color(i)), alpha: 0.25 });
                    out.push(Op::Stroke { path, border: Border { width: s * 0.15, color: self.color(i), dash: Dash::Solid }, round: true, alpha: 1.0 });
                }
                for (j, name) in self.labels.iter().enumerate() {
                    let p = at(j, r + s * 1.1);
                    let side = p[0] - c[0];
                    let (x, align) = if side.abs() < r * 0.2 { (p[0] - s * 6.0, Align::Center) } else if side > 0.0 { (p[0] - s * 0.4, Align::Left) } else { (p[0] - s * 11.6, Align::Right) };
                    label(&mut out, name, [x, p[1] - s * 0.8, s * 12.0, s * 1.6], align, false);
                }
                return out;
            }
            _ => {}
        }
        if self.round() {
            let total: f32 = (0..count).map(|j| value(0, j).max(0.0)).sum();
            let edge = if self.values { s * 1.7 } else { 0.0 };
            let r = ((w / 2.0 - edge * 1.3).min(bottom / 2.0 - edge)).max(4.0);
            let c = [w / 2.0, bottom / 2.0];
            let mut at = 0.0;
            for j in 0..count {
                let share = value(0, j).max(0.0) / total.max(1e-6);
                if share <= 0.0 {
                    continue;
                }
                let inner = if self.kind == ChartKind::Donut { r * 0.6 } else { 0.0 };
                out.push(Op::Fill { path: shape::sector(c, r, inner, at, at + share), fill: Fill::Solid(self.color(j)), alpha: 1.0 });
                if self.values {
                    let (sin, cos) = ((at + share / 2.0) * std::f32::consts::TAU).sin_cos();
                    let p = [c[0] + sin * (r + s * 1.5), c[1] - cos * (r + s * 0.95)];
                    label(&mut out, &format!("{:.0}%", share * 100.0), [p[0] - s * 2.0, p[1] - s * 0.8, s * 4.0, s * 1.6], Align::Center, true);
                }
                at += share;
            }
            // Thin gaps between the parts would show the slide; the parts simply touch.
            return out;
        }
        let bars = matches!(self.kind, ChartKind::Bars | ChartKind::StackedBars);
        let stacked = matches!(self.kind, ChartKind::Stacked | ChartKind::StackedBars);
        let lined = |i: usize| matches!(self.kind, ChartKind::Line | ChartKind::Area) || self.kind == ChartKind::Combo && self.series.len() > 1 && i + 1 == self.series.len();
        let all = || {
            (0..self.series.len()).flat_map(|i| {
                (0..count).map(move |j| {
                    // Stacked parts reach as far as all parts below them together.
                    let v = value(i, j);
                    if stacked { (0..=i).map(|n| value(n, j)).filter(|x| (*x < 0.0) == (v < 0.0)).sum() } else { v }
                })
            })
        };
        let (low, high) = (all().fold(0.0, f32::min), all().fold(0.0, f32::max));
        let unit = step((high - low).max(1e-3));
        let (low, high) = ((low / unit).floor() * unit, (high / unit * if self.values { 1.04 } else { 1.0 }).ceil().max(1.0) * unit);
        let ticks: Vec<f32> = (0..=((high - low) / unit).round() as usize).map(|i| low + i as f32 * unit).collect();
        let widest = if bars { self.labels.iter().map(|l| width(l)).fold(0.0, f32::max).min(w * 0.35) } else { ticks.iter().map(|t| width(&self.number(*t))).fold(0.0, f32::max) };
        let axis = bars || self.grid;
        let left = if axis { widest + s * 0.7 } else { 0.0 };
        let (top, right) = (s * 0.8, if bars { w - s * 2.4 } else { w });
        let foot = if bars && !self.grid { bottom } else { bottom - s * 1.7 };
        // Position of a value along its axis.
        let along = |v: f32| {
            let t = (v - low) / (high - low);
            if bars { left + (right - left) * t } else { foot - (foot - top) * t }
        };
        if self.grid {
            for t in &ticks {
                let at = along(*t);
                let (a, b) = if bars { ([at, 0.0], [at, foot]) } else { ([left, at], [w, at]) };
                let strong = *t == 0.0;
                out.push(Op::Stroke { path: vec![Seg::Move(a), Seg::Line(b)], border: Border { width: s * 0.06, color: self.ink, dash: Dash::Solid }, round: false, alpha: if strong { 0.55 } else { 0.16 } });
                let r = if bars { [at - s * 3.0, foot + s * 0.3, s * 6.0, s * 1.4] } else { [0.0, at - s * 0.8, widest + s * 0.2, s * 1.6] };
                label(&mut out, &self.number(*t), r, if bars { Align::Center } else { Align::Right }, false);
            }
        }
        let slot = if bars { foot } else { w - left } / count as f32;
        for (j, name) in self.labels.iter().enumerate() {
            let at = slot * j as f32;
            let r = if bars { [0.0, at, widest + s * 0.3, slot] } else { [left + at, foot + s * 0.3, slot, s * 1.4] };
            label(&mut out, name, r, if bars { Align::Right } else { Align::Center }, false);
        }
        let zero = along(0.0);
        let n = if stacked { 1 } else if self.kind == ChartKind::Combo { self.series.len().saturating_sub(1).max(1) } else { self.series.len().max(1) };
        let mut piled = vec![[0.0f32; 2]; count];
        for i in 0..self.series.len() {
            let color = self.color(i);
            if lined(i) {
                let points: Vec<P> = (0..count).map(|j| [left + slot * (j as f32 + 0.5), along(value(i, j))]).collect();
                let path: Vec<Seg> = points.iter().enumerate().map(|(k, p)| if k == 0 { Seg::Move(*p) } else { Seg::Line(*p) }).collect();
                if self.kind == ChartKind::Area {
                    let mut area = path.clone();
                    area.extend([Seg::Line([points[count - 1][0], zero]), Seg::Line([points[0][0], zero]), Seg::Close]);
                    out.push(Op::Fill { path: area, fill: Fill::Solid(color), alpha: 0.28 });
                }
                out.push(Op::Stroke { path, border: Border { width: s * 0.18, color, dash: Dash::Solid }, round: true, alpha: 1.0 });
                for p in &points {
                    let r = s * 0.24;
                    out.push(Op::Fill { path: shape::ellipse(p[0] - r, p[1] - r, r * 2.0, r * 2.0, false), fill: Fill::Solid(color), alpha: 1.0 });
                }
            }
            for j in 0..count {
                let v = value(i, j);
                if stacked {
                    let pile = &mut piled[j][usize::from(v < 0.0)];
                    let (from, to) = (along(*pile), along(*pile + v));
                    *pile += v;
                    let (a, long) = (from.min(to), (from - to).abs());
                    if long > 0.01 {
                        let thick = slot * 0.62;
                        let side = slot * (j as f32 + 0.19);
                        let r = if bars { [a, side, long, thick] } else { [left + side, a, thick, long] };
                        out.push(Op::Fill { path: shape::round_rect(r[0], r[1], r[2], r[3], 0.0), fill: Fill::Solid(color), alpha: 1.0 });
                        let text = self.number(v);
                        if self.values && (if bars { r[2] > width(&text) * 1.1 } else { r[3] > s * 1.3 }) {
                            inside(&mut out, &text, r, color, Align::Center);
                        }
                    }
                    continue;
                }
                let end = along(v);
                let mut spot = [left + slot * (j as f32 + 0.5), end];
                if !lined(i) {
                    let thick = slot * 0.66 / n as f32;
                    let from = slot * (j as f32 + 0.17) + thick * i as f32;
                    let gap = (thick * 0.06).min(3.0);
                    let (a, b) = (zero.min(end), (zero - end).abs());
                    let r = if bars { [a, from + gap, b, thick - 2.0 * gap] } else { [left + from + gap, a, thick - 2.0 * gap, b] };
                    if b > 0.01 {
                        out.push(Op::Fill { path: shape::round_rect(r[0], r[1], r[2], r[3], (thick * 0.08).min(s * 0.25)), fill: Fill::Solid(color), alpha: 1.0 });
                    }
                    spot = if bars { [end, from + thick / 2.0] } else { [left + from + thick / 2.0, end] };
                }
                if self.values {
                    let text = self.number(v);
                    if self.kind == ChartKind::Combo && lined(i) {
                        // The line runs over the columns, so its numbers get a ground of their own.
                        let wide = width(&text) * 1.1 + s * 0.7;
                        let r = [spot[0] - wide / 2.0, spot[1] - s * 1.65, wide, s * 1.3];
                        out.push(Op::Fill { path: shape::round_rect(r[0], r[1], r[2], r[3], s * 0.35), fill: Fill::Solid(color), alpha: 1.0 });
                        inside(&mut out, &text, r, color, Align::Center);
                    } else if bars {
                        label(&mut out, &text, [spot[0] + s * 0.35, spot[1] - s * 0.8, s * 6.0, s * 1.6], Align::Left, true);
                    } else {
                        let up = if v < 0.0 { s * 0.05 } else { -s * 1.4 - if !lined(i) { 0.0 } else { s * 0.2 } };
                        label(&mut out, &text, [spot[0] - s * 3.0, spot[1] + up, s * 6.0, s * 1.4], Align::Center, true);
                    }
                }
            }
        }
        out
    }
}
