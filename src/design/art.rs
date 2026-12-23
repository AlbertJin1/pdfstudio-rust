//! Pictures the program paints itself: landscapes, textures and small 3D scenes in the colours of a design.
//! They fill the frames of templates until people put in photos of their own.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use image::RgbImage;

use super::{Asset, Design, Kind, Look, Rgb};

type V3 = [f32; 3];
pub type Colors = [Rgb; 4];

macro_rules! arts {
    ($($name:ident $label:literal $group:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Art { $($name,)* }
        impl Art {
            pub const ALL: &'static [Art] = &[$(Art::$name,)*];
            /// Name and the group it is listed in.
            pub fn about(self) -> (&'static str, &'static str) {
                match self { $(Art::$name => ($label, $group),)* }
            }
        }
    };
}

arts! {
    Dunes "Dunes" "Scenery",
    Mountains "Mountains" "Scenery",
    Sea "Sea" "Scenery",
    City "City at night" "Scenery",
    Leaves "Leaves" "Scenery",
    Aurora "Aurora" "Textures",
    Silk "Silk" "Textures",
    Marble "Marble" "Textures",
    Bokeh "Lights" "Textures",
    Paper "Cut paper" "Textures",
    Contours "Contour lines" "Textures",
    Bauhaus "Shapes" "Textures",
    Terrazzo "Terrazzo" "Textures",
    Podium "Podium" "3D scenes",
    Spheres "Spheres" "3D scenes",
    Rings "Rings" "3D scenes",
    Blocks "Blocks" "3D scenes",
    Stairs "Stairs" "3D scenes",
    Bottle "Cosmetics" "3D scenes",
    Cup "Coffee" "3D scenes",
    Burger "Burger" "3D scenes",
    Groceries "Groceries" "3D scenes",
    Gifts "Gifts" "3D scenes",
    Balloons "Balloons" "3D scenes",
    Cake "Cake" "3D scenes",
    House "House" "3D scenes",
    Phone "Phone" "3D scenes",
    Dumbbell "Dumbbell" "3D scenes",
    Ana "Portrait 1" "People",
    Ben "Portrait 2" "People",
    Cora "Portrait 3" "People",
    Dan "Portrait 4" "People",
    Eva "Portrait 5" "People",
    Finn "Portrait 6" "People",
}

// -------------------------------------------------------------------------------------------------------
// Names, sizes and files

/// Pictures of templates start with this; a dropped photo takes their place as if the frame were empty.
pub const SAMPLE: &str = "sample-";
/// The same pictures when somebody chose them on purpose.
pub const CHOSEN: &str = "art-";

/// Percent of the full size, so that small previews are ready quickly.
static DETAIL: AtomicU32 = AtomicU32::new(if cfg!(test) { 12 } else { 100 });
thread_local!(static QUICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Runs something that only needs small pictures.
pub fn quickly<R>(f: impl FnOnce() -> R) -> R {
    let before = QUICK.replace(true);
    let out = f();
    QUICK.set(before);
    out
}

/// For tests that look at the result.
#[cfg(test)]
pub fn set_detail(percent: u32) {
    DETAIL.store(percent, Ordering::Relaxed);
}

/// Colours a picture is painted in: background, surface, accent, second accent.
pub fn colors(look: &Look) -> Colors {
    [look.colors[0], look.colors[1], look.colors[4], look.colors[5]]
}

/// Name of a picture in a file; it says everything that is needed to paint it again.
fn key(start: &str, art: Art, c: &Colors, w: u32, h: u32) -> String {
    let hex: String = c.iter().map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])).collect();
    format!("{start}{art:?}-{hex}-{w}x{h}.jpg")
}

fn parse(name: &str) -> Option<(&'static str, Art, Colors, u32, u32)> {
    let (start, rest) = [SAMPLE, CHOSEN].into_iter().find_map(|s| name.strip_prefix(s).map(|r| (s, r)))?;
    let mut parts = rest.strip_suffix(".jpg")?.split('-');
    let (art, hex, size) = (parts.next()?, parts.next()?, parts.next()?);
    let art = Art::ALL.iter().copied().find(|a| format!("{a:?}") == art)?;
    let byte = |i: usize| hex.get(i * 2..i * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
    let mut colors = [[0; 3]; 4];
    for (i, c) in colors.iter_mut().enumerate() {
        *c = [byte(i * 3)?, byte(i * 3 + 1)?, byte(i * 3 + 2)?];
    }
    let (w, h) = size.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    // Files come from anywhere, and no picture is ever this large.
    ((1..=3000).contains(&w) && (1..=3000).contains(&h)).then_some((start, art, colors, w, h))
}

pub fn is_sample(name: &str) -> bool {
    name.starts_with(SAMPLE)
}

fn fitted(art: Art, w: f32, h: f32, longest: f32) -> (u32, u32) {
    let longest = if art.about().1 == "3D scenes" { longest * 0.8 } else { longest };
    let k = longest / w.max(h).max(1.0);
    (((w * k).round() as u32).max(8), ((h * k).round() as u32).max(8))
}

fn painted(art: Art, c: &Colors, w: u32, h: u32) -> Asset {
    let img = paint(art, c, w, h);
    let mut bytes = Vec::new();
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 91).encode_image(&img);
    Asset { bytes, size: [w, h], levels: OnceLock::new() }
}

/// Paints a picture for a frame of a size and returns it with its name.
pub fn asset(start: &str, art: Art, c: &Colors, w: f32, h: f32) -> (String, Asset) {
    let (w, h) = fitted(art, w, h, 1400.0 * if QUICK.get() { 0.26 } else { DETAIL.load(Ordering::Relaxed) as f32 / 100.0 });
    (key(start, art, c, w, h), painted(art, c, w, h))
}

/// Name of the same picture in its full size.
pub fn full(name: &str) -> Option<String> {
    let (start, art, c, w, h) = parse(name)?;
    let (w, h) = fitted(art, w as f32, h as f32, 1400.0);
    Some(key(start, art, &c, w, h))
}

/// Paints the picture a name stands for.
pub fn repaint(name: &str) -> Option<Asset> {
    let (_, art, c, w, h) = parse(name)?;
    Some(painted(art, &c, w, h))
}

/// Paints the pictures that are used but not there, several at a time.
pub fn fill_missing(design: &mut Design) {
    let missing: Vec<String> = design.used().into_iter().filter(|n| !design.assets.contains_key(*n) && parse(n).is_some()).map(String::from).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..missing.len().min(4) {
            s.spawn(|| {
                while let Some(name) = missing.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let (Some(a), Ok(mut done)) = (repaint(name), done.lock()) {
                        done.push((name.clone(), std::sync::Arc::new(a)));
                    }
                }
            });
        }
    });
    design.assets.extend(done.into_inner().unwrap_or_default());
}

/// Gives the painted pictures of a design their names in new colours. Returns the old and new names; the new pictures
/// are not there yet.
pub fn rename(design: &mut Design, old: &Look, new: &Look) -> Vec<(String, String)> {
    let mut renamed = std::collections::HashMap::new();
    for name in design.used().into_iter().map(String::from).collect::<Vec<_>>() {
        let Some((start, art, mut c, w, h)) = parse(&name) else { continue };
        let before = c;
        for x in &mut c {
            if let Some(i) = old.colors.iter().position(|o| o == x) {
                *x = new.colors[i];
            }
        }
        if c != before {
            renamed.insert(name, key(start, art, &c, w, h));
        }
    }
    let swap = |name: &mut String| {
        if let Some(to) = renamed.get(name) {
            *name = to.clone();
        }
    };
    design.uploads.iter_mut().for_each(swap);
    for s in &mut design.slides {
        swap(&mut s.picture);
        rename_items(&mut s.items, &swap);
    }
    renamed.into_iter().collect()
}

fn rename_items(items: &mut [super::Item], swap: &impl Fn(&mut String)) {
    items.iter_mut().for_each(|i| {
        if let Kind::Picture(p) = &mut i.kind {
            swap(&mut p.asset);
        }
    });
}

/// Gives sketches made with `quickly` the names of the full pictures. Until those are painted, the sketches take
/// their place. Returns the names that are to be painted.
pub fn promote(slides: &mut [super::Slide], assets: &mut super::Assets) -> Vec<String> {
    let mut names = std::collections::HashMap::new();
    for (name, asset) in std::mem::take(assets) {
        match full(&name) {
            Some(to) if to != name => {
                assets.insert(to.clone(), asset);
                names.insert(name, to);
            }
            _ => _ = assets.insert(name, asset),
        }
    }
    let swap = |name: &mut String| {
        if let Some(to) = names.get(name) {
            *name = to.clone();
        }
    };
    for s in slides {
        swap(&mut s.picture);
        rename_items(&mut s.items, &swap);
    }
    names.into_values().collect()
}

// -------------------------------------------------------------------------------------------------------
// Small helpers

