//! Draws paths into pictures, with smooth edges.

use super::P;
use super::shape::{Seg, flatten};

/// A picture with premultiplied colours.
#[derive(Clone, Default)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![[0; 4]; w * h] }
    }

    /// Puts a colour with a strength over a pixel.
    pub fn blend(&mut self, x: usize, y: usize, rgb: [f32; 3], a: f32) {
        if a <= 0.002 {
            return;
        }
        let px = &mut self.px[y * self.w + x];
        let k = 1.0 - a;
        for i in 0..3 {
            px[i] = (rgb[i] * a + px[i] as f32 * k + 0.5) as u8;
        }
        px[3] = (255.0 * a + px[3] as f32 * k + 0.5).min(255.0) as u8;
    }

    /// Lays another picture over this one.
    pub fn over(&mut self, top: &Canvas, x: i32, y: i32, opacity: f32) {
        for ty in 0..top.h {
            let cy = y + ty as i32;
            if cy < 0 || cy >= self.h as i32 {
                continue;
            }
            for tx in 0..top.w {
                let cx = x + tx as i32;
                let s = top.px[ty * top.w + tx];
                if cx < 0 || cx >= self.w as i32 || s[3] == 0 {
                    continue;
                }
                let px = &mut self.px[cy as usize * self.w + cx as usize];
                let k = 1.0 - s[3] as f32 / 255.0 * opacity;
                for i in 0..4 {
                    px[i] = (s[i] as f32 * opacity + px[i] as f32 * k + 0.5).min(255.0) as u8;
                }
            }
        }
    }

    pub fn into_image(self) -> image::RgbaImage {
        let (w, h) = (self.w as u32, self.h as u32);
        let raw = self
            .px
            .into_iter()
            .flat_map(|p| if p[3] == 0 || p[3] == 255 { p } else { [0, 1, 2, 3].map(|i| if i == 3 { p[3] } else { (p[i] as u32 * 255 / p[3] as u32).min(255) as u8 }) })
            .collect();
        image::RgbaImage::from_raw(w, h, raw).expect("size matches")
    }
}

/// How much of each pixel a path covers, for the part of the picture it touches.
pub struct Mask {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub a: Vec<f32>,
}

pub type Polys = Vec<Vec<P>>;

pub fn mask(polys: &Polys, width: usize, height: usize) -> Option<Mask> {
    let b = polys.iter().flatten().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
    if !(b[0] < width as f32 && b[1] < height as f32 && b[2] > 0.0 && b[3] > 0.0) {
        return None;
    }
    let (x, y) = (b[0].max(0.0).floor() as usize, b[1].max(0.0).floor() as usize);
    let (w, h) = ((b[2].ceil() as usize).min(width) - x, (b[3].ceil() as usize).min(height) - y);
    if w == 0 || h == 0 {
        return None;
    }
    let row = w + 2;
    let mut acc = vec![0f32; row * h];
    for poly in polys {
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            edge(&mut acc, row, w as f32, h as f32, [p[0] - x as f32, p[1] - y as f32], [q[0] - x as f32, q[1] - y as f32]);
        }
    }
    let mut a = vec![0f32; w * h];
    for r in 0..h {
        let mut sum = 0.0;
        for c in 0..w {
            sum += acc[r * row + c];
            a[r * w + c] = sum.abs().min(1.0);
        }
    }
    Some(Mask { x, y, w, h, a })
}

/// Adds the signed area to the right of an edge.
fn edge(acc: &mut [f32], row: usize, w: f32, h: f32, p: P, q: P) {
    if p[1] == q[1] {
        return;
    }
    let (dir, p, q) = if p[1] < q[1] { (1.0, p, q) } else { (-1.0, q, p) };
    let slope = (q[0] - p[0]) / (q[1] - p[1]);
    let (y0, y1) = (p[1].max(0.0), q[1].min(h));
    if y0 >= y1 {
        return;
    }
    let mut x = p[0] + (y0 - p[1]) * slope;
    for y in y0 as usize..(y1.ceil() as usize).min(h as usize) {
        let line = y * row;
        let dy = (y as f32 + 1.0).min(y1) - (y as f32).max(y0);
        let next = x + slope * dy;
        let d = dy * dir;
        let (x0, x1) = if x < next { (x, next) } else { (next, x) };
        let (x0, x1) = (x0.clamp(0.0, w), x1.clamp(0.0, w));
        x = next;
        let floor = x0.floor();
        let i0 = floor as usize;
        let ceil = x1.ceil();
        let i1 = ceil as usize;
        if i1 <= i0 + 1 {
            let mid = 0.5 * (x0 + x1) - floor;
            acc[line + i0] += d - d * mid;
            acc[line + i0 + 1] += d * mid;
        } else {
            let s = 1.0 / (x1 - x0);
            let f0 = x0 - floor;
            let a0 = 0.5 * s * (1.0 - f0) * (1.0 - f0);
            let f1 = x1 - ceil + 1.0;
            let am = 0.5 * s * f1 * f1;
            acc[line + i0] += d * a0;
            if i1 == i0 + 2 {
                acc[line + i0 + 1] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - f0);
                acc[line + i0 + 1] += d * (a1 - a0);
                for i in i0 + 2..i1 - 1 {
                    acc[line + i] += d * s;
                }
                let a2 = a1 + (i1 - i0 - 3) as f32 * s;
                acc[line + i1 - 1] += d * (1.0 - a2 - am);
            }
            acc[line + i1] += d * am;
        }
    }
}

