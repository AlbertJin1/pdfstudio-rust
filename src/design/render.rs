//! Turns layers into drawing steps, and drawing steps into pictures.

use ab_glyph::{Font, OutlineCurve};

use super::raster::{self, Canvas, Polys};
use super::shape::{self, Path, Seg};
use super::text::{Effect, Layout, SKEW, Text};
use super::{Adjust, Assets, Border, Dash, Fill, Item, Kind, P, Rgb, Slide, Tip};

/// One drawing step, in the coordinates of the unturned layer.
#[derive(Clone, Debug)]
pub enum Op {
    Fill { path: Path, fill: Fill, alpha: f32 },
    Stroke { path: Path, border: Border, round: bool, alpha: f32 },
    /// A picture laid into `rect` (left, top, width, height), of which only `clip` is seen.
    Picture { asset: String, rect: [f32; 4], clip: Path, adjust: Adjust, alpha: f32 },
    Text { text: Text, rect: [f32; 4] },
}

/// Moves, turns and scales points: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy, Debug)]
pub struct Xf(pub [f32; 6]);

impl Xf {
    pub fn scale(k: f32) -> Xf {
        Xf([k, 0.0, 0.0, k, 0.0, 0.0])
    }

    pub fn at(&self, p: P) -> P {
        let m = &self.0;
        [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
    }

    /// This one after `first`.
    pub fn after(&self, first: &Xf) -> Xf {
        let (m, n) = (&self.0, &first.0);
        let o = self.at([n[4], n[5]]);
        Xf([m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3], o[0], o[1]])
    }

    pub fn moved(mut self, x: f32, y: f32) -> Xf {
        self.0[4] += x;
        self.0[5] += y;
        self
    }

    /// Moves first, then does the rest.
    pub fn moved_in(&self, x: f32, y: f32) -> Xf {
        self.after(&Xf([1.0, 0.0, 0.0, 1.0, x, y]))
    }

    fn inverse(&self) -> Xf {
        let m = &self.0;
        let d = m[0] * m[3] - m[1] * m[2];
        let d = if d.abs() < 1e-9 { 1e-9 } else { d };
        let i = Xf([m[3] / d, -m[1] / d, -m[2] / d, m[0] / d, 0.0, 0.0]);
        let o = i.at([m[4], m[5]]);
        i.moved(-o[0], -o[1])
    }

    pub fn factor(&self) -> f32 {
        let m = &self.0;
        (m[0] * m[3] - m[1] * m[2]).abs().sqrt()
    }

    /// From a layer to the slide.
    pub fn of(item: &Item) -> Xf {
        let (s, c) = item.angle.to_radians().sin_cos();
        let o = item.place([0.0, 0.0]);
        Xf([c, s, -s, c, o[0], o[1]])
    }
}

/// Mirrors a layer in its own box.
pub fn flip(item: &Item) -> Option<Xf> {
    let [x, y] = item.flip;
    (x || y).then(|| Xf([if x { -1.0 } else { 1.0 }, 0.0, 0.0, if y { -1.0 } else { 1.0 }, if x { item.w } else { 0.0 }, if y { item.h } else { 0.0 }]))
}