fn mix(a: V3, b: V3, t: f32) -> V3 {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn mul(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}
fn add(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|i| a[i] + b[i])
}
fn sub(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|i| a[i] - b[i])
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: V3) -> V3 {
    mul(a, 1.0 / len(a).max(1e-6))
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn lum(c: V3) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// A number from 0 to 1 that looks random.
fn hash(x: f32, y: f32) -> f32 {
    let mut n = (x as i32 as u32).wrapping_mul(374_761_393).wrapping_add((y as i32 as u32).wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (u, v) = (u * u * u * (u * (u * 6.0 - 15.0) + 10.0), v * v * v * (v * (v * 6.0 - 15.0) + 10.0));
    let (a, b, c, d) = (hash(i, j), hash(i + 1.0, j), hash(i, j + 1.0), hash(i + 1.0, j + 1.0));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

fn fbm(mut x: f32, mut y: f32, octaves: usize) -> f32 {
    let (mut out, mut k) = (0.0, 0.5);
    for _ in 0..octaves {
        out += k * noise(x, y);
        (x, y) = (x * 1.62 + y * 1.18 + 5.2, y * 1.62 - x * 1.18 + 1.3);
        k *= 0.5;
    }
    out
}

struct Tones {
    bg: V3,
    surface: V3,
    accent: V3,
    second: V3,
    dark: bool,
}

/// Runs a painter for every point in parallel; edges get four samples more.
fn paint(art: Art, c: &Colors, w: u32, h: u32) -> RgbImage {
    let f = |c: Rgb| c.map(|v| v as f32 / 255.0);
    let t = Tones { bg: f(c[0]), surface: f(c[1]), accent: f(c[2]), second: f(c[3]), dark: lum(f(c[0])) < 0.45 };
    let shade = painter(art, &t, w as f32 / h as f32);
    let (wide, high) = (w as usize, h as usize);
    let mut px = vec![[0f32; 3]; wide * high];
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 12);
    let band = high.div_ceil(workers * 4).max(1);
    let k = 1.0 / h as f32;
    let shade = &shade;
    let run = |px: &mut [V3], f: &(dyn Fn(usize, usize) -> Option<V3> + Sync)| {
        let queue = std::sync::Mutex::new(px.chunks_mut(band * wide).enumerate());
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| {
                    loop {
                        let Some((n, rows)) = queue.lock().ok().and_then(|mut q| q.next()) else { break };
                        for (i, p) in rows.iter_mut().enumerate() {
                            if let Some(c) = f(i % wide, n * band + i / wide) {
                                *p = c;
                            }
                        }
                    }
                });
            }
        });
    };
    run(&mut px, &|x, y| Some(shade((x as f32 + 0.5) * k, (y as f32 + 0.5) * k)));
    let first = px.clone();
    run(&mut px, &|x, y| {
        let here = first[y * wide + x];
        let far = |a: V3| (0..3).any(|i| (a[i] - here[i]).abs() > 0.045);
        let edge = (x > 0 && far(first[y * wide + x - 1])) || (x + 1 < wide && far(first[y * wide + x + 1])) || (y > 0 && far(first[(y - 1) * wide + x])) || (y + 1 < high && far(first[(y + 1) * wide + x]));
        edge.then(|| {
            let sum = [[0.2, 0.35], [0.65, 0.2], [0.35, 0.8], [0.8, 0.65]].into_iter().fold(here, |s, o| add(s, shade((x as f32 + o[0]) * k, (y as f32 + o[1]) * k)));
            mul(sum, 0.2)
        })
    });
    RgbImage::from_fn(w, h, |x, y| {
        // A trace of grain keeps soft gradients free of steps.
        let grain = (hash(x as f32 + 17.0, y as f32 + 91.0) - 0.5) * 0.012;
        image::Rgb(px[y as usize * wide + x as usize].map(|v| ((v + grain).clamp(0.0, 1.0) * 255.0).round() as u8))
    })
}

type Painter = Box<dyn Fn(f32, f32) -> V3 + Sync>;

