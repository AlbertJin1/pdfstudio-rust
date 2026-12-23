//! Reads SVG drawings as layers whose colours and shapes stay editable.

use std::collections::HashMap;

use anyhow::{Result, bail};

use super::pptx_in::{Node, parse};
use super::render::Xf;
use super::shape::{self, Path, Seg};
use super::*;

/// More layers than this make no sense to edit; such a drawing is better used as a picture.
const MOST: usize = 1500;

/// Numbers of a list, also ones that are written without anything between them (`1.5.5-3`).
struct Numbers<'a>(&'a [u8]);

impl Numbers<'_> {
    fn skip(&mut self) {
        while self.0.first().is_some_and(|b| b.is_ascii_whitespace() || *b == b',') {
            self.0 = &self.0[1..];
        }
    }

    fn next(&mut self) -> Option<f32> {
        self.skip();
        let b = self.0;
        let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
        let (mut dot, mut digits) = (false, false);
        while let Some(c) = b.get(i) {
            match c {
                b'0'..=b'9' => digits = true,
                b'.' if !dot => dot = true,
                b'e' | b'E' if digits && b.get(i + 1).is_some_and(|n| n.is_ascii_digit() || matches!(n, b'+' | b'-')) => {
                    i += 2;
                    while b.get(i).is_some_and(u8::is_ascii_digit) {
                        i += 1;
                    }
                    break;
                }
                _ => break,
            }
            i += 1;
        }
        if !digits {
            return None;
        }
        self.0 = &b[i..];
        std::str::from_utf8(&b[..i]).ok()?.parse().ok()
    }

    /// The flags of an arc are single digits.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let v = *self.0.first()?;
        self.0 = &self.0[1..];
        Some(v == b'1')
    }
}

fn numbers(text: &str) -> Vec<f32> {
    let mut n = Numbers(text.as_bytes());
    std::iter::from_fn(|| n.next()).collect()
}

/// An elliptic arc as curves.
fn arc(out: &mut Path, from: P, mut r: P, turn: f32, large: bool, sweep: bool, to: P) {
    if (from[0] - to[0]).abs() + (from[1] - to[1]).abs() < 1e-6 {
        return;
    }
    r = r.map(f32::abs);
    if r[0] < 1e-6 || r[1] < 1e-6 {
        out.push(Seg::Line(to));
        return;
    }
    let (s, c) = turn.to_radians().sin_cos();
    let d = [(from[0] - to[0]) / 2.0, (from[1] - to[1]) / 2.0];
    let p = [c * d[0] + s * d[1], c * d[1] - s * d[0]];
    let grow = (p[0] / r[0]).powi(2) + (p[1] / r[1]).powi(2);
    if grow > 1.0 {
        r = r.map(|v| v * grow.sqrt());
    }
    let below = (r[0] * p[1]).powi(2) + (r[1] * p[0]).powi(2);
    let k = (((r[0] * r[1]).powi(2) - below) / below).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let m = [k * r[0] * p[1] / r[1], -k * r[1] * p[0] / r[0]];
    let mid = [c * m[0] - s * m[1] + (from[0] + to[0]) / 2.0, s * m[0] + c * m[1] + (from[1] + to[1]) / 2.0];
    let a = ((p[1] - m[1]) / r[1]).atan2((p[0] - m[0]) / r[0]);
    let b = ((-p[1] - m[1]) / r[1]).atan2((-p[0] - m[0]) / r[0]);
    let mut way = b - a;
    if sweep && way < 0.0 {
        way += std::f32::consts::TAU;
    } else if !sweep && way > 0.0 {
        way -= std::f32::consts::TAU;
    }
    let n = (way.abs() / std::f32::consts::FRAC_PI_2 - 1e-3).ceil().max(1.0);
    let step = way / n;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let at = |x: f32, y: f32| [mid[0] + c * r[0] * x - s * r[1] * y, mid[1] + s * r[0] * x + c * r[1] * y];
    for i in 0..n as usize {
        let ((s0, c0), (s1, c1)) = ((a + step * i as f32).sin_cos(), (a + step * (i + 1) as f32).sin_cos());
        out.push(Seg::Curve(at(c0 - k * s0, s0 + k * c0), at(c1 + k * s1, s1 - k * c1), if i + 1 == n as usize { to } else { at(c1, s1) }));
    }
}