fn picture_ops(p: &super::Picture, w: f32, h: f32) -> Vec<Op> {
    let clip = shape::outline(p.mask, w, h, p.radius);
    let mut out = Vec::new();
    if p.asset.is_empty() {
        // A frame that waits for its picture: sky and hills.
        out.push(Op::Fill { path: clip.clone(), fill: Fill::Gradient { from: [205, 214, 230], to: [231, 236, 244], angle: 90.0, radial: false }, alpha: 1.0 });
        let s = w.min(h) * 0.34;
        let (x, y) = ((w - s) / 2.0, (h - s) / 2.0);
        let hill = |points: &[P]| -> Path { points.iter().map(|p| [x + p[0] * s, y + p[1] * s]).enumerate().map(|(i, p)| if i == 0 { Seg::Move(p) } else { Seg::Line(p) }).chain([Seg::Close]).collect() };
        out.push(Op::Fill { path: shape::ellipse(x + s * 0.62, y + s * 0.05, s * 0.24, s * 0.24, false), fill: Fill::Solid([255; 3]), alpha: 0.9 });
        out.push(Op::Fill { path: hill(&[[0.0, 0.95], [0.38, 0.3], [0.62, 0.66], [0.74, 0.5], [1.0, 0.95]]), fill: Fill::Solid([255; 3]), alpha: 0.9 });
    } else {
        let c = p.crop;
        let (iw, ih) = (w / c[2].max(0.001), h / c[3].max(0.001));
        out.push(Op::Picture { asset: p.asset.clone(), rect: [-c[0] * iw, -c[1] * ih, iw, ih], clip: clip.clone(), adjust: p.adjust, alpha: 1.0 });
    }
    if p.border.width > 0.0 {
        out.push(Op::Stroke { path: clip, border: p.border, round: false, alpha: 1.0 });
    }
    out
}

fn line_ops(l: &super::Line, w: f32, h: f32) -> Vec<Op> {
    let (y, t) = (h / 2.0, l.stroke.width.max(0.5));
    let mut out = Vec::new();
    let mut ends = [0.0, w];
    for (i, tip) in [l.start, l.end].into_iter().enumerate() {
        let (at, dir) = if i == 0 { (0.0, 1.0) } else { (w, -1.0) };
        let size = (t * 3.4).max(t + 6.0).min(w.max(1.0));
        let solid = |path| Op::Fill { path, fill: Fill::Solid(l.stroke.color), alpha: 1.0 };
        match tip {
            Tip::None => {}
            Tip::Arrow => {
                out.push(solid(vec![Seg::Move([at, y]), Seg::Line([at + dir * size, y - size * 0.55]), Seg::Line([at + dir * size, y + size * 0.55]), Seg::Close]));
                ends[i] = at + dir * size * 0.8;
            }
            Tip::Circle => {
                let r = size * 0.45;
                out.push(solid(shape::ellipse(at + dir * r - r, y - r, 2.0 * r, 2.0 * r, false)));
                ends[i] = at + dir * r;
            }
            Tip::Bar => out.push(solid(shape::round_rect(at.min(at + dir * t), y - size * 0.6, t, size * 1.2, 0.0))),
        }
    }
    out.insert(0, Op::Stroke { path: vec![Seg::Move([ends[0], y]), Seg::Line([ends[1], y])], border: Border { width: t, ..l.stroke }, round: l.stroke.dash == Dash::Dotted, alpha: 1.0 });
    out
}

/// A smooth line through the points of the pen.
pub fn ink_path(points: &[P], w: f32, h: f32) -> Path {
    let p: Vec<P> = points.iter().map(|p| [p[0] * w, p[1] * h]).collect();
    let mut out = Path::new();
    if let Some(first) = p.first() {
        out.push(Seg::Move(*first));
        if p.len() == 1 {
            out.push(Seg::Line([first[0] + 0.02, first[1]]));
        }
    }
    for i in 1..p.len() {
        let (a, b, c, d) = (p[i.saturating_sub(2)], p[i - 1], p[i], p[(i + 1).min(p.len() - 1)]);
        out.push(Seg::Curve([b[0] + (c[0] - a[0]) / 6.0, b[1] + (c[1] - a[1]) / 6.0], [c[0] - (d[0] - b[0]) / 6.0, c[1] - (d[1] - b[1]) / 6.0], c));
    }
    out
}