/// `x` runs from 0 to the proportion of the picture, `y` from 0 at the top to 1.
fn painter(art: Art, t: &Tones, a: f32) -> Painter {
    let (bg, surface, accent, second, dark) = (t.bg, t.surface, t.accent, t.second, t.dark);
    let white = [1.0; 3];
    let black = [0.02, 0.02, 0.04];
    match art {
        Art::Dunes => Box::new(move |x, y| {
            let top = mix(mix(bg, second, 0.45), white, if dark { 0.0 } else { 0.25 });
            let low = mix(mix(accent, second, 0.35), white, 0.45);
            let mut c = mix(top, low, smooth(0.0, 0.52, y));
            let (sx, sy) = (a * 0.68, 0.27);
            let d = (x - sx).hypot(y - sy);
            c = mix(c, white, 0.55 * (-d * 5.0).exp());
            c = mix(c, mix(white, second, 0.12), 1.0 - smooth(0.088, 0.09, d));
            for i in 0..6 {
                let n = i as f32;
                let f = 1.5 + n * 0.32;
                let ridge = |x: f32| 0.43 + n * 0.085 + (0.055 + n * 0.012) * (x * f + n * 2.3).sin() + 0.03 * (x * f * 2.1 + n * 4.1).sin() + 0.012 * noise(x * 3.0 + n * 9.0, n);
                let r = ridge(x);
                if y > r {
                    let slope = (ridge(x + 0.01) - r) / 0.01;
                    let depth = n / 5.0;
                    let base = mix(mix(accent, low, 0.62 - depth * 0.5), mul(accent, 0.42), (depth * 0.75).max(0.0));
                    let down = ((y - r) / 0.3).min(1.0);
                    let ripple = ((y - r) * 260.0 * (1.0 + depth) + 9.0 * fbm(x * 5.0, y * 9.0, 3)).sin() * 0.012 * (1.0 - down);
                    let light = 1.0 + slope * 0.75 + ripple - down * 0.1;
                    c = mix(mul(base, light.clamp(0.4, 1.6)), low, 0.18 * (1.0 - depth) * down);
                }
            }
            c
        }),
        Art::Mountains => Box::new(move |x, y| {
            let sky = mix(mix(bg, accent, if dark { 0.35 } else { 0.5 }), if dark { black } else { white }, 0.2);
            let glow = mix(second, white, 0.55);
            let mut c = mix(sky, glow, smooth(0.0, 0.62, y));
            let d = (x - a * 0.3).hypot(y - 0.3);
            c = mix(c, white, 0.5 * (-d * 6.0).exp() + (1.0 - smooth(0.05, 0.052, d)));
            for i in 0..5 {
                let n = i as f32;
                let r = 0.4 + n * 0.115 - (0.32 - n * 0.03) * (fbm(x * (1.3 + n * 0.35) + n * 7.7, n * 3.1, 6) - 0.42);
                if y > r {
                    let depth = n / 4.0;
                    let far = mix(glow, accent, 0.35);
                    let near = mix(mul(accent, 0.28), black, 0.35);
                    let face = fbm(x * 9.0 + (y - r) * 14.0, (y - r) * 22.0 + n * 5.0, 4) - 0.45;
                    let base = mix(far, near, depth.powf(0.8));
                    let snow = if i < 3 { smooth(0.05, 0.0, y - r - 0.035 * face.abs() * 4.0) * (0.55 - depth * 0.5) } else { 0.0 };
                    let lit = mul(base, 1.0 + face * (0.5 - depth * 0.2));
                    c = mix(mix(lit, white, snow.max(0.0)), glow, (1.0 - depth) * 0.45 * smooth(0.0, 0.22, y - r));
                }
            }
            c
        }),
        Art::Sea => Box::new(move |x, y| {
            let top = mix(accent, black, if dark { 0.55 } else { 0.15 });
            let warm = mix(second, white, 0.35);
            let horizon = 0.56;
            let sun = [a * 0.5, 0.4];
            let sky = |y: f32| mix(top, warm, smooth(0.0, horizon, y).powf(1.4));
            let d = (x - sun[0]).hypot(y - sun[1]);
            if y < horizon {
                let cloud = smooth(0.5, 0.8, fbm(x * 1.6 + 3.0, y * 9.0, 5)) * 0.4;
                let c = mix(sky(y), white, cloud);
                return mix(c, mix(white, second, 0.18), (1.0 - smooth(0.099, 0.101, d)).max(0.5 * (-d * 5.5).exp()));
            }
            let far = (y - horizon) / (1.0 - horizon);
            let wave = fbm(x * (26.0 - 20.0 * far), y * (170.0 - 110.0 * far), 3);
            let c = mix(sky(horizon - (y - horizon) * 0.8), mix(accent, black, 0.62), 0.42 + 0.5 * far);
            let path = (-((x - sun[0]) / (0.07 + far * 0.2)).powi(2)).exp();
            let c = mul(c, 0.82 + 0.4 * wave);
            mix(c, mix(white, second, 0.3), path * smooth(0.42, 0.62, wave) * 0.95)
        }),
        Art::City => Box::new(move |x, y| {
            let night = mix(mul(accent, 0.22), black, 0.45);
            let glow = mix(second, accent, 0.4);
            let mut c = mix(night, glow, smooth(0.1, 0.95, y).powf(1.5) * 0.8);
            if hash((x * 420.0).floor(), (y * 420.0).floor()) > 0.9975 && y < 0.5 {
                c = mix(c, white, 0.7);
            }
            let m = (x - a * 0.74).hypot(y - 0.2);
            c = mix(c, mix(white, second, 0.15), (1.0 - smooth(0.069, 0.071, m)).max(0.35 * (-m * 9.0).exp()));
            for i in 0..4 {
                let n = i as f32;
                let wide = 0.075 + n * 0.022;
                let cell = ((x + n * 0.37) / wide).floor();
                let inside = (x + n * 0.37) / wide - cell;
                let tall = 0.42 + n * 0.12 - 0.32 * hash(cell, n + 3.0).powf(1.4) * (1.0 - n * 0.12);
                let gap = 0.04 + 0.1 * hash(cell, n + 8.0);
                if y > tall && inside > gap && inside < 1.0 - gap {
                    let depth = n / 3.0;
                    let wall = mix(mix(glow, night, 0.55), mix(night, black, 0.5), depth);
                    let (gx, gy) = ((inside - gap) / (1.0 - 2.0 * gap) * 5.0, (y - tall) / (0.024 + n * 0.004));
                    let (wx, wy) = (gx.fract(), gy.fract());
                    let lit = hash(cell * 13.0 + gx.floor() + n * 71.0, gy.floor() + n * 17.0) > 0.62;
                    let window = lit && (0.22..0.78).contains(&wx) && (0.25..0.72).contains(&wy) && gy > 0.6;
                    c = if window { mix(wall, mix(second, white, 0.45), 0.35 + 0.6 * depth) } else { mix(wall, white, 0.05 * smooth(0.9, 0.0, inside)) };
                }
            }
            c
        }),
        Art::Leaves => {
            // Position, direction, length and tone of each leaf, from back to front.
            let leaves: Vec<([f32; 2], f32, f32, f32)> = (0..26)
                .map(|i| {
                    let n = i as f32;
                    let round = n / 26.0 * std::f32::consts::TAU * 2.6;
                    let (rx, ry) = (a * 0.62, 0.62);
                    let at = [a / 2.0 + round.cos() * rx * (0.92 + 0.25 * hash(n, 1.0)), 0.5 + round.sin() * ry * (0.92 + 0.25 * hash(n, 2.0))];
                    let turn = (0.5 - at[1]).atan2(a / 2.0 - at[0]) + (hash(n, 3.0) - 0.5) * 1.5;
                    (at, turn, 0.42 + 0.3 * hash(n, 4.0), n / 26.0)
                })
                .collect();
            Box::new(move |x, y| {
                let back = mix(bg, surface, 0.6);
                let mut c = mix(back, mix(bg, white, if dark { 0.03 } else { 0.4 }), smooth(0.9, 0.0, (x - a / 2.0).hypot(y - 0.45)));
                for (n, (at, turn, long, tone)) in leaves.iter().enumerate() {
                    let (s, k) = turn.sin_cos();
                    let local = |x: f32, y: f32| ((x - at[0]) * k + (y - at[1]) * s, -(x - at[0]) * s + (y - at[1]) * k);
                    let half = |u: f32| if (0.0..1.0).contains(&u) { 0.17 * long * (std::f32::consts::PI * u.powf(0.75)).sin() * (1.0 - 0.25 * u) } else { -1.0 };
                    let (sx, sy) = local(x - 0.012, y - 0.022);
                    let shade = half(sx / long) - sy.abs();
                    if shade > -0.02 {
                        c = mul(c, 1.0 - 0.28 * smooth(-0.02, 0.03, shade));
                    }
                    let (u, v) = local(x, y);
                    let e = half(u / long) - v.abs();
                    if e > 0.0 {
                        let hue = if n % 4 == 3 { mix(accent, second, 0.55) } else { accent };
                        let base = mix(mul(hue, 0.42), mix(hue, white, 0.16), 0.25 + 0.75 * tone);
                        let side = if v > 0.0 { 1.12 } else { 0.86 };
                        let vein = ((u - v.abs() * 0.9) / long * 62.0).sin();
                        let rib = smooth(0.0022, 0.0008, v.abs());
                        c = mul(base, side * (1.0 + 0.07 * vein) * (0.9 + 0.25 * u / long));
                        c = mix(c, mix(hue, white, 0.5), rib * 0.6);
                    }
                }
                c
            })
        }
        Art::Aurora => Box::new(move |x, y| {
            let w = [fbm(x * 1.1 + 2.0, y * 1.1, 3) - 0.45, fbm(x * 1.1 + 9.0, y * 1.1 + 4.0, 3) - 0.45];
            let p = [x / a + w[0] * 0.75, y + w[1] * 0.75];
            let spots = [([0.12, 0.12], accent, 0.42), ([0.9, 0.2], second, 0.36), ([0.72, 0.92], accent, 0.42), ([0.1, 0.95], mix(second, bg, 0.35), 0.36), ([0.5, 0.45], mix(bg, white, if dark { 0.05 } else { 0.3 }), 0.3)];
            let (mut c, mut sum) = (mul(bg, 0.22), 0.22);
            for (at, color, r) in spots {
                let k = (-((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2)) / (r * r) * 1.6).exp();
                c = add(c, mul(color, k));
                sum += k;
            }
            mul(c, 1.0 / sum)
        }),
        Art::Silk => Box::new(move |x, y| {
            let height = |x: f32, y: f32| {
                let q = [x * 0.82 + y * 0.57, y * 0.82 - x * 0.57];
                let w = fbm(q[0] * 1.3, q[1] * 1.3 + 4.0, 3);
                (q[0] * 6.5 + w * 7.5 + (q[1] * 2.2 + w * 3.0).sin() * 0.9).sin() * 0.5 + 0.18 * (q[0] * 15.0 + w * 13.0).sin()
            };
            let e = 0.004;
            let h = height(x, y);
            let n = norm([(h - height(x + e, y)) / e * 0.16, (h - height(x, y + e)) / e * 0.16, 1.0]);
            let light = dot(n, norm([-0.5, -0.65, 0.75])).max(0.0);
            let shine = dot(n, norm([-0.3, -0.45, 1.0])).max(0.0).powf(26.0);
            let base = mix(accent, second, 0.35 * (h * 0.5 + 0.5));
            let c = mix(mul(base, 0.24), mix(base, white, 0.18), light.powf(1.2));
            mix(c, white, shine * 0.38)
        }),
        Art::Marble => Box::new(move |x, y| {
            let p = [x * 1.4, y * 1.4];
            let w = fbm(p[0] * 1.2 + 1.0, p[1] * 1.2, 3);
            let w2 = fbm(p[0] * 2.2 + 7.0, p[1] * 2.2 + 3.0, 4);
            let vein = |k: f32, bend: f32, thin: f32| {
                let v = ((p[0] * 0.75 + p[1] * 1.1) * k + w * bend + w2 * bend * 0.22).sin().abs();
                (1.0 - (v / thin).min(1.0)).powf(1.6)
            };
            let cloud = smooth(0.25, 0.7, w2);
            let c = mix(mix(bg, white, if dark { 0.02 } else { 0.35 }), mix(bg, surface, if dark { 2.0 } else { 1.3 }), cloud * 0.8);
            let c = mix(c, if dark { mix(bg, white, 0.35) } else { mix(surface, black, 0.35) }, vein(2.1, 9.0, 0.09) * 0.5);
            let gold = vein(1.3, 7.0, 0.05);
            mix(c, mul(mix(accent, white, 0.35 * noise(x * 60.0, y * 60.0)), 1.02), gold)
        }),
        Art::Bokeh => {
            let dots: Vec<([f32; 2], f32, V3, f32)> = (0..64)
                .map(|i| {
                    let n = i as f32;
                    let color = match i % 5 {
                        0 | 1 => accent,
                        2 | 3 => second,
                        _ => mix(second, white, 0.6),
                    };
                    ([a * (hash(n, 5.0) * 1.1 - 0.05), hash(n, 6.0).powf(0.8) * 1.1 - 0.05], 0.018 + 0.085 * hash(n, 7.0).powi(2), color, 0.18 + 0.5 * hash(n, 8.0))
                })
                .collect();
            Box::new(move |x, y| {
                let deep = mix(mul(accent, 0.2), black, 0.55);
                let mut c = mix(deep, mix(mul(accent, 0.5), black, 0.2), smooth(1.0, 0.1, (x - a * 0.6).hypot(y - 0.65)));
                for (at, r, color, k) in &dots {
                    let d = (x - at[0]).hypot(y - at[1]) / r;
                    if d < 1.15 {
                        let disc = smooth(1.08, 0.9, d) * (0.55 + 0.45 * smooth(0.5, 0.95, d));
                        c = add(c, mul(*color, disc * k));
                    }
                }
                [0, 1, 2].map(|i| 1.0 - (-c[i] * 1.25).exp())
            })
        }
        Art::Paper => Box::new(move |x, y| {
            let field = |x: f32, y: f32| (x - a * 0.62).hypot((y - 0.42) * 1.15) * 1.25 + 0.75 * (fbm(x * 1.7 + 2.0, y * 1.7 + 6.0, 2) - 0.36);
            let steps = 7.0;
            let v = field(x, y) * steps;
            let level = v.floor().clamp(0.0, steps - 1.0);
            let tone = |l: f32| {
                let t = l / (steps - 1.0);
                if t < 0.5 { mix(second, accent, t * 2.0) } else { mix(accent, mix(bg, white, if dark { 0.02 } else { 0.2 }), t * 2.0 - 1.0) }
            };
            // The sheet above throws a shadow into the opening.
            let above = field(x - 0.012, y - 0.02) * steps;
            let shadow = if level < steps - 1.0 { smooth(0.42, 0.0, (level + 1.0) - above.min(level + 1.0)) } else { 0.0 };
            let rim = smooth(0.06, 0.0, v - level) * 0.12;
            mix(mul(tone(level), 1.0 - 0.42 * shadow), white, rim)
        }),
        Art::Contours => Box::new(move |x, y| {
            let f = |x: f32, y: f32| fbm(x * 1.5 + 3.0, y * 1.5 + 8.0, 3) * 26.0;
            let v = f(x, y);
            let e = 0.002;
            let slope = ((f(x + e, y) - v).hypot(f(x, y + e) - v) / e).max(0.5);
            let d = ((v - v.round()).abs() / slope) * 1000.0;
            let strong = (v.round() as i32).rem_euclid(5) == 0;
            let back = mix(mix(bg, accent, 0.06), mix(bg, second, 0.12), smooth(6.0, 18.0, v));
            let line = 1.0 - smooth(if strong { 1.6 } else { 0.8 }, if strong { 2.8 } else { 1.9 }, d);
            mix(back, if strong { accent } else { mix(back, accent, 0.55) }, line)
        }),
        Art::Bauhaus => Box::new(move |x, y| {
            let n = 4.0;
            let (cx, cy) = ((x * n).floor(), (y * n).floor());
            let (u, v) = (x * n - cx, y * n - cy);
            let set = [mix(bg, white, if dark { 0.03 } else { 0.0 }), accent, second, mix(accent, black, 0.72), surface];
            let pick = |k: f32| set[(hash(cx * 3.0 + k, cy * 7.0 + k) * 4.999) as usize];
            let back = pick(1.0);
            let mut front = pick(2.0);
            if front == back {
                front = if back == set[1] { set[0] } else { set[1] };
            }
            let turn = (hash(cx + 40.0, cy + 9.0) * 3.999) as i32;
            let (u, v) = match turn {
                0 => (u, v),
                1 => (1.0 - v, u),
                2 => (1.0 - u, 1.0 - v),
                _ => (v, 1.0 - u),
            };
            let on = match (hash(cx + 11.0, cy + 23.0) * 6.999) as i32 {
                0 => u.hypot(v) < 1.0,
                1 => (u - 0.5).hypot(v - 0.5) < 0.38,
                2 => (u - 0.5).hypot(v) < 0.5 || (u - 0.5).hypot(v - 1.0) < 0.5,
                3 => u + v < 1.0,
                4 => (v * 5.0).fract() < 0.5,
                5 => ((u * 4.0).fract() - 0.5).hypot((v * 4.0).fract() - 0.5) < 0.24,
                _ => (0.0..0.34).contains(&u.hypot(v)) || (0.62..1.0).contains(&u.hypot(v)),
            };
            if on { front } else { back }
        }),
        Art::Terrazzo => Box::new(move |x, y| {
            let mut c = mix(bg, surface, 0.35);
            for (scale, share, seed) in [(17.0, 0.34, 9.0), (8.0, 0.62, 3.0)] {
                let (px, py) = (x * scale, y * scale);
                let (mut f1, mut f2, mut id) = (9.0f32, 9.0f32, 0.0);
                for i in -1..=1 {
                    for j in -1..=1 {
                        let (gx, gy) = (px.floor() + i as f32, py.floor() + j as f32);
                        let (ox, oy) = (gx + hash(gx + seed, gy), gy + hash(gx, gy + seed + 40.0));
                        let d = (ox - px).abs() * 0.85 + (oy - py).abs() * 0.7 + 0.35 * (ox - px + oy - py).abs();
                        if d < f1 {
                            (f2, f1, id) = (f1, d, hash(gx * 5.0 + seed, gy * 3.0));
                        } else {
                            f2 = f2.min(d);
                        }
                    }
                }
                if id < share && f2 - f1 > 0.24 {
                    let set = [accent, second, mix(accent, black, 0.45), mix(second, white, 0.35), mix(accent, bg, 0.5)];
                    c = set[((id / share) * 4.999) as usize];
                }
            }
            c
        }),
        Art::Ana | Art::Ben | Art::Cora | Art::Dan | Art::Eva | Art::Finn => portrait(art as usize - Art::Ana as usize, t, a),
        _ => scene(art, t, a),
    }
}