/// Splits lines into dashes. `pattern` is drawn length and gap.
pub fn dashes(lines: &[(Vec<P>, bool)], on: f32, off: f32) -> Vec<(Vec<P>, bool)> {
    let mut out = Vec::new();
    for (points, closed) in lines {
        let mut points = points.clone();
        if *closed {
            points.push(points[0]);
        }
        let (mut drawing, mut left) = (true, on);
        let mut piece = vec![points[0]];
        for w in points.windows(2) {
            let (mut a, b) = (w[0], w[1]);
            loop {
                let d = (b[0] - a[0]).hypot(b[1] - a[1]);
                if d < left {
                    left -= d;
                    if drawing {
                        piece.push(b);
                    }
                    break;
                }
                let t = left / d.max(1e-6);
                a = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                if drawing {
                    piece.push(a);
                    out.push((std::mem::take(&mut piece), false));
                }
                drawing = !drawing;
                left = if drawing { on } else { off }.max(0.05);
                piece = vec![a];
            }
        }
        if drawing && piece.len() > 1 {
            out.push((piece, false));
        }
    }
    out
}

/// Outlines of a drawn line: pieces that overlap and all turn the same way.
pub fn stroke(lines: &[(Vec<P>, bool)], width: f32, round: bool) -> Polys {
    let r = width / 2.0;
    let mut out = Polys::new();
    let mut push = |mut poly: Vec<P>| {
        let area: f32 = (0..poly.len()).map(|i| (poly[i], poly[(i + 1) % poly.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        if area < 0.0 {
            poly.reverse();
        }
        out.push(poly);
    };
    let disc = |c: P| -> Vec<P> {
        let n = (r.sqrt() * 7.0).clamp(8.0, 48.0) as usize;
        (0..n).map(|i| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos()).map(|(s, k)| [c[0] + r * k, c[1] + r * s]).collect()
    };
    for (points, closed) in lines {
        let mut p: Vec<P> = Vec::with_capacity(points.len());
        for q in points {
            if p.last().is_none_or(|l: &P| (l[0] - q[0]).hypot(l[1] - q[1]) > 0.01) {
                p.push(*q);
            }
        }
        if *closed && p.len() > 2 && (p[0][0] - p[p.len() - 1][0]).hypot(p[0][1] - p[p.len() - 1][1]) < 0.01 {
            p.pop();
        }
        if p.len() < 2 {
            if round && !p.is_empty() {
                push(disc(p[0]));
            }
            continue;
        }
        let n = p.len();
        let sides = if *closed { n } else { n - 1 };
        let normal: Vec<P> = (0..sides)
            .map(|i| {
                let (a, b) = (p[i], p[(i + 1) % n]);
                let d = (b[0] - a[0]).hypot(b[1] - a[1]);
                [-(b[1] - a[1]) / d * r, (b[0] - a[0]) / d * r]
            })
            .collect();
        for i in 0..sides {
            let (a, b, m) = (p[i], p[(i + 1) % n], normal[i]);
            push(vec![[a[0] + m[0], a[1] + m[1]], [b[0] + m[0], b[1] + m[1]], [b[0] - m[0], b[1] - m[1]], [a[0] - m[0], a[1] - m[1]]]);
        }
        let joints = if *closed { 0..n } else { 1..n - 1 };
        for i in joints {
            let (m0, m1) = (normal[(i + sides - 1) % sides], normal[i % sides]);
            let turn = m0[0] * m1[1] - m0[1] * m1[0];
            let cos = (m0[0] * m1[0] + m0[1] * m1[1]) / (r * r);
            if turn.abs() < 1e-4 * r * r && cos > 0.0 {
                continue;
            }
            if round && cos < 0.96 {
                push(disc(p[i]));
                continue;
            }
            let s = if turn > 0.0 { -1.0 } else { 1.0 };
            let (a, b) = ([m0[0] * s, m0[1] * s], [m1[0] * s, m1[1] * s]);
            let mut wedge = vec![p[i], [p[i][0] + a[0], p[i][1] + a[1]]];
            // Pointed corner unless it would stick out too far.
            if cos > -0.8 {
                let k = 1.0 / (1.0 + cos);
                wedge.push([p[i][0] + (a[0] + b[0]) * k, p[i][1] + (a[1] + b[1]) * k]);
            }
            wedge.push([p[i][0] + b[0], p[i][1] + b[1]]);
            push(wedge);
        }
        if round && !closed {
            push(disc(p[0]));
            push(disc(p[n - 1]));
        }
    }
    out
}

pub fn polys(path: &[Seg], tolerance: f32) -> Polys {
    flatten(path, tolerance).into_iter().map(|(p, _)| p).filter(|p| p.len() > 2).collect()
}

/// Softens a mask: three quick averages come close to a Gaussian blur.
pub fn blur(a: &mut Vec<f32>, w: usize, h: usize, radius: f32) {
    let r = (radius / 2.0).round() as usize;
    if r == 0 {
        return;
    }
    let mut b = vec![0f32; a.len()];
    let k = 1.0 / (2 * r + 1) as f32;
    for _ in 0..3 {
        for (lines, len, step, next) in [(h, w, 1, w), (w, h, w, 1)] {
            for l in 0..lines {
                let base = l * next;
                let at = |i: usize| base + i * step;
                let mut sum: f32 = (0..=r.min(len - 1)).map(|i| a[at(i)]).sum();
                for i in 0..len {
                    b[at(i)] = sum * k;
                    if i + r + 1 < len {
                        sum += a[at(i + r + 1)];
                    }
                    if i >= r {
                        sum -= a[at(i - r)];
                    }
                }
            }
            std::mem::swap(a, &mut b);
        }
    }
}