/// Drawing steps of a layer.
pub fn ops(item: &Item) -> Vec<Op> {
    let (w, h) = (item.w, item.h);
    let whole = [0.0, 0.0, w, h];
    match &item.kind {
        Kind::Text(t) => vec![Op::Text { text: t.clone(), rect: whole }],
        Kind::Shape(s) => {
            let path = s.outline(w, h);
            let mut out = Vec::new();
            if s.fill != Fill::None {
                out.push(Op::Fill { path: path.clone(), fill: s.fill, alpha: 1.0 });
            }
            if s.border.width > 0.0 {
                out.push(Op::Stroke { path, border: s.border, round: false, alpha: 1.0 });
            }
            if !s.text.is_empty() {
                out.push(Op::Text { text: s.text.clone(), rect: whole });
            }
            out
        }
        Kind::Line(l) => line_ops(l, w, h),
        Kind::Picture(p) => picture_ops(p, w, h),
        Kind::Icon(i) => {
            let k = w.min(h) / 24.0;
            let (x, y) = ((w - 24.0 * k) / 2.0, (h - 24.0 * k) / 2.0);
            let mut path = Path::new();
            for (points, closed) in super::icons::find(&i.name) {
                path.extend(points.iter().map(|p| [x + p[0] * k, y + p[1] * k]).enumerate().map(|(n, p)| if n == 0 { Seg::Move(p) } else { Seg::Line(p) }));
                if *closed {
                    path.push(Seg::Close);
                }
            }
            vec![Op::Stroke { path, border: Border { width: i.weight.max(0.2) * k, color: i.color, dash: Dash::Solid }, round: true, alpha: 1.0 }]
        }
        Kind::Ink(i) => vec![Op::Stroke { path: ink_path(&i.points, w, h), border: Border { width: i.width, color: i.color, dash: Dash::Solid }, round: true, alpha: 1.0 }],
        Kind::Table(t) => {
            let mut out = Vec::new();
            let mut y = 0.0;
            let heights = t.heights(w, h);
            for (r, height) in heights.iter().enumerate() {
                let fill = if t.header && r == 0 { t.header_fill } else if (r + usize::from(!t.header)) % 2 == 0 { t.band } else { t.fill };
                out.push(Op::Fill { path: shape::round_rect(0.0, y, w, *height, 0.0), fill: Fill::Solid(fill), alpha: 1.0 });
                y += height;
            }
            if t.line_width > 0.0 {
                let border = Border { width: t.line_width, color: t.lines, dash: Dash::Solid };
                let mut path = shape::round_rect(0.0, 0.0, w, y, 0.0);
                let mut at = 0.0;
                for height in &heights[..heights.len().saturating_sub(1)] {
                    at += height;
                    path.extend([Seg::Move([0.0, at]), Seg::Line([w, at])]);
                }
                for c in 1..t.columns.len() {
                    let x = t.column(c).0 * w;
                    path.extend([Seg::Move([x, 0.0]), Seg::Line([x, y])]);
                }
                out.push(Op::Stroke { path, border, round: false, alpha: 1.0 });
            }
            let mut y = 0.0;
            for (r, height) in heights.iter().enumerate() {
                for c in 0..t.columns.len() {
                    let (x, share) = t.column(c);
                    let text = t.cell(r, c);
                    if !text.is_empty() {
                        out.push(Op::Text { text, rect: [x * w, y, share * w, *height] });
                    }
                }
                y += height;
            }
            out
        }
        Kind::Chart(c) => c.ops(w, h),
    }
}

/// Drawing steps of the background of a slide.
pub fn background(slide: &Slide, assets: &Assets, size: P) -> Vec<Op> {
    let whole = shape::round_rect(0.0, 0.0, size[0], size[1], 0.0);
    let mut out = vec![Op::Fill { path: whole.clone(), fill: Fill::Solid([255; 3]), alpha: 1.0 }];
    if slide.fill != Fill::None {
        out.push(Op::Fill { path: whole.clone(), fill: slide.fill, alpha: 1.0 });
    }
    if let Some(asset) = assets.get(&slide.picture) {
        let (w, h) = (asset.size[0] as f32, asset.size[1] as f32);
        let k = (size[0] / w).max(size[1] / h);
        let (w, h) = (w * k, h * k);
        out.push(Op::Picture { asset: slide.picture.clone(), rect: [(size[0] - w) / 2.0, (size[1] - h) / 2.0, w, h], clip: whole, adjust: Adjust::default(), alpha: slide.picture_alpha });
    }
    out
}