// -------------------------------------------------------------------------------------------------------
// People

fn portrait(who: usize, t: &Tones, a: f32) -> Painter {
    let hex = |c: u32| [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0];
    let skin = [0xf0c4a0, 0xc68a5e, 0x8a5a3c, 0xe2a97e, 0xf5d2b4, 0xa86f49].map(hex)[who];
    let hair = [0x3a2418, 0x1d1714, 0x15100e, 0x6b4226, 0xb9692f, 0x241c1a].map(hex)[who];
    let back = mix(if who % 2 == 0 { t.accent } else { t.second }, [1.0; 3], if t.dark { 0.25 } else { 0.45 });
    let shirt = if who % 2 == 0 { t.second } else { t.accent };
    let shirt = if lum(shirt) > 0.8 { mul(shirt, 0.75) } else { shirt };
    Box::new(move |x, y| {
        let (x, y) = ((x - a / 2.0) / a.min(1.0) + 0.0, (y - 0.5) / a.min(1.0) + 0.52);
        let oval = |cx: f32, cy: f32, rx: f32, ry: f32| ((x - cx) / rx).hypot((y - cy) / ry) < 1.0;
        let s = x.abs();
        let mut c = mix(mix(back, [1.0; 3], 0.18), back, smooth(0.1, 0.75, x.hypot(y - 0.4)));
        // Hair behind the head.
        match who {
            0 => if oval(0.0, 0.46, 0.225, 0.26) || (s < 0.215 && (0.44..0.72).contains(&y)) { c = mul(hair, 0.8) },
            2 => if oval(0.0, 0.34, 0.27, 0.235) || oval(0.0, 0.42, 0.265, 0.2) { c = mul(hair, 0.95 + 0.25 * (noise(x * 42.0, y * 42.0) - 0.5)) },
            4 => if oval(0.0, 0.155, 0.085, 0.08) || oval(0.0, 0.41, 0.178, 0.19) { c = hair },
            _ => if oval(0.0, 0.39, 0.178, 0.18) { c = mul(hair, 0.92) },
        }
        // Shoulders, neck, collar.
        let shoulder = 0.79 + 0.55 * (s - 0.08).max(0.0).powf(1.7);
        if s < 0.4 && y > shoulder {
            let fold = if (x + 0.27).abs() < 0.004 || (x - 0.27).abs() < 0.004 { 0.86 } else { 1.0 };
            c = mul(shirt, fold * (1.05 - 0.35 * (x + 0.4).max(0.0) * 0.6));
            let v = 0.79 + (0.115 - s).max(0.0) * 1.25;
            if s < 0.115 && y < v { c = mul(skin, 0.9) }
            if s < 0.15 && (y - v).abs() < 0.013 && who != 2 { c = mix(shirt, [1.0; 3], 0.75) }
        }
        if s < 0.075 && (0.6..0.815).contains(&y) {
            c = mul(skin, if y < 0.7 { 0.78 } else { 0.9 });
        }
        // Ears and face.
        if (who != 0) && ((s - 0.172).abs() / 0.03).hypot((y - 0.475) / 0.045) < 1.0 { c = mul(skin, 0.88) }
        let face = |x: f32, y: f32| { let w = 0.172 - 0.05 * smooth(0.5, 0.7, y); (x / w).hypot((y - 0.455) / 0.222) < 1.0 };
        if face(x, y) {
            c = mix(skin, mul(skin, 0.86), smooth(-0.02, 0.17, x));
            if ((s - 0.1) / 0.035).hypot((y - 0.545) / 0.024) < 1.0 { c = mix(c, [0.93, 0.45, 0.4], 0.28) }
            if ((s - 0.07) / 0.0135).hypot((y - 0.465) / 0.0165) < 1.0 { c = [0.13, 0.1, 0.1] }
            if (0.04..0.103).contains(&s) && (y - 0.418 - (s - 0.07).powi(2) * 6.0).abs() < 0.007 { c = mul(hair, 0.85) }
            if (x - 0.012).abs() < 0.0045 && (0.485..0.535).contains(&y) { c = mul(skin, 0.74) }
            let smile = 0.595 - (x / 0.062).powi(2) * 0.022;
            if s < 0.058 && y > smile - 0.013 && y < 0.592 + 0.026 * (1.0 - (s / 0.058).powi(2)) { c = if y < smile + 0.008 { [0.98, 0.96, 0.95] } else { [0.72, 0.24, 0.25] } }
            if who == 3 && (y > 0.545 + 0.32 * (0.17 - s).max(0.0) - 0.03 && y > 0.56 - (s - 0.08).max(0.0) * 1.2) && !(s < 0.064 && (0.572..0.632).contains(&y)) { c = mul(hair, 0.95) }
        }
        // Hair in front.
        let front = match who {
            0 => (oval(0.0, 0.4, 0.2, 0.2) && y < 0.365 + 0.3 * (x + 0.03).abs()) || (s > 0.142 && s < 0.212 && (0.36..0.72).contains(&y)),
            1 => oval(0.0, 0.385, 0.188, 0.185) && y < 0.335 + 0.05 * (x * 9.0).sin() + if s > 0.145 { 0.06 } else { 0.0 },
            2 => oval(0.0, 0.33, 0.21, 0.15) && y < 0.34 + 0.02 * (x * 60.0).sin(),
            3 => oval(0.02, 0.36, 0.195, 0.165) && y < 0.33 + 0.28 * (x - 0.02) + if s > 0.15 { 0.09 } else { 0.0 },
            4 => oval(0.0, 0.41, 0.19, 0.2) && y < 0.33 + 0.55 * (s - 0.02).max(0.0),
            _ => oval(0.0, 0.4, 0.18, 0.19) && y < 0.325 + if s > 0.15 { 0.1 } else { 0.0 },
        };
        if front { c = mul(hair, 1.0 + 0.35 * smooth(0.12, -0.12, x) + 0.1 * (x * 120.0 + y * 30.0).sin() * 0.5) }
        if who == 1 || who == 5 {
            // Glasses.
            let d = ((s - 0.072) / 0.05).hypot((y - 0.468) / 0.043);
            if (0.88..1.05).contains(&d) || (s < 0.025 && (y - 0.46).abs() < 0.0045) { c = [0.12, 0.12, 0.15] }
        }
        c
    })
}

// -------------------------------------------------------------------------------------------------------
// 3D scenes: every form is given by its distance to a point, light is followed step by step

#[derive(Clone, Copy)]
struct Surface {
    color: V3,
    gloss: f32,
}

type Hit = (f32, usize);

fn near(a: Hit, b: Hit) -> Hit {
    if b.0 < a.0 { b } else { a }
}
fn ball(p: V3, c: V3, r: f32) -> f32 {
    len(sub(p, c)) - r
}
/// Upright cylinder with rounded edges, standing on `c`.
fn can(p: V3, c: V3, r: f32, h: f32, soft: f32) -> f32 {
    let d = [(p[0] - c[0]).hypot(p[2] - c[2]) - r + soft, (p[1] - c[1] - h / 2.0).abs() - h / 2.0 + soft];
    d[0].max(d[1]).min(0.0) + d[0].max(0.0).hypot(d[1].max(0.0)) - soft
}
fn brick(p: V3, c: V3, half: V3, soft: f32) -> f32 {
    let q = [0, 1, 2].map(|i| (p[i] - c[i]).abs() - half[i] + soft);
    len(q.map(|v| v.max(0.0))) + q[0].max(q[1]).max(q[2]).min(0.0) - soft
}
fn egg(p: V3, c: V3, r: V3) -> f32 {
    let d = sub(p, c);
    let k = len([0, 1, 2].map(|i| d[i] / r[i]));
    (k - 1.0) * r[0].min(r[1]).min(r[2]) * if k > 1.0 { 0.9 } else { 1.0 }
}
/// Ring around the axis `y`.
fn ring(p: V3, r: f32, thick: f32) -> f32 {
    (p[0].hypot(p[2]) - r).hypot(p[1]) - thick
}
fn turn(p: V3, axis: usize, angle: f32) -> V3 {
    let (s, c) = angle.sin_cos();
    let (i, j) = [(1, 2), (2, 0), (0, 1)][axis];
    let mut q = p;
    q[i] = p[i] * c + p[j] * s;
    q[j] = p[j] * c - p[i] * s;
    q
}