/// Path data with all commands.
pub fn path(text: &str) -> Path {
    let mut out = Path::new();
    let mut n = Numbers(text.as_bytes());
    let (mut at, mut first, mut command) = ([0.0f32; 2], [0.0f32; 2], b'M');
    // Second control point of the last curve, for the smooth ones.
    let mut last: Option<(P, bool)> = None;
    loop {
        n.skip();
        let Some(b) = n.0.first() else { break };
        if b.is_ascii_alphabetic() {
            command = *b;
            n.0 = &n.0[1..];
        }
        let relative = command.is_ascii_lowercase();
        let base = if relative { at } else { [0.0; 2] };
        macro_rules! point {
            () => {
                match (n.next(), n.next()) {
                    (Some(x), Some(y)) => [base[0] + x, base[1] + y],
                    _ => break,
                }
            };
        }
        let mirrored = |cubic: bool| last.filter(|l| l.1 == cubic).map(|l| [2.0 * at[0] - l.0[0], 2.0 * at[1] - l.0[1]]).unwrap_or(at);
        let mut keep = None;
        match command.to_ascii_uppercase() {
            b'M' => {
                at = point!();
                first = at;
                out.push(Seg::Move(at));
                command = if relative { b'l' } else { b'L' };
            }
            b'L' => {
                at = point!();
                out.push(Seg::Line(at));
            }
            b'H' => {
                let Some(x) = n.next() else { break };
                at[0] = base[0] + x;
                out.push(Seg::Line(at));
            }
            b'V' => {
                let Some(y) = n.next() else { break };
                at[1] = base[1] + y;
                out.push(Seg::Line(at));
            }
            b'C' => {
                let (a, b) = (point!(), point!());
                at = point!();
                keep = Some((b, true));
                out.push(Seg::Curve(a, b, at));
            }
            b'S' => {
                let a = mirrored(true);
                let b = point!();
                at = point!();
                keep = Some((b, true));
                out.push(Seg::Curve(a, b, at));
            }
            q @ (b'Q' | b'T') => {
                let c = if q == b'Q' { point!() } else { mirrored(false) };
                let to = point!();
                let near = |p: P| [p[0] + (c[0] - p[0]) * 2.0 / 3.0, p[1] + (c[1] - p[1]) * 2.0 / 3.0];
                out.push(Seg::Curve(near(at), near(to), to));
                at = to;
                keep = Some((c, false));
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(turn), Some(large), Some(sweep)) = (n.next(), n.next(), n.next(), n.flag(), n.flag()) else { break };
                let to = point!();
                arc(&mut out, at, [rx, ry], turn, large, sweep, to);
                at = to;
            }
            b'Z' => {
                out.push(Seg::Close);
                at = first;
                // Whatever follows without a move starts where the figure began.
                n.skip();
                if n.0.first().is_some_and(|b| !matches!(b, b'M' | b'm' | b'Z' | b'z') && b.is_ascii_alphabetic()) {
                    out.push(Seg::Move(at));
                } else if n.0.first().is_some_and(|b| !b.is_ascii_alphabetic()) {
                    break;
                }
            }
            _ => break,
        }
        last = keep;
    }
    out
}