/// Ends of a gradient in a box: from, to. For round ones the middle and a point on the edge.
pub fn gradient_ends(b: [f32; 4], angle: f32, radial: bool) -> (P, P) {
    let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    if radial {
        return (c, [c[0] + w.hypot(h) / 2.0, c[1]]);
    }
    let (s, k) = angle.to_radians().sin_cos();
    let r = (w * k.abs() + h * s.abs()) / 2.0;
    ([c[0] - k * r, c[1] - s * r], [c[0] + k * r, c[1] + s * r])
}

pub fn path_bounds(path: &[Seg]) -> [f32; 4] {
    let mut points = Vec::new();
    for s in path {
        match *s {
            Seg::Move(p) | Seg::Line(p) => points.push(p),
            Seg::Curve(a, b, c) => points.extend([a, b, c]),
            Seg::Close => {}
        }
    }
    super::bounds_of(&points)
}

fn float(c: Rgb) -> [f32; 3] {
    c.map(f32::from)
}

fn paint(canvas: &mut Canvas, polys: &Polys, xf: &Xf, fill: &Fill, bounds: [f32; 4], alpha: f32) {
    let Some(mask) = raster::mask(polys, canvas.w, canvas.h) else { return };
    let back = xf.inverse();
    let shade: Box<dyn Fn(usize, usize) -> [f32; 3]> = match *fill {
        Fill::None => return,
        Fill::Solid(c) => {
            let c = float(c);
            Box::new(move |_, _| c)
        }
        Fill::Gradient { from, to, angle, radial } => {
            let (a, b) = gradient_ends(bounds, angle, radial);
            let d = [b[0] - a[0], b[1] - a[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
            let (from, to) = (float(from), float(to));
            Box::new(move |x, y| {
                let p = back.at([x as f32 + 0.5, y as f32 + 0.5]);
                let v = [p[0] - a[0], p[1] - a[1]];
                let t = if radial { ((v[0] * v[0] + v[1] * v[1]) / len).sqrt() } else { (v[0] * d[0] + v[1] * d[1]) / len }.clamp(0.0, 1.0);
                [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * t)
            })
        }
    };
    for r in 0..mask.h {
        for c in 0..mask.w {
            let a = mask.a[r * mask.w + c] * alpha;
            if a > 0.002 {
                canvas.blend(mask.x + c, mask.y + r, shade(mask.x + c, mask.y + r), a);
            }
        }
    }
}

impl Adjust {
    pub fn plain(&self) -> bool {
        *self == Adjust::default()
    }

    /// Corrects a colour, 0 to 255 per part.
    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let grey = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        let warm = [self.warmth * 28.0, self.warmth * 6.0, -self.warmth * 28.0];
        let k = if self.contrast > 0.0 { 1.0 + self.contrast * 1.5 } else { 1.0 + self.contrast * 0.8 };
        [0, 1, 2].map(|i| {
            let v = grey + (c[i] - grey) * (1.0 + self.saturation) + warm[i];
            let v = (v - 128.0) * k + 128.0 + self.brightness * 110.0;
            (v + (235.0 - v) * self.fade * 0.6).clamp(0.0, 255.0)
        })
    }
}

fn picture(canvas: &mut Canvas, assets: &Assets, xf: &Xf, name: &str, rect: [f32; 4], clip: &Path, adjust: &Adjust, alpha: f32) {
    let k = xf.factor();
    let polys = raster::polys(&shape::map(clip, |p| xf.at(p)), 0.4);
    let Some(mask) = raster::mask(&polys, canvas.w, canvas.h) else { return };
    let Some(asset) = assets.get(name) else {
        return paint(canvas, &polys, xf, &Fill::Solid([215, 220, 228]), [0.0; 4], alpha);
    };
    let levels = asset.levels();
    // The smallest copy that still has a pixel for every pixel drawn.
    let need = rect[2] * k;
    let level = levels.iter().rposition(|l| l.width() as f32 >= need).unwrap_or(0);
    let img = &levels[level];
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let raw = img.as_raw();
    let back = xf.inverse();
    let plain = adjust.plain();
    let pixel = |x: i32, y: i32| {
        let i = (y.clamp(0, ih - 1) * iw + x.clamp(0, iw - 1)) as usize * 4;
        [raw[i] as f32, raw[i + 1] as f32, raw[i + 2] as f32, raw[i + 3] as f32]
    };
    for r in 0..mask.h {
        for c in 0..mask.w {
            let cover = mask.a[r * mask.w + c] * alpha;
            if cover <= 0.002 {
                continue;
            }
            let p = back.at([(mask.x + c) as f32 + 0.5, (mask.y + r) as f32 + 0.5]);
            let (u, v) = ((p[0] - rect[0]) / rect[2] * iw as f32 - 0.5, (p[1] - rect[1]) / rect[3] * ih as f32 - 0.5);
            let (x, y) = (u.floor(), v.floor());
            let (fx, fy) = (u - x, v - y);
            let (x, y) = (x as i32, y as i32);
            let (a, b, d, e) = (pixel(x, y), pixel(x + 1, y), pixel(x, y + 1), pixel(x + 1, y + 1));
            let weights = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];
            let q = [a, b, d, e];
            let strength: f32 = (0..4).map(|i| q[i][3] * weights[i]).sum();
            if strength < 0.5 {
                continue;
            }
            // Transparent pixels must not lend their colour to the edge.
            let mut rgb = [0, 1, 2].map(|n| (0..4).map(|i| q[i][n] * q[i][3] * weights[i]).sum::<f32>() / strength);
            if !plain {
                rgb = adjust.apply(rgb);
            }
            canvas.blend(mask.x + c, mask.y + r, rgb, cover * strength / 255.0);
        }
    }
}