struct Scene {
    map: Box<dyn Fn(V3) -> Hit + Sync>,
    skin: Vec<Surface>,
    /// Changes the colour of a place on a surface.
    look: Box<dyn Fn(usize, V3, V3) -> V3 + Sync>,
    eye: V3,
    aim: V3,
    zoom: f32,
    floor: V3,
    /// Middle and half size of a box around everything, so that empty space is crossed quickly.
    room: (V3, V3),
}

fn scene(art: Art, t: &Tones, a: f32) -> Painter {
    let hex = |c: u32| [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0];
    let white = [0.97, 0.96, 0.95];
    let floor = if t.dark { mix(t.bg, t.accent, 0.16) } else { mix(t.surface, t.bg, 0.25) };
    let s = |color: V3, gloss: f32| Surface { color, gloss };
    let own = |_: usize, _: V3, c: V3| c;
    let pale = mix(t.accent, white, 0.55);
    // Wide pictures show more to the sides, tall ones step back.
    let zoom = if a < 1.0 { 1.0 / a.max(0.55) } else { 1.0 };
    let (accent, second) = (t.accent, t.second);
    let room = match art {
        Art::Podium => ([0.4, 1.55, -0.2], [2.6, 1.6, 1.6]),
        Art::Spheres => ([0.0, 1.5, 0.2], [3.0, 1.55, 1.6]),
        Art::Rings => ([0.0, 1.35, 0.2], [2.7, 1.4, 1.4]),
        Art::Blocks => ([0.0, 1.45, -0.36], [3.25, 1.5, 2.9]),
        Art::Stairs => ([0.2, 1.55, 0.0], [2.65, 1.6, 2.3]),
        Art::Bottle => ([0.0, 1.45, 0.0], [1.9, 1.5, 1.6]),
        Art::Cup => ([0.1, 0.56, 0.0], [2.2, 0.58, 1.75]),
        Art::Burger => ([0.0, 0.98, 0.0], [1.98, 1.0, 1.98]),
        Art::Groceries => ([0.1, 1.02, 0.1], [2.4, 1.06, 1.4]),
        Art::Gifts => ([-0.1, 0.95, 0.3], [2.0, 0.98, 1.6]),
        Art::Balloons => ([0.0, 1.8, 0.0], [2.4, 1.9, 1.2]),
        Art::Cake => ([0.0, 1.18, 0.0], [1.8, 1.22, 1.8]),
        Art::House => ([-0.1, 1.2, 0.3], [3.6, 1.25, 2.3]),
        Art::Phone => ([0.0, 1.8, 0.4], [2.4, 1.8, 1.0]),
        _ => ([0.0, 0.65, -0.5], [1.8, 0.66, 2.3]),
    };
    let base = |map: Box<dyn Fn(V3) -> Hit + Sync>, skin: Vec<Surface>, eye: V3, aim: V3, z: f32| Scene { map, skin, look: Box::new(own), eye, aim, zoom: z * zoom, floor, room };
    let scene = match art {
        Art::Podium => base(
            Box::new(|p| {
                let mut h = (can(p, [0.0, 0.0, 0.0], 1.25, 0.32, 0.03), 0);
                h = near(h, (can(p, [0.0, 0.32, 0.0], 0.82, 0.34, 0.03), 1));
                let q = turn(p, 0, std::f32::consts::FRAC_PI_2);
                h = near(h, (can([q[0], q[1], q[2]], [0.0, -1.62, -1.45], 1.45, 0.12, 0.03), 2));
                h = near(h, (ball(p, [-1.75, 0.34, 0.55], 0.34), 2));
                h = near(h, (ball(p, [1.55, 0.2, 1.1], 0.2), 0));
                h = near(h, (can(p, [1.95, 0.0, -0.3], 0.34, 1.5, 0.05), 1));
                near(h, (can(p, [2.6, 0.0, 0.25], 0.34, 0.85, 0.05), 0))
            }),
            vec![s(pale, 0.15), s(mix(white, t.bg, 0.2), 0.2), s(accent, 0.3)],
            [0.0, 2.0, 6.6],
            [0.0, 1.15, 0.0],
            0.30,
        ),
        Art::Spheres => {
            let balls: Vec<(V3, f32, usize)> = vec![([0.0, 1.35, 0.0], 0.95, 0), ([1.55, 1.0, 0.45], 0.55, 1), ([-1.5, 0.95, 0.5], 0.62, 2), ([0.95, 2.45, -0.4], 0.42, 2), ([-1.05, 2.35, -0.3], 0.34, 1), ([0.75, 0.45, 1.3], 0.3, 0), ([-0.55, 0.3, 1.45], 0.24, 3), ([2.45, 1.95, -0.6], 0.5, 0), ([-2.5, 1.85, -0.7], 0.46, 0), ([2.35, 0.32, 0.9], 0.22, 2), ([-2.45, 0.42, 0.7], 0.3, 3)];
            base(Box::new(move |p| balls.iter().fold((9.0, 0), |h, (c, r, m)| near(h, (ball(p, *c, *r), *m)))), vec![s(accent, 0.75), s(second, 0.7), s(mix(accent, second, 0.5), 0.75), s(white, 0.6)], [0.0, 1.9, 6.8], [0.0, 1.3, 0.0], 0.27)
        }
        Art::Rings => base(
            Box::new(|p| {
                let q = turn(turn(sub(p, [-0.35, 1.45, 0.0]), 0, 1.2), 2, 0.3);
                let mut h = (ring(q, 1.05, 0.25), 0);
                let q = turn(turn(sub(p, [0.75, 1.35, 0.1]), 0, 0.35), 2, -0.75);
                h = near(h, (ring(q, 0.92, 0.2), 1));
                let q = turn(sub(p, [-1.95, 0.75, 0.6]), 0, 1.35);
                h = near(h, (ring(q, 0.48, 0.16), 2));
                h = near(h, (ball(p, [1.95, 0.34, 0.95], 0.34), 2));
                near(h, (ball(p, [-0.35, 1.45, 0.0], 0.36), 3))
            }),
            vec![s(accent, 0.7), s(second, 0.7), s(pale, 0.4), s(white, 0.6)],
            [0.0, 2.1, 6.4],
            [0.0, 1.25, 0.0],
            0.28,
        ),
        Art::Blocks => {
            let mut sc = base(
                Box::new(|p| {
                    let mut h: Hit = (9.0, 0);
                    let (cx, cz) = ((p[0] / 0.72).round(), (p[2] / 0.72).round());
                    for i in -1..=1 {
                        for j in -1..=1 {
                            let (x, z) = ((cx + i as f32).clamp(-4.0, 4.0), (cz + j as f32).clamp(-4.0, 3.0));
                            let r = hash(x + 30.0, z + 60.0);
                            let tall = 0.18 + 1.75 * r * r + 0.12 * (4.0 - z);
                            h = near(h, (brick(p, [x * 0.72, tall / 2.0, z * 0.72], [0.31, tall / 2.0, 0.31], 0.05), if r > 0.8 { 1 } else if r > 0.55 { 2 } else if r > 0.3 { 0 } else { 3 }));
                        }
                    }
                    (h.0 * 0.75, h.1)
                }),
                vec![s(accent, 0.25), s(second, 0.35), s(pale, 0.2), s(mix(white, t.bg, 0.15), 0.2)],
                [4.6, 5.2, 6.4],
                [0.0, 0.55, 0.0],
                0.29,
            );
            sc.floor = mix(floor, pale, 0.2);
            sc
        }
        Art::Stairs => base(
            Box::new(|p| {
                let mut h: Hit = (9.0, 0);
                for i in 0..6 {
                    let n = i as f32;
                    h = near(h, (brick(p, [-1.9 + n * 0.55, 0.15 + n * 0.15, -0.1], [0.275, 0.15 + n * 0.15, 0.75], 0.015), 0));
                }
                // An arch: a thick wall with a round opening.
                let wall = brick(p, [2.0, 1.5, -0.1], [0.75, 1.5, 0.75], 0.02);
                let hole = ((p[0] - 2.0).hypot((p[1] - 0.95).max(0.0))) - 0.42;
                h = near(h, (wall.max(-hole), 1));
                h = near(h, (ball(p, [1.12, 2.12, 0.0], 0.32), 2));
                let q = turn(p, 0, std::f32::consts::FRAC_PI_2);
                h = near(h, (can(q, [-0.6, -1.9, -2.15], 0.85, 0.1, 0.02), 2));
                near(h, (ball(p, [-2.1, 0.25, 1.15], 0.25), 1))
            }),
            vec![s(pale, 0.1), s(accent, 0.12), s(second, 0.3)],
            [0.2, 2.5, 7.2],
            [0.1, 1.2, 0.0],
            0.28,
        ),
        Art::Bottle => {
            let mut sc = base(
                Box::new(|p| {
                    let mut h = (can(p, [0.0, 0.0, 0.0], 1.5, 0.26, 0.03), 0);
                    h = near(h, (can(p, [-0.15, 0.26, 0.0], 0.42, 1.45, 0.12), 1));
                    h = near(h, (can(p, [-0.15, 1.7, 0.0], 0.17, 0.14, 0.02), 2));
                    h = near(h, (can(p, [-0.15, 1.8, 0.0], 0.25, 0.46, 0.04), 2));
                    h = near(h, (can(p, [0.78, 0.26, 0.3], 0.42, 0.42, 0.08), 1));
                    h = near(h, (can(p, [0.78, 0.67, 0.3], 0.44, 0.16, 0.04), 2));
                    h = near(h, (can(p, [-0.92, 0.26, 0.42], 0.23, 0.72, 0.07), 3));
                    h = near(h, (can(p, [-0.92, 0.97, 0.42], 0.13, 0.26, 0.04), 2));
                    let q = turn(p, 0, std::f32::consts::FRAC_PI_2);
                    near(h, (can(q, [0.35, -1.55, -1.4], 1.3, 0.1, 0.03), 4))
                }),
                vec![s(mix(white, t.bg, 0.1), 0.2), s(mix(accent, white, 0.12), 0.65), s(mix(second, [0.9, 0.78, 0.5], 0.4), 0.8), s(mix(second, white, 0.4), 0.6), s(pale, 0.1)],
                [0.0, 1.75, 6.2],
                [0.0, 1.15, 0.0],
                0.27,
            );
            sc.look = Box::new(move |m, p, c| if m == 1 && p[2] > 0.0 && ((0.75..1.15).contains(&p[1]) && (p[0] + 0.15).abs() < 0.24) { mix(c, white, 0.85) } else { c });
            sc
        }
        Art::Cup => {
            let mut sc = base(
                Box::new(|p| {
                    let r = p[0].hypot(p[2]);
                    // Cup: a bowl with a thin wall.
                    let wall = 0.62 + 0.2 * smooth(0.15, 1.05, p[1]);
                    let cup = ((r - wall).max(p[1] - 1.1).max(0.14 - p[1])).max(-((r - wall + 0.06).max(0.24 - p[1]))) * 0.8;
                    let mut h = (cup - 0.008, 0);
                    h = near(h, ((r - 0.78).max((p[1] - 0.92).abs() - 0.02), 1));
                    let q = turn(sub(p, [0.94, 0.64, 0.0]), 0, std::f32::consts::FRAC_PI_2);
                    h = near(h, (ring(q, 0.27, 0.065).max(0.76 - r), 0));
                    let plate = (r - 1.42).max(p[1] - 0.07 - 0.1 * smooth(0.7, 1.4, r)).max(0.02 + 0.08 * smooth(0.7, 1.4, r) - p[1]);
                    h = near(h, (plate * 0.8 - 0.012, 0));
                    for (x, z, w) in [(1.62, 0.95, 0.4), (1.98, 0.42, 1.9), (1.35, 1.45, 2.6), (-1.8, 0.95, 1.2), (-1.45, 1.4, 0.2)] {
                        let q = turn(sub(p, [x, 0.12, z]), 1, w);
                        let bean = egg(q, [0.0; 3], [0.2, 0.12, 0.14]);
                        h = near(h, (bean.max(0.018 - (q[2] + 0.02 * (q[0] * 18.0).sin()).hypot((q[1] - 0.115) * 0.7)), 2));
                    }
                    h
                }),
                vec![s(mix(white, accent, 0.03), 0.6), s(hex(0x6b3f22), 0.35), s(hex(0x4a2613), 0.45)],
                [0.0, 3.6, 4.3],
                [0.0, 0.42, 0.1],
                0.33,
            );
            sc.look = Box::new(move |m, p, c| {
                if m != 1 {
                    return c;
                }
                // Milk in the shape of a leaf.
                let (x, z) = (p[0] / 0.55, p[2] / 0.55 + 0.12);
                let leaf = x.abs() - 0.72 * (1.0 - z * z).max(0.0).sqrt() * (0.55 + 0.45 * z);
                let bands = ((z * 1.1 - x.abs() * 0.9) * 15.0).sin() > -0.15 && x.abs() > 0.025;
                let ringed = mix(c, hex(0xb9793f), smooth(0.45, 0.72, p[0].hypot(p[2])));
                if leaf < 0.0 && bands { hex(0xf3e2c8) } else { ringed }
            });
            sc.floor = mix(floor, accent, 0.12);
            sc
        }
        Art::Burger => {
            let seeds: Vec<V3> = (0..34)
                .map(|i| {
                    let n = i as f32;
                    let (up, round) = (0.42 + 0.56 * hash(n, 2.0), n * 2.4);
                    let k = (1.0 - up * up).sqrt();
                    [k * round.cos() * 1.22, 1.08 + up * 0.84, k * round.sin() * 1.22]
                })
                .collect();
            let mut sc = base(
                Box::new(move |p| {
                    let r = p[0].hypot(p[2]);
                    let ang = p[2].atan2(p[0]);
                    let mut h = (can(p, [0.0, 0.0, 0.0], 1.95, 0.12, 0.05), 5);
                    h = near(h, (can(p, [0.0, 0.12, 0.0], 1.12, 0.38, 0.17), 0));
                    let leaf = (p[1] - 0.56 - 0.06 * (ang * 13.0).sin() * smooth(0.7, 1.2, r)).abs() - 0.03;
                    h = near(h, (leaf.max(r - 1.24 - 0.05 * (ang * 9.0).sin()) * 0.55, 1));
                    h = near(h, (can(p, [0.0, 0.6, 0.0], 1.13, 0.3, 0.12), 2));
                    let q = turn(p, 1, 0.5);
                    let droop = 0.1 * smooth(0.95, 1.4, q[0].abs().max(q[2].abs()) + 0.25);
                    h = near(h, (brick([q[0], q[1] + droop, q[2]], [0.0, 0.94, 0.0], [1.02, 0.03, 1.02], 0.02) * 0.7, 3));
                    for i in 0..4 {
                        let (s, c) = (i as f32 * 1.57 + 0.5).sin_cos();
                        h = near(h, (can(p, [c * 0.6, 0.97, s * 0.6], 0.5, 0.11, 0.04), 4));
                    }
                    let bun = egg(p, [0.0, 1.08, 0.0], [1.2, 0.82, 1.2]).max(1.09 - p[1]);
                    h = near(h, (bun - 0.02, 0));
                    if bun < 0.08 {
                        for c in &seeds {
                            h = near(h, (egg(p, *c, [0.05, 0.03, 0.05]), 6));
                        }
                    }
                    (h.0 * 0.85, h.1)
                }),
                vec![s(hex(0xd98a3a), 0.35), s(hex(0x6fae35), 0.25), s(hex(0x5a2f1b), 0.15), s(hex(0xffbe2e), 0.3), s(hex(0xd8382a), 0.45), s(mix(white, accent, 0.05), 0.4), s(hex(0xfbeecb), 0.2)],
                [0.0, 2.0, 5.9],
                [0.0, 0.88, 0.0],
                0.27,
            );
            sc.floor = mix(accent, floor, 0.18);
            sc
        }
        Art::Groceries => {
            let mut sc = base(
                Box::new(|p| {
                    // Milk carton with a folded top.
                    let q = turn(sub(p, [-0.85, 0.0, -0.1]), 1, 0.35);
                    let roof = (q[0].abs() * 0.78 + (q[1] - 1.55) * 0.63 - 0.02).max(brick(q, [0.0, 1.0, 0.0], [0.45, 1.0, 0.45], 0.02));
                    let mut h = (roof.min(brick(q, [0.0, 0.7, 0.0], [0.45, 0.7, 0.45], 0.02)).min(brick(q, [0.0, 1.62, 0.0], [0.035, 0.42, 0.45], 0.01)), 0);
                    // Can, jar, bottle.
                    h = near(h, (can(p, [0.35, 0.0, 0.35], 0.42, 1.05, 0.04).max(-can(p, [0.35, 1.0, 0.35], 0.36, 0.2, 0.01)), 1));
                    h = near(h, (can(p, [1.35, 0.0, -0.1], 0.36, 1.25, 0.14).min(can(p, [1.35, 1.2, -0.1], 0.15, 0.55, 0.04)), 2));
                    h = near(h, (can(p, [1.35, 1.7, -0.1], 0.18, 0.18, 0.03), 3));
                    let q = turn(sub(p, [0.35, 0.0, -0.95]), 1, -0.2);
                    h = near(h, (brick(q, [0.0, 0.95, 0.0], [0.62, 0.95, 0.24], 0.03), 4));
                    // Fruit in front.
                    h = near(h, (ball(p, [-0.35, 0.31, 1.15], 0.31), 5));
                    h = near(h, (ball(p, [-1.75, 0.31, 0.75], 0.31), 5));
                    let q = sub(p, [1.15, 0.34, 0.95]);
                    let dip = 0.09 * (-(q[0].hypot(q[2]) * 7.0).powi(2)).exp();
                    h = near(h, (egg([q[0], q[1] + dip, q[2]], [0.0; 3], [0.36, 0.33, 0.36]) * 0.9, 6));
                    h = near(h, (can(p, [1.15, 0.6, 0.95], 0.022, 0.2, 0.01), 7));
                    let q = turn(sub(p, [2.0, 0.24, 0.7]), 1, 0.7);
                    h = near(h, (egg(q, [0.0; 3], [0.37, 0.24, 0.24]).min(egg(q, [0.36, 0.0, 0.0], [0.07, 0.05, 0.05])), 8));
                    let q = turn(sub(p, [-0.2, 0.62, 1.15]), 2, 0.5);
                    near(h, (egg(q, [0.0; 3], [0.17, 0.025, 0.08]), 9))
                }),
                vec![s(white, 0.35), s(second, 0.6), s(accent, 0.7), s(white, 0.4), s(mix(second, white, 0.25), 0.15), s(hex(0xf58a1f), 0.3), s(hex(0xd0302b), 0.6), s(hex(0x5b3a20), 0.1), s(hex(0xf7d02c), 0.35), s(hex(0x3f9142), 0.3)],
                [0.0, 1.9, 6.4],
                [0.05, 0.82, 0.0],
                0.27,
            );
            sc.look = Box::new(move |m, p, c| match m {
                0 if (0.32..1.05).contains(&p[1]) => if (0.4..0.97).contains(&p[1]) { accent } else { mix(accent, white, 0.5) },
                1 if (0.2..0.85).contains(&p[1]) => mix(white, c, 0.12),
                2 if (0.4..0.95).contains(&p[1]) => white,
                4 if (1.1..1.55).contains(&p[1]) => mix(accent, white, 0.1),
                5 => mul(c, 1.0 + 0.12 * (noise(p[0] * 40.0, p[1] * 40.0 + p[2] * 40.0) - 0.5)),
                _ => c,
            });
            sc
        }
        Art::Gifts => {
            let mut sc = base(
                Box::new(|p| {
                    let gift = |p: V3, c: V3, w: f32, tall: f32, angle: f32, m: usize| -> Hit {
                        let q = turn(sub(p, c), 1, angle);
                        let mut h = (brick(q, [0.0, tall * 0.42, 0.0], [w, tall * 0.42, w], 0.025), m);
                        h = near(h, (brick(q, [0.0, tall * 0.88, 0.0], [w * 1.07, tall * 0.12, w * 1.07], 0.03), m));
                        let band = brick(q, [0.0, tall * 0.505, 0.0], [w * 0.16, tall * 0.505, w * 1.095], 0.02).min(brick(q, [0.0, tall * 0.505, 0.0], [w * 1.095, tall * 0.505, w * 0.16], 0.02));
                        h = near(h, (band, m + 1));
                        for side in [-1.0, 1.0] {
                            let b = turn([q[0], q[1] - tall * 1.0 - w * 0.22, q[2]], 2, side * 0.6);
                            let loop_ = ring(turn([b[0] - side * w * 0.36, b[1], b[2]], 0, 1.35), w * 0.27, w * 0.075);
                            h = near(h, (loop_, m + 1));
                        }
                        near(h, (ball(q, [0.0, tall + w * 0.12, 0.0], w * 0.16), m + 1))
                    };
                    let mut h = gift(p, [-0.55, 0.0, 0.0], 0.8, 1.35, 0.45, 0);
                    h = near(h, gift(p, [1.15, 0.0, 0.35], 0.58, 0.85, -0.3, 2));
                    h = near(h, gift(p, [0.35, 0.0, 1.35], 0.34, 0.45, 0.8, 4));
                    near(h, (ball(p, [-1.75, 0.18, 1.1], 0.18), 3))
                }),
                vec![s(accent, 0.25), s(second, 0.6), s(second, 0.25), s(white, 0.6), s(white, 0.25), s(accent, 0.6)],
                [0.6, 2.7, 6.0],
                [0.1, 0.85, 0.2],
                0.28,
            );
            sc.floor = mix(floor, accent, 0.1);
            sc
        }
        Art::Balloons => {
            let list: Vec<(V3, f32, usize)> = vec![([0.0, 2.2, 0.2], 0.62, 0), ([-0.95, 1.75, 0.0], 0.55, 1), ([0.98, 1.8, -0.1], 0.56, 2), ([-0.5, 2.95, -0.4], 0.52, 2), ([0.6, 3.0, -0.35], 0.5, 1), ([-1.65, 2.6, -0.5], 0.48, 0), ([1.7, 2.65, -0.5], 0.5, 0), ([0.05, 1.25, 0.65], 0.45, 3), ([-1.9, 1.35, 0.2], 0.4, 3), ([1.95, 1.35, 0.2], 0.4, 1)];
            base(
                Box::new(move |p| {
                    let mut h: Hit = (9.0, 0);
                    for (c, r, m) in &list {
                        let q = sub(p, *c);
                        let pinch = 1.0 - 0.18 * smooth(0.2, -1.1, q[1] / r);
                        h = near(h, (egg([q[0] / pinch, q[1], q[2] / pinch], [0.0; 3], [*r, r * 1.16, *r]) * 0.8, *m));
                        h = near(h, (egg(q, [0.0, -r * 1.2, 0.0], [r * 0.09, r * 0.07, r * 0.09]), *m));
                        // The strings meet below.
                        if q[1] < -r * 1.15 && p[1] > -0.4 {
                            let k = ((c[1] - r * 1.2 - p[1]) / (c[1] - r * 1.2 + 0.4)).clamp(0.0, 1.0);
                            let (x, z) = (c[0] * (1.0 - k) + 0.05 * (p[1] * 5.0 + c[0]).sin() * k * (1.0 - k) * 4.0, c[2] * (1.0 - k));
                            h = near(h, (((p[0] - x).hypot(p[2] - z) - 0.012) * 0.6, 4));
                        }
                    }
                    h
                }),
                vec![s(accent, 0.85), s(second, 0.85), s(pale, 0.8), s(mix(white, second, 0.1), 0.8), s(mix(t.surface, [0.3; 3], 0.4), 0.0)],
                [0.0, 2.0, 7.2],
                [0.0, 1.85, 0.0],
                0.30,
            )
        }
        Art::Cake => {
            let mut sc = base(
                Box::new(|p| {
                    let ang = p[2].atan2(p[0]);
                    let drip = |r: f32, low: f32, top: f32| {
                        let d = p[0].hypot(p[2]);
                        let edge = low + 0.09 * (ang * 11.0).sin() + 0.06 * (ang * 5.0 + 1.0).sin();
                        ((d - r).max(p[1] - top).max(edge - p[1])) * 0.6 - 0.015
                    };
                    let mut h = (can(p, [0.0, 0.0, 0.0], 1.75, 0.12, 0.04).min(can(p, [0.0, -0.6, 0.0], 0.4, 0.65, 0.02)), 0);
                    h = near(h, (can(p, [0.0, 0.12, 0.0], 1.25, 0.8, 0.06), 1));
                    h = near(h, (drip(1.275, 0.68, 0.94), 2));
                    h = near(h, (can(p, [0.0, 0.92, 0.0], 0.8, 0.72, 0.06), 3));
                    h = near(h, (drip(0.825, 1.42, 1.67), 0));
                    let step = std::f32::consts::TAU / 14.0;
                    let q = turn(p, 1, (ang / step).round() * step);
                    h = near(h, (ball(q, [1.03, 1.0, 0.0], 0.1), 2));
                    h = near(h, (ball(q, [1.27, 0.18, 0.0], 0.09), 0));
                    for i in 0..5 {
                        let (sn, cs) = (i as f32 * 1.2566 + 0.3).sin_cos();
                        let c = [cs * 0.45, 1.64, sn * 0.45];
                        h = near(h, (can(p, c, 0.045, 0.5, 0.01), if i % 2 == 0 { 2 } else { 4 }));
                        h = near(h, (egg(p, [c[0], 2.27, c[2]], [0.045, 0.1, 0.045]), 5));
                    }
                    h
                }),
                vec![s(white, 0.35), s(mix(second, white, 0.45), 0.15), s(accent, 0.5), s(mix(accent, white, 0.6), 0.15), s(second, 0.3), s(hex(0xffd34d), 0.0)],
                [0.0, 2.5, 6.2],
                [0.0, 1.05, 0.0],
                0.29,
            );
            sc.look = Box::new(move |m, p, c| if m == 1 && (p[0].atan2(p[2]) * 14.0).sin() > 0.55 && p[1] < 0.6 { mix(c, white, 0.5) } else { c });
            sc
        }
        Art::House => {
            let glass = mix(hex(0x9fc9e6), white, 0.15);
            let mut sc = base(
                Box::new(|p| {
                    let mut h = (brick(p, [-0.35, 0.62, 0.0], [1.35, 0.62, 0.85], 0.015), 0);
                    h = near(h, (brick(p, [0.45, 1.75, -0.15], [1.35, 0.52, 0.85], 0.015), 1));
                    h = near(h, (brick(p, [-0.35, 1.27, 0.0], [1.5, 0.04, 1.0], 0.01), 2));
                    h = near(h, (brick(p, [0.45, 2.3, -0.15], [1.5, 0.045, 1.0], 0.01), 2));
                    h = near(h, (brick(p, [1.55, 0.6, 0.55], [0.045, 0.62, 0.045], 0.0), 2));
                    h = near(h, (brick(p, [-1.45, 1.42, 0.9], [0.4, 0.13, 0.015], 0.0), 3));
                    h = near(h, (brick(p, [0.0, 0.015, 1.9], [2.4, 0.03, 0.35], 0.02), 4));
                    h = near(h, (brick(p, [0.42, 0.02, 1.3], [0.24, 0.03, 0.5], 0.02), 4));
                    h = near(h, (brick(p, [1.75, 0.03, 0.75], [0.75, 0.05, 0.5], 0.02), 3));
                    for (x, z, r) in [(-2.35, 0.3, 0.6), (2.65, -0.7, 0.75), (-2.75, -1.1, 0.8)] {
                        h = near(h, (can(p, [x, 0.0, z], 0.06, 1.1, 0.01), 5));
                        let lumps = 0.035 * ((p[0] * 11.0).sin() * (p[1] * 11.0).sin() * (p[2] * 11.0).sin());
                        h = near(h, (((ball(p, [x, 1.15 + r * 0.55, z], r) + lumps).min(ball(p, [x + r * 0.4, 1.0 + r * 0.3, z + 0.25], r * 0.6) + lumps)) * 0.8, 6));
                    }
                    for x in [-1.55f32, -1.15, -0.7] {
                        h = near(h, (ball(p, [x, 0.12, 1.08], 0.19), 6));
                    }
                    h
                }),
                vec![s(white, 0.1), s(mix(accent, white, 0.12), 0.1), s(hex(0x3a3d45), 0.2), s(glass, 0.8), s(hex(0xd8d4cc), 0.05), s(hex(0x6b4a33), 0.05), s(hex(0x5d9a4b), 0.05)],
                [2.6, 2.3, 7.0],
                [0.1, 1.15, 0.0],
                0.285,
            );
            sc.look = Box::new(move |m, p, c| {
                let window = |x: f32, a: f32, b: f32, low: f32, high: f32, parts: f32| (a..b).contains(&x) && (low..high).contains(&p[1]) && (((x - a) / (b - a) * parts).fract() - 0.5).abs() < 0.47;
                match m {
                    0 if p[2] > 0.84 && window(p[0], -1.5, -0.1, 0.3, 1.08, 3.0) => mix(glass, hex(0xffd58a), 0.4),
                    0 if p[2] > 0.84 && window(p[0], 0.22, 0.62, 0.0, 1.0, 1.0) => mix(second, hex(0x5a3a22), 0.45),
                    1 if p[2] > 0.69 && window(p[0], -0.65, 1.55, 1.45, 2.08, 4.0) => glass,
                    1 if p[0] > 1.79 && (-0.6..0.4).contains(&p[2]) && (1.5..2.05).contains(&p[1]) => glass,
                    _ => c,
                }
            });
            sc.floor = mix(hex(0x9cc67d), floor, 0.35);
            sc
        }
        Art::Phone => {
            let mut sc = base(
                Box::new(|p| {
                    let q = turn(turn(sub(p, [0.0, 1.75, 0.0]), 1, 0.45), 2, -0.16);
                    let mut h = (brick(q, [0.0; 3], [0.78, 1.6, 0.09], 0.09), 0);
                    h = near(h, (brick(q, [0.0, 0.0, 0.06], [0.72, 1.54, 0.045], 0.03), 1));
                    let b = turn(sub(p, [-1.75, 1.55, 0.35]), 1, 0.45);
                    h = near(h, (brick(b, [0.0; 3], [0.5, 0.27, 0.06], 0.06), 2));
                    let b = turn(sub(p, [1.75, 2.4, 0.3]), 1, 0.45);
                    h = near(h, (brick(b, [0.0; 3], [0.42, 0.42, 0.06], 0.06), 3));
                    h = near(h, (ball(p, [1.6, 0.6, 0.75], 0.3), 2));
                    near(h, (ball(p, [-1.3, 0.42, 0.9], 0.2), 3))
                }),
                vec![s(hex(0x23252d), 0.6), s(accent, 0.25), s(second, 0.5), s(white, 0.4)],
                [0.0, 2.0, 6.8],
                [0.0, 1.6, 0.0],
                0.29,
            );
            sc.look = Box::new(move |m, p, c| {
                if m != 1 {
                    return c;
                }
                let q = turn(turn(sub(p, [0.0, 1.75, 0.0]), 1, 0.45), 2, -0.16);
                let (x, y) = (q[0], q[1]);
                let r#box = |cx: f32, cy: f32, w: f32, h: f32, r: f32| brick([x, y, 0.0], [cx, cy, 0.0], [w, h, 1.0], r) < 0.0;
                let screen = mix(mix(accent, second, 0.55), accent, smooth(-1.4, 1.2, y));
                if r#box(0.0, 1.38, 0.17, 0.045, 0.04) { hex(0x15161b) }
                else if r#box(0.0, 0.42, 0.6, 0.42, 0.1) { if ((x + 0.5) * 6.0).fract() < 0.55 && (-0.5..0.5).contains(&x) && y < 0.12 + 0.5 * hash(((x + 0.5) * 6.0).floor(), 3.0) && y > 0.08 { accent } else { white } }
                else if r#box(-0.29, 0.98, 0.31, 0.05, 0.04) || r#box(-0.36, 1.12, 0.24, 0.03, 0.02) { white }
                else if r#box(-0.31, -0.42, 0.28, 0.27, 0.08) || r#box(0.31, -0.42, 0.28, 0.27, 0.08) { mix(white, screen, 0.2) }
                else if r#box(0.0, -1.1, 0.6, 0.13, 0.12) { mix(white, second, 0.05) }
                else { screen }
            });
            sc
        }
        _ => base(
            Box::new(|p| {
                let bell = |p: V3, c: V3, angle: f32| -> Hit {
                    let q = turn(sub(p, c), 1, angle);
                    let lie = turn(q, 2, std::f32::consts::FRAC_PI_2);
                    let mut h = (can(lie, [0.0, -0.75, 0.0], 0.11, 1.5, 0.02), 0);
                    for side in [-1.0f32, 1.0] {
                        for (at, r) in [(0.92, 0.62), (1.22, 0.5)] {
                            h = near(h, (can(lie, [0.0, side * at - 0.14, 0.0], r, 0.28, 0.06), if r > 0.6 { 1 } else { 2 }));
                        }
                        h = near(h, (can(lie, [0.0, side * 1.42 - 0.05, 0.0], 0.16, 0.12, 0.02), 0));
                    }
                    h
                };
                near(bell(p, [-0.1, 0.62, 0.3], 0.5), bell(p, [0.35, 0.62, -1.5], -0.25))
            }),
            vec![s([0.78, 0.8, 0.84], 0.9), s(mix([0.1, 0.1, 0.12], accent, 0.08), 0.4), s(accent, 0.45)],
            [0.0, 2.3, 5.8],
            [0.0, 0.62, -0.3],
            0.30,
        ),
    };
    march(scene, a)
}