fn transform(text: &str) -> Xf {
    let mut out = Xf::scale(1.0);
    for part in text.split(')') {
        let Some((name, rest)) = part.split_once('(') else { continue };
        let v = numbers(rest);
        let g = |i: usize| v.get(i).copied();
        let one = match name.trim_matches(|c: char| c.is_whitespace() || c == ',') {
            "translate" => Xf([1.0, 0.0, 0.0, 1.0, g(0).unwrap_or(0.0), g(1).unwrap_or(0.0)]),
            "scale" => Xf([g(0).unwrap_or(1.0), 0.0, 0.0, g(1).or(g(0)).unwrap_or(1.0), 0.0, 0.0]),
            "rotate" => {
                let (s, c) = g(0).unwrap_or(0.0).to_radians().sin_cos();
                let (x, y) = (g(1).unwrap_or(0.0), g(2).unwrap_or(0.0));
                Xf([c, s, -s, c, x - c * x + s * y, y - s * x - c * y])
            }
            "matrix" if v.len() == 6 => Xf([v[0], v[1], v[2], v[3], v[4], v[5]]),
            "skewX" => Xf([1.0, 0.0, g(0).unwrap_or(0.0).to_radians().tan(), 1.0, 0.0, 0.0]),
            "skewY" => Xf([1.0, g(0).unwrap_or(0.0).to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
            _ => continue,
        };
        out = out.after(&one);
    }
    out
}

fn color(text: &str) -> Option<Rgb> {
    const NAMES: [(&str, u32); 40] = [
        ("black", 0), ("white", 0xffffff), ("red", 0xff0000), ("green", 0x008000), ("blue", 0x0000ff), ("yellow", 0xffff00), ("orange", 0xffa500), ("purple", 0x800080), ("pink", 0xffc0cb), ("gray", 0x808080),
        ("grey", 0x808080), ("silver", 0xc0c0c0), ("gold", 0xffd700), ("brown", 0xa52a2a), ("navy", 0x000080), ("teal", 0x008080), ("lime", 0x00ff00), ("cyan", 0x00ffff), ("aqua", 0x00ffff), ("magenta", 0xff00ff),
        ("fuchsia", 0xff00ff), ("maroon", 0x800000), ("olive", 0x808000), ("tomato", 0xff6347), ("coral", 0xff7f50), ("crimson", 0xdc143c), ("indigo", 0x4b0082), ("violet", 0xee82ee), ("beige", 0xf5f5dc), ("ivory", 0xfffff0),
        ("khaki", 0xf0e68c), ("salmon", 0xfa8072), ("skyblue", 0x87ceeb), ("steelblue", 0x4682b4), ("tan", 0xd2b48c), ("turquoise", 0x40e0d0), ("darkgray", 0xa9a9a9), ("lightgray", 0xd3d3d3), ("darkgreen", 0x006400), ("darkblue", 0x00008b),
    ];
    let text = text.trim().to_ascii_lowercase();
    let from = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8];
    if let Some(hex) = text.strip_prefix('#') {
        let long: String = if hex.len() == 3 || hex.len() == 4 { hex.chars().take(3).flat_map(|c| [c, c]).collect() } else { hex.chars().take(6).collect() };
        return u32::from_str_radix(&long, 16).ok().filter(|_| long.len() == 6).map(from);
    }
    if let Some(rest) = text.strip_prefix("rgb") {
        let rest = rest.trim_start_matches('a').trim_start_matches('(');
        let percent = rest.contains('%');
        let v = numbers(&rest.replace('%', " "));
        return (v.len() >= 3).then(|| [0, 1, 2].map(|i| (v[i] * if percent { 2.55 } else { 1.0 }).clamp(0.0, 255.0) as u8));
    }
    NAMES.iter().find(|n| n.0 == text).map(|n| from(n.1))
}

/// What is handed down from an element to the ones inside.
#[derive(Clone)]
struct Pen {
    xf: Xf,
    fill: Option<String>,
    stroke: Option<String>,
    ink: Rgb,
    width: f32,
    alpha: f32,
    fill_alpha: f32,
    stroke_alpha: f32,
    dash: Dash,
    size: f32,
    bold: bool,
    middle: Align,
}

struct Reading {
    rules: HashMap<String, Vec<(String, String)>>,
    ids: HashMap<String, Node>,
    items: Vec<Item>,
}

fn declarations(text: &str) -> Vec<(String, String)> {
    text.split(';').filter_map(|d| d.split_once(':')).map(|(a, b)| (a.trim().to_string(), b.trim().trim_end_matches("!important").trim().to_string())).collect()
}

fn collect(node: &Node, out: &mut Reading) {
    if node.name == "style" {
        for rule in node.text.split('}') {
            let Some((names, body)) = rule.split_once('{') else { continue };
            for name in names.split(',') {
                out.rules.entry(name.trim().to_string()).or_default().extend(declarations(body));
            }
        }
    }
    if let Some(id) = node.attr("id") {
        out.ids.insert(id.to_string(), node.clone());
    }
    node.kids.iter().for_each(|k| collect(k, out));
}

impl Reading {
    fn style(&self, node: &Node, pen: &Pen) -> Option<Pen> {
        let mut pen = pen.clone();
        let mut all: Vec<(String, String)> = node.attrs.clone();
        all.extend(self.rules.get(&node.name).into_iter().flatten().cloned());
        for class in node.attr("class").unwrap_or("").split_whitespace() {
            all.extend(self.rules.get(&format!(".{class}")).into_iter().flatten().cloned());
        }
        all.extend(self.rules.get(&format!("#{}", node.attr("id").unwrap_or("-"))).into_iter().flatten().cloned());
        all.extend(declarations(node.attr("style").unwrap_or("")));
        for (name, value) in all {
            let number = || numbers(&value).first().copied().map(|v| if value.trim().ends_with('%') { v / 100.0 } else { v });
            match name.as_str() {
                "display" if value == "none" => return None,
                "visibility" if value == "hidden" => return None,
                "fill" if value != "inherit" => pen.fill = (value != "none" && value != "transparent").then_some(value),
                "stroke" if value != "inherit" => pen.stroke = (value != "none" && value != "transparent").then_some(value),
                "color" => pen.ink = color(&value).unwrap_or(pen.ink),
                "stroke-width" => pen.width = number().unwrap_or(pen.width),
                "opacity" => pen.alpha *= number().unwrap_or(1.0),
                "fill-opacity" => pen.fill_alpha = number().unwrap_or(1.0),
                "stroke-opacity" => pen.stroke_alpha = number().unwrap_or(1.0),
                "stroke-dasharray" => pen.dash = if value == "none" { Dash::Solid } else { Dash::Dashed },
                "font-size" => pen.size = number().unwrap_or(pen.size),
                "font-weight" => pen.bold = matches!(value.as_str(), "bold" | "bolder" | "600" | "700" | "800" | "900"),
                "text-anchor" => pen.middle = match value.as_str() { "middle" => Align::Center, "end" => Align::Right, _ => Align::Left },
                "transform" => pen.xf = pen.xf.after(&transform(&value)),
                _ => {}
            }
        }
        Some(pen)
    }

    fn paint(&self, value: &str, ink: Rgb, depth: usize) -> Fill {
        if value.eq_ignore_ascii_case("currentcolor") {
            return Fill::Solid(ink);
        }
        let Some(rest) = value.strip_prefix("url(") else { return color(value).map(Fill::Solid).unwrap_or(Fill::Solid([0; 3])) };
        let id = rest.split(')').next().unwrap_or("").trim_matches(|c| matches!(c, '#' | '"' | '\''));
        let Some(node) = self.ids.get(id) else { return Fill::None };
        let mut stops = node.kids.iter().filter(|k| k.name == "stop").peekable();
        if stops.peek().is_none() {
            // Stops may be in another gradient this one points to.
            let link = node.attr("href").or(node.attr("xlink:href")).unwrap_or("");
            return if depth < 5 && !link.is_empty() { self.paint(&format!("url({link})"), ink, depth + 1) } else { Fill::None };
        }
        let tint = |n: &Node| n.attr("stop-color").map(String::from).or_else(|| declarations(n.attr("style").unwrap_or("")).into_iter().find(|d| d.0 == "stop-color").map(|d| d.1)).and_then(|c| color(&c)).unwrap_or([0; 3]);
        let stops: Vec<Rgb> = stops.map(tint).collect();
        let v = |name: &str, or: f32| node.attr(name).and_then(|t| numbers(t).first().map(|n| if t.ends_with('%') { n / 100.0 } else { *n })).unwrap_or(or);
        let angle = (v("y2", 0.0) - v("y1", 0.0)).atan2(v("x2", 1.0) - v("x1", 0.0)).to_degrees().rem_euclid(360.0);
        Fill::Gradient { from: stops[0], to: stops[stops.len() - 1], angle, radial: node.name == "radialGradient" }
    }

    fn figure(&mut self, path: Path, pen: &Pen) {
        let path = shape::map(&path, |p| pen.xf.at(p));
        // The real extent, not the one of the control points.
        let lines = shape::flatten(&path, 0.2);
        let b = bounds_of(&lines.iter().flat_map(|l| l.0.iter().copied()).collect::<Vec<_>>());
        if !b.iter().all(|v| v.is_finite()) || b[2] < b[0] {
            return;
        }
        let (w, h) = ((b[2] - b[0]).max(0.01), (b[3] - b[1]).max(0.01));
        let fill = pen.fill.as_ref().map(|f| self.paint(f, pen.ink, 0)).unwrap_or(Fill::None);
        let stroke = pen.stroke.as_ref().and_then(|s| self.paint(s, pen.ink, 0).first());
        let border = stroke.map(|color| Border { width: pen.width * pen.xf.factor(), color, dash: pen.dash }).unwrap_or_default();
        if fill == Fill::None && border.width <= 0.0 {
            return;
        }
        let alpha = pen.alpha * if fill == Fill::None { pen.stroke_alpha } else { pen.fill_alpha };
        let path = shape::map(&path, |p| [(p[0] - b[0]) / w, (p[1] - b[1]) / h]);
        self.items.push(Item { opacity: alpha.clamp(0.0, 1.0), ..Item::new(b[0], b[1], w, h, Kind::Shape(Shape { path, fill, border, ..Default::default() })) });
    }

    fn words(&mut self, node: &Node, pen: &Pen) {
        let mut text = node.text.split_whitespace().collect::<Vec<_>>().join(" ");
        for k in node.kids.iter().filter(|k| k.name == "tspan") {
            if k.attr("x").is_some() || k.attr("y").is_some() {
                if let Some(pen) = self.style(k, pen) {
                    self.words(k, &pen);
                }
            } else {
                text = format!("{text} {}", k.text.split_whitespace().collect::<Vec<_>>().join(" ")).trim().to_string();
            }
        }
        if text.is_empty() {
            return;
        }
        let k = pen.xf.factor();
        let at = pen.xf.at([node.num("x").unwrap_or(0.0), node.num("y").unwrap_or(0.0)]);
        let ink = pen.fill.as_ref().and_then(|f| self.paint(f, pen.ink, 0).first()).unwrap_or(pen.ink);
        let text = Text::plain(&text, Style { size: (pen.size * k).max(1.0), color: ink, bold: pen.bold, ..Default::default() });
        let l = text.layout(1e6);
        let (w, base) = (l.lines[0].width + 1.0, l.lines[0].base);
        let left = match pen.middle { Align::Center => w / 2.0, Align::Right => w, _ => 0.0 };
        let mut item = Item::new(at[0] - left, at[1] - base, w, l.height, Kind::Text(Text { align: pen.middle, ..text }));
        item.opacity = pen.alpha.clamp(0.0, 1.0);
        self.items.push(item);
    }

    fn walk(&mut self, node: &Node, pen: &Pen, depth: usize) {
        if depth > 60 || self.items.len() > MOST || matches!(node.name.as_str(), "defs" | "style" | "clipPath" | "mask" | "symbol" | "linearGradient" | "radialGradient" | "pattern" | "filter" | "marker" | "title" | "desc" | "metadata") {
            return;
        }
        let Some(mut pen) = self.style(node, pen) else { return };
        let n = |name: &str| node.attr(name).and_then(|t| numbers(t).first().copied()).unwrap_or(0.0);
        match node.name.as_str() {
            "path" => self.figure(path(node.attr("d").unwrap_or("")), &pen),
            "rect" => {
                let r = if node.attr("rx").is_some() { n("rx") } else { n("ry") };
                if n("width") > 0.0 && n("height") > 0.0 {
                    self.figure(shape::round_rect(n("x"), n("y"), n("width"), n("height"), r), &pen);
                }
            }
            "circle" => self.figure(shape::ellipse(n("cx") - n("r"), n("cy") - n("r"), 2.0 * n("r"), 2.0 * n("r"), false), &pen),
            "ellipse" => self.figure(shape::ellipse(n("cx") - n("rx"), n("cy") - n("ry"), 2.0 * n("rx"), 2.0 * n("ry"), false), &pen),
            "line" => {
                pen.fill = None;
                self.figure(vec![Seg::Move([n("x1"), n("y1")]), Seg::Line([n("x2"), n("y2")])], &pen);
            }
            kind @ ("polygon" | "polyline") => {
                let points = numbers(node.attr("points").unwrap_or(""));
                let mut path: Path = points.chunks_exact(2).enumerate().map(|(i, p)| if i == 0 { Seg::Move([p[0], p[1]]) } else { Seg::Line([p[0], p[1]]) }).collect();
                if kind == "polygon" {
                    path.push(Seg::Close);
                }
                self.figure(path, &pen);
            }
            "text" => self.words(node, &pen),
            "use" => {
                let link = node.attr("href").or(node.attr("xlink:href")).unwrap_or("").trim_start_matches('#').to_string();
                if let Some(target) = self.ids.get(&link).cloned() {
                    pen.xf = pen.xf.moved_in(n("x"), n("y"));
                    if target.name == "symbol" {
                        if let Some(pen) = self.style(&target, &pen) {
                            target.kids.iter().for_each(|k| self.walk(k, &pen, depth + 1));
                        }
                    } else {
                        self.walk(&target, &pen, depth + 1);
                    }
                }
            }
            _ => {
                let kids = node.kids.clone();
                kids.iter().for_each(|k| self.walk(k, &pen, depth + 1));
            }
        }
    }
}

/// The layers of a drawing, scaled so that the longer side has a length. They are one group.
pub fn read(bytes: &[u8], long: f32) -> Result<Vec<Item>> {
    if bytes.len() > 20 << 20 {
        bail!("The drawing is too large");
    }
    let root = parse(bytes)?;
    if root.name != "svg" {
        bail!("This is not an SVG drawing");
    }
    let mut reading = Reading { rules: HashMap::new(), ids: HashMap::new(), items: Vec::new() };
    collect(&root, &mut reading);
    let pen = Pen { xf: Xf::scale(1.0), fill: Some("black".into()), stroke: None, ink: [0; 3], width: 1.0, alpha: 1.0, fill_alpha: 1.0, stroke_alpha: 1.0, dash: Dash::Solid, size: 16.0, bold: false, middle: Align::Left };
    reading.walk(&root, &pen, 0);
    let mut items = reading.items;
    if items.is_empty() {
        bail!("There is nothing to draw in this file");
    }
    if items.len() > MOST {
        bail!("The drawing has too many parts. Save it as PNG and add it as a picture");
    }
    let b = bounds_of(&items.iter().flat_map(|i| i.corners()).collect::<Vec<_>>());
    let k = long / (b[2] - b[0]).max(b[3] - b[1]).max(0.01);
    let group = (items.len() > 1).then(new_id);
    for i in &mut items {
        i.x -= b[0];
        i.y -= b[1];
        i.scale(k, [0.0, 0.0]);
        i.group = group;
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_become_layers() {
        let svg = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 200 100">
            <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f00"/><stop offset="1" style="stop-color:rgb(0,0,255)"/></linearGradient><circle id="dot" r="5"/></defs>
            <style>.a{fill:#0a0;stroke:navy;stroke-width:2}</style>
            <rect class="a" width="200" height="100" rx="10"/>
            <g transform="translate(10 10) scale(2)" fill="url(#g)"><path d="M0,0h10v10h-10zM2 2a3 3 0 1 0 6 0 3 3 0 1 0-6 0z"/></g>
            <polygon points="100,10 120,50 80,50" fill="none" stroke="red"/><use xlink:href="#dot" x="150" y="50" fill="orange"/>
            <text x="100" y="80" text-anchor="middle" font-size="12">Hello</text><path d="M0 0" display="none"/></svg>"##;
        let items = read(svg, 400.0).unwrap();
        assert_eq!(items.len(), 5);
        assert!((items[0].w - 400.0).abs() < 0.1 && (items[0].h - 200.0).abs() < 0.1);
        let shape = |i: usize| if let Kind::Shape(s) = &items[i].kind { s.clone() } else { panic!() };
        assert_eq!((shape(0).fill, shape(0).border.color), (Fill::Solid([0, 170, 0]), [0, 0, 128]));
        assert!(matches!(shape(1).fill, Fill::Gradient { from: [255, 0, 0], to: [0, 0, 255], angle, .. } if (angle - 90.0).abs() < 0.1));
        assert!((items[1].x - 20.0).abs() < 0.1 && (items[1].w - 40.0).abs() < 0.1, "{:?}", items[1]);
        assert!((items[3].x - 290.0).abs() < 0.1 && (items[3].w - 20.0).abs() < 0.1);
        assert_eq!(items[4].text().unwrap().string(), "Hello");
        assert!(items.iter().all(|i| i.group == items[0].group));
        assert!(read(b"<html></html>", 100.0).is_err());
    }

    #[test]
    fn numbers_may_stand_without_spaces() {
        assert_eq!(numbers("1.5.5-3e2,4"), [1.5, 0.5, -300.0, 4.0]);
        let p = path("m1 1 2 0a1 1 0 01 1 1q1 0 1 1t1 1");
        assert_eq!(p.len(), 5);
        assert!(matches!(p[4], Seg::Curve(_, _, e) if (e[0] - 6.0).abs() < 1e-4 && (e[1] - 4.0).abs() < 1e-4), "{p:?}");
    }
}