/// Outlines of the letters of a text, by run.
pub fn letters(text: &Text, layout: &Layout, top: f32, mut add: impl FnMut(usize, Path)) {
    let glyph = |face: super::text::Face, ch: char, size: f32, x: f32, y: f32| {
        let mut path = Path::new();
        let half = face.advance(ch) * size / 2.0;
        let spot = layout.spot(x + half, y);
        let (sin, cos) = spot.turn.sin_cos();
        let Some(outline) = face.font.outline(face.font.glyph_id(ch)) else { return path };
        let k = size / face.em();
        let lean = if face.skew { SKEW } else { 0.0 };
        let bent = layout.bend.is_some();
        let at = |p: ab_glyph::Point| {
            let q = [(p.x + p.y * lean) * k, -p.y * k];
            if bent { [spot.at[0] + (q[0] - half) * cos - q[1] * sin, spot.at[1] + (q[0] - half) * sin + q[1] * cos] } else { [x + q[0], y + q[1]] }
        };
        let mut last: Option<P> = None;
        for curve in &outline.curves {
            let (start, seg) = match curve {
                OutlineCurve::Line(a, b) => (at(*a), Seg::Line(at(*b))),
                OutlineCurve::Quad(a, b, c) => {
                    let (a, b, c) = (at(*a), at(*b), at(*c));
                    let near = |p: P| [p[0] + (b[0] - p[0]) * 2.0 / 3.0, p[1] + (b[1] - p[1]) * 2.0 / 3.0];
                    (a, Seg::Curve(near(a), near(c), c))
                }
                OutlineCurve::Cubic(a, b, c, d) => (at(*a), Seg::Curve(at(*b), at(*c), at(*d))),
            };
            if last.is_none_or(|l| (l[0] - start[0]).abs() + (l[1] - start[1]).abs() > 1e-3 * size) {
                if last.is_some() {
                    path.push(Seg::Close);
                }
                path.push(Seg::Move(start));
            }
            last = Some(match seg {
                Seg::Line(p) | Seg::Curve(_, _, p) => p,
                _ => start,
            });
            path.push(seg);
        }
        if last.is_some() {
            path.push(Seg::Close);
        }
        path
    };
    for line in &layout.lines {
        if let Some((marker, x, run)) = &line.marker {
            let style = &text.runs[*run].style;
            let face = super::text::face(style);
            let mut x = *x;
            for ch in marker.chars() {
                add(*run, glyph(face, ch, style.size, x, top + line.base));
                x += face.advance(ch) * style.size;
            }
        }
        for g in line.glyphs.iter().filter(|g| !g.ch.is_whitespace()) {
            add(g.run, glyph(g.face, g.ch, text.runs[g.run].style.size, g.x, top + line.base));
        }
    }
}