fn march(sc: Scene, a: f32) -> Painter {
    let ahead = norm(sub(sc.aim, sc.eye));
    let side = norm([-ahead[2], 0.0, ahead[0]]);
    let up = [side[1] * ahead[2] - side[2] * ahead[1], side[2] * ahead[0] - side[0] * ahead[2], side[0] * ahead[1] - side[1] * ahead[0]];
    let sun = norm([-0.55, 0.85, 0.6]);
    let sky = mix(sc.floor, [1.0; 3], 0.3);
    let outside = move |p: V3| {
        let q = [0, 1, 2].map(|i| (p[i] - sc.room.0[i]).abs() - sc.room.1[i]);
        if q.iter().all(|v| *v <= 0.0) { 0.0 } else { len(q.map(|v| v.max(0.0))) }
    };
    let map = move |p: V3| -> Hit {
        let far = outside(p);
        if far > 0.12 { (far, 0) } else { (sc.map)(p) }
    };
    // Whether a line passes through the box at all.
    let meets = move |p: V3, d: V3, spare: f32| {
        let (mut low, mut high) = (0.0f32, f32::MAX);
        for i in 0..3 {
            let k = 1.0 / if d[i].abs() < 1e-6 { 1e-6 } else { d[i] };
            let (a, b) = ((sc.room.0[i] - sc.room.1[i] - spare - p[i]) * k, (sc.room.0[i] + sc.room.1[i] + spare - p[i]) * k);
            (low, high) = (low.max(a.min(b)), high.min(a.max(b)));
        }
        low <= high
    };
    Box::new(move |x, y| {
        let (u, v) = ((x - a / 2.0) * 2.0 * sc.zoom, (0.5 - y) * 2.0 * sc.zoom);
        let ray = norm([0, 1, 2].map(|i| ahead[i] + side[i] * u + up[i] * v));
        let back = mix(sc.floor, sky, smooth(-0.1, 0.45, ray[1]));
        // Where the ray meets the floor, and whether something stands in front of it.
        let ground = if ray[1] < -1e-3 { -sc.eye[1] / ray[1] } else { 60.0 };
        let end = ground.min(24.0);
        let (mut t, mut hit) = (0.0, None);
        for _ in 0..if meets(sc.eye, ray, 0.12) { 110 } else { 0 } {
            let p = add(sc.eye, mul(ray, t));
            let (d, m) = map(p);
            if d < 0.0012 * t.max(1.0) {
                hit = Some(m);
                break;
            }
            t += d.max(0.001);
            if t > end {
                break;
            }
        }
        if hit.is_none() && ground >= 24.0 {
            return back;
        }
        let p = add(sc.eye, mul(ray, if hit.is_some() { t } else { ground }));
        let n = if hit.is_some() {
            let e = 0.002;
            let d = |x: f32, y: f32, z: f32| map([p[0] + x, p[1] + y, p[2] + z]).0;
            norm([d(e, 0.0, 0.0) - d(-e, 0.0, 0.0), d(0.0, e, 0.0) - d(0.0, -e, 0.0), d(0.0, 0.0, e) - d(0.0, 0.0, -e)])
        } else {
            [0.0, 1.0, 0.0]
        };
        // Soft shadow of the sun, and less light in corners.
        let (mut shadow, mut s) = (1.0f32, 0.05);
        for _ in 0..if meets(p, sun, 0.55) { 34 } else { 0 } {
            let d = map(add(p, add(mul(n, 0.022), mul(sun, s)))).0;
            shadow = shadow.min(0.5 + 0.5 * d / (0.09 * s));
            if shadow <= 0.0 || s > 7.0 {
                break;
            }
            s += d.clamp(0.025, 0.4);
        }
        let shadow = smooth(0.0, 1.0, shadow);
        let mut open = 1.0;
        for (i, k) in [0.06f32, 0.16, 0.34, 0.6].into_iter().enumerate() {
            let d = map(add(p, mul(n, k))).0.min(p[1] + n[1] * k + if hit.is_some() { 0.0 } else { 9.0 });
            open -= (k - d).max(0.0) * [1.1, 0.8, 0.5, 0.28][i];
        }
        let open = open.clamp(0.25, 1.0);
        let Some(m) = hit else {
            let far = smooth(7.0, 17.0, ground);
            let lit = 0.60 + 0.42 * shadow;
            return mix(mul(sc.floor, lit * (0.55 + 0.45 * open)), back, far);
        };
        let skin = sc.skin[m];
        let color = (sc.look)(m, p, skin.color);
        let key = dot(n, sun).max(0.0) * shadow;
        let fill = 0.5 + 0.5 * n[1];
        let bounce = (0.5 - 0.5 * n[1]) * 0.28;
        let light = add(add(mul([1.0, 0.97, 0.92], 0.8 * key), mul(mix([1.0; 3], sky, 0.35), 0.5 * fill * open)), mul(sc.floor, bounce * open));
        let mut c = [0, 1, 2].map(|i| color[i] * light[i]);
        let half = norm(sub(sun, ray));
        c = add(c, mul([1.0; 3], dot(n, half).max(0.0).powf(20.0 + 160.0 * skin.gloss) * skin.gloss * 0.75 * shadow));
        let edge = (1.0 + dot(n, ray)).clamp(0.0, 1.0).powi(3);
        let mirror = sub(ray, mul(n, 2.0 * dot(ray, n)));
        // A bright window in the studio that glossy things reflect.
        let window = smooth(0.35, 0.6, mirror[0]) * smooth(1.0, 0.8, mirror[0]) * smooth(-0.05, 0.1, mirror[1]) * smooth(0.8, 0.6, mirror[1]);
        c = mix(c, mix(sky, [1.0; 3], 0.4), (edge * 0.5 + 0.02 + window * 0.16) * skin.gloss * open);
        c.map(|v| v.clamp(0.0, 1.0).powf(0.93))
    })
}