/// Boxes behind and lines under or through the text: (box, run or none for the highlight).
pub fn text_boxes(text: &Text, layout: &Layout, top: f32) -> Vec<([f32; 4], Option<usize>)> {
    let mut out = Vec::new();
    if layout.bend.is_some() {
        return out;
    }
    if let Effect::Highlight(_) = text.effect {
        for l in layout.lines.iter().filter(|l| l.width > 0.0) {
            let pad = text.runs[l.glyphs[0].run].style.size * 0.18;
            out.push(([l.x - pad, top + l.top, l.width + 2.0 * pad, l.height], None));
        }
    }
    for l in &layout.lines {
        let mut i = 0;
        let solid = l.glyphs.iter().rposition(|g| g.ch != ' ').map(|i| i + 1).unwrap_or(0);
        while i < solid {
            let run = l.glyphs[i].run;
            let end = l.glyphs[i..solid].iter().position(|g| g.run != run).map(|n| i + n).unwrap_or(solid);
            let style = &text.runs[run].style;
            let (x, to) = (l.glyphs[i].x, l.glyphs[end - 1].x + l.glyphs[end - 1].advance);
            let t = style.size * if style.bold { 0.085 } else { 0.06 };
            for (on, y) in [(style.underline, 0.13), (style.strike, -0.28)] {
                if on {
                    out.push(([x, top + l.base + style.size * y - t / 2.0, to - x, t], Some(run)));
                }
            }
            i = end;
        }
    }
    out
}

fn draw(canvas: &mut Canvas, assets: &Assets, op: &Op, xf: &Xf) {
    let k = xf.factor();
    match op {
        Op::Fill { path, fill, alpha } => paint(canvas, &raster::polys(&shape::map(path, |p| xf.at(p)), 0.4), xf, fill, path_bounds(path), *alpha),
        Op::Stroke { path, border, round, alpha } => {
            let mut lines = shape::flatten(&shape::map(path, |p| xf.at(p)), 0.4);
            let w = border.width * k;
            let (on, off) = dash_lengths(border);
            if border.dash != Dash::Solid {
                lines = raster::dashes(&lines, on * k, off * k);
            }
            paint(canvas, &raster::stroke(&lines, w.max(0.4), *round || border.dash == Dash::Dotted), xf, &Fill::Solid(border.color), [0.0; 4], *alpha);
        }
        Op::Picture { asset, rect, clip, adjust, alpha } => picture(canvas, assets, xf, asset, *rect, clip, adjust, *alpha),
        Op::Text { text, rect } => {
            let layout = text.layout(rect[2]);
            let top = text.top(&layout, rect[3]);
            let xf = &xf.after(&Xf([1.0, 0.0, 0.0, 1.0, rect[0], rect[1]]));
            let boxes = text_boxes(text, &layout, top);
            let fill = |canvas: &mut Canvas, path: &Path, color: Rgb| paint(canvas, &raster::polys(&shape::map(path, |p| xf.at(p)), 0.3), xf, &Fill::Solid(color), [0.0; 4], 1.0);
            if let Effect::Highlight(c) = text.effect {
                for (b, _) in boxes.iter().filter(|b| b.1.is_none()) {
                    fill(canvas, &shape::round_rect(b[0], b[1], b[2], b[3], b[3] * 0.12), c);
                }
            }
            let passes = text.effect.passes(text.curve != 0.0);
            if let [pass] = passes[..]
                && pass.line.is_none()
            {
                letters(text, &layout, top, |run, path| fill(canvas, &path, text.runs[run].style.color));
            } else {
                // Whole runs at once, so that see-through letters do not darken each other.
                let mut runs = vec![Path::new(); text.runs.len()];
                letters(text, &layout, top, |run, path| runs[run].extend(path));
                for pass in passes {
                    for (run, path) in text.runs.iter().zip(&runs).filter(|r| !r.1.is_empty()) {
                        let size = run.style.size;
                        let moved = shape::map(path, |p| xf.at([p[0] + pass.shift[0] * size, p[1] + pass.shift[1] * size]));
                        let polys = match pass.line {
                            Some(w) => raster::stroke(&shape::flatten(&moved, 0.3), (size * w * k).max(0.7), true),
                            None => raster::polys(&moved, 0.3),
                        };
                        paint(canvas, &polys, xf, &Fill::Solid(pass.color.unwrap_or(run.style.color)), [0.0; 4], pass.alpha);
                    }
                }
            }
            for (b, run) in &boxes {
                if let Some(run) = run {
                    fill(canvas, &shape::round_rect(b[0], b[1], b[2], b[3], 0.0), text.runs[*run].style.color);
                }
            }
        }
    }
}

/// Drawn length and gap of a dashed border.
pub fn dash_lengths(b: &Border) -> (f32, f32) {
    match b.dash {
        Dash::Dotted => (0.05, b.width * 2.0),
        _ => (b.width * 3.0, b.width * 2.2),
    }
}

/// A drawn layer and where its corner belongs.
pub struct Layer {
    pub canvas: Canvas,
    pub x: i32,
    pub y: i32,
}

/// Box around everything that is drawn for a layer, in its own coordinates.
fn extent(item: &Item, ops: &[Op]) -> [f32; 4] {
    let mut b = [0.0, 0.0, item.w, item.h];
    let mut add = |c: [f32; 4], m: f32| b = [b[0].min(c[0] - m), b[1].min(c[1] - m), b[2].max(c[2] + m), b[3].max(c[3] + m)];
    for op in ops {
        match op {
            Op::Fill { path, .. } => add(path_bounds(path), 0.0),
            Op::Stroke { path, border, .. } => add(path_bounds(path), border.width * 1.5),
            Op::Picture { clip, .. } => add(path_bounds(clip), 0.0),
            Op::Text { text, rect } => {
                let layout = text.layout(rect[2]);
                let top = rect[1] + text.top(&layout, rect[3]);
                let size = text.runs.iter().map(|r| r.style.size).fold(0.0, f32::max);
                let right = layout.lines.iter().map(|l| l.x + l.width).fold(rect[2], f32::max);
                let left = layout.lines.iter().map(|l| l.x).fold(0.0, f32::min);
                add([rect[0] + left, top, rect[0] + right, top + layout.height], size * if layout.bend.is_some() { 1.0 } else { 0.35 });
            }
        }
    }
    b
}

/// Draws one layer. `turn` is what still will be turned afterwards, so that shadows fall the same way for every layer.
pub fn layer(item: &Item, assets: &Assets, xf: &Xf, turn: f32, only_shadow: bool, limit: Option<[f32; 4]>) -> Option<Layer> {
    let ops = ops(item);
    let e = extent(item, &ops);
    let k = xf.factor();
    let corners = [[e[0], e[1]], [e[2], e[1]], [e[2], e[3]], [e[0], e[3]]].map(|p| xf.at(p));
    let mut b = super::bounds_of(&corners);
    let shadow = item.shadow.filter(|s| s.alpha > 0.0);
    let (sin, cos) = (-turn.to_radians()).sin_cos();
    let offset = shadow.map(|s| [(s.x * cos - s.y * sin) * k, (s.x * sin + s.y * cos) * k]).unwrap_or_default();
    if let Some(s) = shadow {
        let m = s.blur * k * 1.6 + 1.0;
        b = [b[0].min(b[0] + offset[0] - m), b[1].min(b[1] + offset[1] - m), b[2].max(b[2] + offset[0] + m), b[3].max(b[3] + offset[1] + m)];
    }
    if let Some(l) = limit {
        b = [b[0].max(l[0]), b[1].max(l[1]), b[2].min(l[2]), b[3].min(l[3])];
    }
    let (x, y) = (b[0].floor() - 1.0, b[1].floor() - 1.0);
    let (w, h) = (b[2].ceil() + 1.0 - x, b[3].ceil() + 1.0 - y);
    if w < 1.0 || h < 1.0 || w * h > 1.2e8 {
        return None;
    }
    let mut canvas = Canvas::new(w as usize, h as usize);
    let own = xf.moved(-x, -y);
    let flipped = flip(item).map(|f| own.after(&f)).unwrap_or(own);
    for op in &ops {
        draw(&mut canvas, assets, op, if matches!(op, Op::Text { .. }) { &own } else { &flipped });
    }
    if let Some(s) = shadow {
        let mut a: Vec<f32> = canvas.px.iter().map(|p| p[3] as f32 / 255.0).collect();
        raster::blur(&mut a, canvas.w, canvas.h, s.blur * k);
        let mut under = Canvas::new(canvas.w, canvas.h);
        let (ox, oy) = (offset[0].round() as i32, offset[1].round() as i32);
        for y in 0..canvas.h as i32 {
            for x in 0..canvas.w as i32 {
                let (fx, fy) = (x - ox, y - oy);
                if fx >= 0 && fy >= 0 && fx < canvas.w as i32 && fy < canvas.h as i32 {
                    under.blend(x as usize, y as usize, float(s.color), a[(fy * canvas.w as i32 + fx) as usize] * s.alpha);
                }
            }
        }
        if !only_shadow {
            under.over(&canvas, 0, 0, 1.0);
        }
        canvas = under;
    }
    Some(Layer { canvas, x: x as i32, y: y as i32 })
}

/// Draws a whole slide.
pub fn slide(slide: &Slide, assets: &Assets, size: P, scale: f32, transparent: bool) -> Canvas {
    let mut canvas = Canvas::new((size[0] * scale).round().max(1.0) as usize, (size[1] * scale).round().max(1.0) as usize);
    let xf = Xf::scale(scale);
    if !transparent {
        for op in background(slide, assets, size) {
            draw(&mut canvas, assets, &op, &xf);
        }
    }
    let limit = Some([0.0, 0.0, canvas.w as f32, canvas.h as f32]);
    for item in slide.items.iter().filter(|i| !i.hidden) {
        if let Some(l) = layer(item, assets, &xf.after(&Xf::of(item)), 0.0, false, limit) {
            canvas.over(&l.canvas, l.x, l.y, item.opacity);
        }
    }
    canvas
}

/// The background alone.
pub fn backdrop(slide: &Slide, assets: &Assets, size: P, scale: f32) -> Canvas {
    self::slide(&Slide { items: Vec::new(), ..slide.clone() }, assets, size, scale, false)
}
