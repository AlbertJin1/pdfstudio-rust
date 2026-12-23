//! Outlines of shapes, lines and frames.

use serde::{Deserialize, Serialize};

use super::P;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Seg {
    Move(P),
    Line(P),
    Curve(P, P, P),
    Close,
}

pub type Path = Vec<Seg>;

macro_rules! shapes {
    ($($name:ident $label:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
        pub enum ShapeKind {
            #[default]
            $($name,)*
        }
        impl ShapeKind {
            pub const ALL: &'static [ShapeKind] = &[$(ShapeKind::$name,)*];
            pub fn label(self) -> &'static str {
                match self { $(ShapeKind::$name => $label,)* }
            }
        }
    };
}

shapes! {
    Rect "Rectangle",
    Ellipse "Circle",
    Triangle "Triangle",
    RightTriangle "Right triangle",
    Diamond "Diamond",
    Pentagon "Pentagon",
    Hexagon "Hexagon",
    Octagon "Octagon",
    Parallelogram "Parallelogram",
    Trapezoid "Trapezoid",
    Star4 "Star, 4 points",
    Star5 "Star",
    Star6 "Star, 6 points",
    Burst "Burst",
    Heart "Heart",
    Cross "Cross",
    ArrowRight "Arrow",
    ArrowLeft "Arrow left",
    ArrowUp "Arrow up",
    ArrowDown "Arrow down",
    ArrowBoth "Double arrow",
    Chevron "Chevron",
    Step "Process step",
    Bubble "Speech bubble",
    RoundBubble "Round speech bubble",
    Cloud "Cloud",
    HalfCircle "Half circle",
    Quarter "Quarter circle",
    Ring "Ring",
    Arch "Arch",
    Drop "Drop",
    Blob "Blob",
    Wave "Wave",
    Ribbon "Ribbon",
    Ticket "Ticket",
    Leaf "Leaf",
    Squircle "Soft square",
    Pill "Pill",
    CutCorners "Cut corners",
    Page "Page",
    Heptagon "Heptagon",
    Decagon "Decagon",
    Star8 "Star, 8 points",
    Star12 "Star, 12 points",
    Seal "Seal",
    Shout "Shout",
    Flower "Flower",
    Clover "Clover",
    Badge "Badge",
    Sun "Sun",
    Moon "Moon",
    Lightning "Lightning",
    Gear "Gear",
    Shield "Shield",
    Flag "Flag",
    Bookmark "Bookmark",
    Tag "Price tag",
    Stamp "Stamp",
    TornPaper "Torn paper",
    Document "Document",
    Folder "Folder",
    Banner "Banner",
    Crown "Crown",
    Pin "Map pin",
    Check "Check mark",
    Cube "Cube",
    Cylinder "Cylinder",
    Frame "Frame",
    Corner "Corner",
    LShape "L shape",
    Pie "Pie",
    Egg "Egg",
    Hourglass "Hourglass",
    Funnel "Funnel",
    Plus "Plus",
    Minus "Minus",
    Times "Times",
    Divide "Divide",
    Equals "Equals",
    BracketLeft "Bracket left",
    BracketRight "Bracket right",
    BraceLeft "Brace left",
    BraceRight "Brace right",
    ArrowTurn "Bent arrow",
    UTurn "U-turn arrow",
    ArrowCircle "Circular arrow",
    Thought "Thought bubble",
    Label "Label with pointer",
    Splash "Splash",
}

impl ShapeKind {
    pub const GROUPS: [&'static str; 5] = ["Basic", "Stars and badges", "Arrows", "Bubbles and labels", "Symbols"];

    /// Index of the group it is listed in.
    pub fn group(self) -> usize {
        use ShapeKind::*;
        match self {
            Star4 | Star5 | Star6 | Star8 | Star12 | Burst | Seal | Shout | Flower | Clover | Badge | Splash | Sun => 1,
            ArrowRight | ArrowLeft | ArrowUp | ArrowDown | ArrowBoth | Chevron | Step | ArrowTurn | UTurn | ArrowCircle => 2,
            Bubble | RoundBubble | Cloud | Thought | Label | Ribbon | Banner | Ticket | Tag | Bookmark | Stamp | TornPaper | Document | Folder | Flag => 3,
            Heart | Cross | Drop | Moon | Lightning | Gear | Shield | Crown | Pin | Check | Hourglass | Funnel | Plus | Minus | Times | Divide | Equals | BracketLeft | BracketRight | BraceLeft | BraceRight | Leaf => 4,
            _ => 0,
        }
    }

    /// Width and height a new one gets, compared with a square.
    pub fn proportions(self) -> [f32; 2] {
        use ShapeKind::*;
        match self {
            ArrowRight | ArrowLeft | ArrowBoth | Step | Bubble | RoundBubble | Cloud | Parallelogram | Trapezoid | Thought | Ticket | Ribbon | Flag | Document => [1.33, 0.8],
            Pill | Tag | Label | Banner => [1.5, 0.55],
            BracketLeft | BracketRight | BraceLeft | BraceRight => [0.25, 1.2],
            Bookmark | Pin | Shield | Egg | Page | Hourglass | Lightning => [0.8, 1.0],
            Crown => [1.1, 0.75],
            _ => [1.0, 1.0],
        }
    }
}

const K: f32 = 0.552_284_8;

fn polygon(points: &[P]) -> Path {
    let mut out: Path = points.iter().enumerate().map(|(i, p)| if i == 0 { Seg::Move(*p) } else { Seg::Line(*p) }).collect();
    out.push(Seg::Close);
    out
}

/// Corners on an ellipse, starting at the top. Every second one lies further in when `inner` is below 1.
fn star(n: usize, inner: f32) -> Path {
    let points = if inner < 1.0 { n * 2 } else { n };
    let raw: Vec<P> = (0..points)
        .map(|i| {
            let (s, c) = (i as f32 / points as f32 * std::f32::consts::TAU).sin_cos();
            let r = if i % 2 == 1 && inner < 1.0 { inner } else { 1.0 };
            [s * r, -c * r]
        })
        .collect();
    // Fills the whole box.
    let b = super::bounds_of(&raw);
    polygon(&raw.iter().map(|p| [(p[0] - b[0]) / (b[2] - b[0]), (p[1] - b[1]) / (b[3] - b[1])]).collect::<Vec<_>>())
}

pub fn ellipse(x: f32, y: f32, w: f32, h: f32, reverse: bool) -> Path {
    let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0 * if reverse { -1.0 } else { 1.0 });
    let at = |a: f32, b: f32| [cx + a * rx, cy + b * ry];
    vec![Seg::Move(at(0.0, -1.0)), Seg::Curve(at(K, -1.0), at(1.0, -K), at(1.0, 0.0)), Seg::Curve(at(1.0, K), at(K, 1.0), at(0.0, 1.0)), Seg::Curve(at(-K, 1.0), at(-1.0, K), at(-1.0, 0.0)), Seg::Curve(at(-1.0, -K), at(-K, -1.0), at(0.0, -1.0)), Seg::Close]
}

pub fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let r = r.min(w / 2.0).min(h / 2.0);
    if r <= 0.01 {
        return polygon(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
    }
    let (a, b, k) = (x + w, y + h, r * (1.0 - K));
    vec![
        Seg::Move([x + r, y]),
        Seg::Line([a - r, y]),
        Seg::Curve([a - k, y], [a, y + k], [a, y + r]),
        Seg::Line([a, b - r]),
        Seg::Curve([a, b - k], [a - k, b], [a - r, b]),
        Seg::Line([x + r, b]),
        Seg::Curve([x + k, b], [x, b - k], [x, b - r]),
        Seg::Line([x, y + r]),
        Seg::Curve([x, y + k], [x + k, y], [x + r, y]),
        Seg::Close,
    ]
}

/// A pie slice or, with an inner radius, a part of a ring. Angles in turns, from the top.
pub fn sector(c: P, r: f32, inner: f32, from: f32, to: f32) -> Path {
    let mut out = Path::new();
    let mut arc = |r: f32, a: f32, b: f32, first: bool| {
        let n = ((b - a).abs() * 8.0).ceil().max(1.0) as usize;
        let at = |t: f32| (t * std::f32::consts::TAU).sin_cos();
        let step = (b - a) / n as f32;
        let k = 4.0 / 3.0 * (step * std::f32::consts::TAU / 4.0).tan() * r;
        for i in 0..n {
            let ((s0, c0), (s1, c1)) = (at(a + step * i as f32), at(a + step * (i + 1) as f32));
            let (p0, p1) = ([c[0] + s0 * r, c[1] - c0 * r], [c[0] + s1 * r, c[1] - c1 * r]);
            if i == 0 {
                out.push(if first { Seg::Move(p0) } else { Seg::Line(p0) });
            }
            out.push(Seg::Curve([p0[0] + c0 * k, p0[1] + s0 * k], [p1[0] - c1 * k, p1[1] - s1 * k], p1));
        }
    };
    arc(r, from, to, true);
    if inner > 0.0 {
        arc(inner, to, from, false);
    } else if to - from < 0.9999 {
        out.push(Seg::Line(c));
    }
    out.push(Seg::Close);
    out
}

/// Path data with the absolute commands M, L, C and Z.
fn data(text: &str) -> Path {
    let mut out = Path::new();
    let mut words = text.split_whitespace();
    while let Some(command) = words.next() {
        let mut p = || {
            let mut n = || words.next().and_then(|w| w.parse().ok()).unwrap_or(0.0);
            [n(), n()]
        };
        out.push(match command {
            "M" => Seg::Move(p()),
            "L" => Seg::Line(p()),
            "C" => Seg::Curve(p(), p(), p()),
            _ => Seg::Close,
        });
    }
    out
}

pub fn map(path: &[Seg], f: impl Fn(P) -> P) -> Path {
    path.iter()
        .map(|s| match *s {
            Seg::Move(p) => Seg::Move(f(p)),
            Seg::Line(p) => Seg::Line(f(p)),
            Seg::Curve(a, b, c) => Seg::Curve(f(a), f(b), f(c)),
            Seg::Close => Seg::Close,
        })
        .collect()
}

/// Stretches a path until it fills the unit box.
fn fit(path: &[Seg]) -> Path {
    let points: Vec<P> = flatten(path, 1e-5).into_iter().flat_map(|l| l.0).collect();
    let b = super::bounds_of(&points);
    map(path, |p| [(p[0] - b[0]) / (b[2] - b[0]), (p[1] - b[1]) / (b[3] - b[1])])
}

/// Round leaves around a middle: how many, where they meet and how far they reach.
fn petals(n: usize, inner: f32, outer: f32) -> Path {
    let at = |i: usize, r: f32| {
        let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
        [s * r, -c * r]
    };
    let mut out = vec![Seg::Move(at(0, inner))];
    out.extend((0..n).map(|i| Seg::Curve(at(i, outer), at(i + 1, outer), at(i + 1, inner))));
    out.push(Seg::Close);
    fit(&out)
}

/// A soft closed line through points.
fn smooth(points: &[P]) -> Path {
    let n = points.len();
    let mut out = vec![Seg::Move(points[0])];
    for i in 0..n {
        let (a, b, c, d) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n], points[(i + 2) % n]);
        out.push(Seg::Curve([b[0] + (c[0] - a[0]) / 6.0, b[1] + (c[1] - a[1]) / 6.0], [c[0] - (d[0] - b[0]) / 6.0, c[1] - (d[1] - b[1]) / 6.0], c));
    }
    out.push(Seg::Close);
    fit(&out)
}

fn mirrored(path: Path) -> Path {
    map(&path, |p| [1.0 - p[0], p[1]])
}

/// Outline of a shape in a box of a size.
pub fn outline(kind: ShapeKind, w: f32, h: f32, radius: f32) -> Path {
    use ShapeKind::*;
    // Tips of arrows keep their proportions when the shape gets longer.
    let tip = (h * 0.5).min(w * 0.5) / w.max(0.01);
    let tip_v = (w * 0.5).min(h * 0.5) / h.max(0.01);
    let unit = match kind {
        Rect => return round_rect(0.0, 0.0, w, h, radius),
        Ellipse => return ellipse(0.0, 0.0, w, h, false),
        Bubble => {
            let r = radius.max(h.min(w) * 0.08).min(h * 0.35).min(w * 0.2);
            let (b, k) = (h * 0.8, r * (1.0 - K));
            return vec![
                Seg::Move([r, 0.0]),
                Seg::Line([w - r, 0.0]),
                Seg::Curve([w - k, 0.0], [w, k], [w, r]),
                Seg::Line([w, b - r]),
                Seg::Curve([w, b - k], [w - k, b], [w - r, b]),
                Seg::Line([w * 0.42, b]),
                Seg::Line([w * 0.22, h]),
                Seg::Line([w * 0.25, b]),
                Seg::Line([r, b]),
                Seg::Curve([k, b], [0.0, b - k], [0.0, b - r]),
                Seg::Line([0.0, r]),
                Seg::Curve([0.0, k], [k, 0.0], [r, 0.0]),
                Seg::Close,
            ];
        }
        Ticket => {
            let r = (h * 0.16).min(w * 0.2);
            let k = r * K;
            let m = h / 2.0;
            return vec![
                Seg::Move([0.0, 0.0]),
                Seg::Line([w, 0.0]),
                Seg::Line([w, m - r]),
                Seg::Curve([w - k, m - r], [w - r, m - k], [w - r, m]),
                Seg::Curve([w - r, m + k], [w - k, m + r], [w, m + r]),
                Seg::Line([w, h]),
                Seg::Line([0.0, h]),
                Seg::Line([0.0, m + r]),
                Seg::Curve([k, m + r], [r, m + k], [r, m]),
                Seg::Curve([r, m - k], [k, m - r], [0.0, m - r]),
                Seg::Close,
            ];
        }
        Ring => {
            let t = w.min(h) * 0.2;
            let mut out = ellipse(0.0, 0.0, w, h, false);
            out.extend(ellipse(t, t, w - 2.0 * t, h - 2.0 * t, true));
            return out;
        }
        Triangle => polygon(&[[0.5, 0.0], [1.0, 1.0], [0.0, 1.0]]),
        RightTriangle => polygon(&[[0.0, 0.0], [1.0, 1.0], [0.0, 1.0]]),
        Diamond => polygon(&[[0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 0.5]]),
        Pentagon => star(5, 1.0),
        Hexagon => polygon(&[[0.25, 0.0], [0.75, 0.0], [1.0, 0.5], [0.75, 1.0], [0.25, 1.0], [0.0, 0.5]]),
        Octagon => polygon(&[[0.29, 0.0], [0.71, 0.0], [1.0, 0.29], [1.0, 0.71], [0.71, 1.0], [0.29, 1.0], [0.0, 0.71], [0.0, 0.29]]),
        Parallelogram => polygon(&[[0.22, 0.0], [1.0, 0.0], [0.78, 1.0], [0.0, 1.0]]),
        Trapezoid => polygon(&[[0.2, 0.0], [0.8, 0.0], [1.0, 1.0], [0.0, 1.0]]),
        Star4 => star(4, 0.38),
        Star5 => star(5, 0.4),
        Star6 => star(6, 0.58),
        Burst => star(16, 0.82),
        Heart => data("M 0.5 1 C 0.36 0.86 0 0.63 0 0.29 C 0 0.12 0.13 0 0.28 0 C 0.38 0 0.46 0.05 0.5 0.13 C 0.54 0.05 0.62 0 0.72 0 C 0.87 0 1 0.12 1 0.29 C 1 0.63 0.64 0.86 0.5 1 Z"),
        Cross => polygon(&[[0.33, 0.0], [0.67, 0.0], [0.67, 0.33], [1.0, 0.33], [1.0, 0.67], [0.67, 0.67], [0.67, 1.0], [0.33, 1.0], [0.33, 0.67], [0.0, 0.67], [0.0, 0.33], [0.33, 0.33]]),
        ArrowRight => polygon(&[[0.0, 0.28], [1.0 - tip, 0.28], [1.0 - tip, 0.0], [1.0, 0.5], [1.0 - tip, 1.0], [1.0 - tip, 0.72], [0.0, 0.72]]),
        ArrowLeft => polygon(&[[1.0, 0.72], [tip, 0.72], [tip, 1.0], [0.0, 0.5], [tip, 0.0], [tip, 0.28], [1.0, 0.28]]),
        ArrowUp => polygon(&[[0.28, 1.0], [0.28, tip_v], [0.0, tip_v], [0.5, 0.0], [1.0, tip_v], [0.72, tip_v], [0.72, 1.0]]),
        ArrowDown => polygon(&[[0.72, 0.0], [0.72, 1.0 - tip_v], [1.0, 1.0 - tip_v], [0.5, 1.0], [0.0, 1.0 - tip_v], [0.28, 1.0 - tip_v], [0.28, 0.0]]),
        ArrowBoth => polygon(&[[0.0, 0.5], [tip, 0.0], [tip, 0.28], [1.0 - tip, 0.28], [1.0 - tip, 0.0], [1.0, 0.5], [1.0 - tip, 1.0], [1.0 - tip, 0.72], [tip, 0.72], [tip, 1.0]]),
        Chevron => polygon(&[[0.0, 0.0], [0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 1.0], [0.5, 0.5]]),
        Step => polygon(&[[0.0, 0.0], [1.0 - tip * 0.6, 0.0], [1.0, 0.5], [1.0 - tip * 0.6, 1.0], [0.0, 1.0], [tip * 0.6, 0.5]]),
        RoundBubble => data("M 0.5 0 C 0.78 0 1 0.18 1 0.42 C 1 0.66 0.78 0.84 0.5 0.84 C 0.44 0.84 0.38 0.83 0.33 0.82 L 0.12 1 L 0.16 0.73 C 0.06 0.65 0 0.54 0 0.42 C 0 0.18 0.22 0 0.5 0 Z"),
        Cloud => data("M 0.25 1 C 0.1 1 0 0.88 0 0.73 C 0 0.6 0.08 0.49 0.19 0.46 C 0.18 0.2 0.32 0 0.52 0 C 0.68 0 0.79 0.12 0.82 0.31 C 0.93 0.35 1 0.49 1 0.65 C 1 0.85 0.89 1 0.76 1 Z"),
        HalfCircle => data("M 0 1 C 0 0.448 0.224 0 0.5 0 C 0.776 0 1 0.448 1 1 Z"),
        Quarter => data("M 0 0 C 0.552 0 1 0.448 1 1 L 0 1 Z"),
        Arch => {
            let r = (w / 2.0).min(h) / h.max(0.01);
            let k = r * (1.0 - K);
            vec![Seg::Move([0.0, 1.0]), Seg::Line([0.0, r]), Seg::Curve([0.0, k], [0.224, 0.0], [0.5, 0.0]), Seg::Curve([0.776, 0.0], [1.0, k], [1.0, r]), Seg::Line([1.0, 1.0]), Seg::Close]
        }
        Drop => data("M 0.5 0 C 0.62 0.2 1 0.42 1 0.66 C 1 0.85 0.78 1 0.5 1 C 0.22 1 0 0.85 0 0.66 C 0 0.42 0.38 0.2 0.5 0 Z"),
        Blob => data("M 0.56 0.01 C 0.76 0.03 0.93 0.16 0.98 0.36 C 1.04 0.6 0.95 0.86 0.72 0.96 C 0.52 1.04 0.27 0.99 0.12 0.83 C -0.03 0.66 -0.02 0.45 0.09 0.27 C 0.2 0.1 0.36 -0.02 0.56 0.01 Z"),
        Wave => data("M 0 0.25 C 0.17 0 0.33 0 0.5 0.18 C 0.67 0.36 0.83 0.36 1 0.12 L 1 1 L 0 1 Z"),
        Ribbon => polygon(&[[0.0, 0.0], [1.0, 0.0], [0.9, 0.5], [1.0, 1.0], [0.0, 1.0], [0.1, 0.5]]),
        Leaf => data("M 0 0 L 0.5 0 C 0.776 0 1 0.224 1 0.5 L 1 1 L 0.5 1 C 0.224 1 0 0.776 0 0.5 Z"),
        Pill => return round_rect(0.0, 0.0, w, h, w.min(h) / 2.0),
        CutCorners => {
            let c = w.min(h) * 0.18;
            return polygon(&[[c, 0.0], [w - c, 0.0], [w, c], [w, h - c], [w - c, h], [c, h], [0.0, h - c], [0.0, c]]);
        }
        Page => {
            let c = w.min(h) * 0.24;
            let mut out = polygon(&[[0.0, 0.0], [w - c * 1.12, 0.0], [w - c * 1.12, c * 1.12], [w, c * 1.12], [w, h], [0.0, h]]);
            out.extend(polygon(&[[w - c, 0.0], [w, c], [w - c, c]]));
            return out;
        }
        Tag => {
            let c = (h * 0.5).min(w * 0.4);
            let r = h.min(w) * 0.09;
            let mut out = polygon(&[[c, 0.0], [w, 0.0], [w, h], [c, h], [0.0, h / 2.0]]);
            out.extend(ellipse(c * 0.95 - r, h / 2.0 - r, r * 2.0, r * 2.0, true));
            return out;
        }
        Stamp => {
            let r = w.min(h) * 0.045;
            let mut out = vec![Seg::Move([0.0, 0.0])];
            // Bites along each side: start, direction and length.
            for (from, d, length) in [([0.0, 0.0], [1.0, 0.0], w), ([w, 0.0], [0.0, 1.0], h), ([w, h], [-1.0, 0.0], w), ([0.0, h], [0.0, -1.0], h)] {
                let n = (length / (r * 3.4)).round().max(1.0);
                let inward = [-d[1], d[0]];
                for i in 0..n as usize {
                    let middle = length * (i as f32 + 0.5) / n;
                    let at = |along: f32, deep: f32| [0, 1].map(|x| from[x] + d[x] * (middle + along * r) + inward[x] * deep * r);
                    out.extend([Seg::Line(at(-1.0, 0.0)), Seg::Curve(at(-1.0, K), at(-K, 1.0), at(0.0, 1.0)), Seg::Curve(at(K, 1.0), at(1.0, K), at(1.0, 0.0))]);
                }
                out.push(Seg::Line([from[0] + d[0] * length, from[1] + d[1] * length]));
            }
            out.push(Seg::Close);
            return out;
        }
        Frame => {
            let t = w.min(h) * 0.12;
            let mut out = polygon(&[[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]);
            out.extend(polygon(&[[t, t], [t, h - t], [w - t, h - t], [w - t, t]]));
            return out;
        }
        Corner => {
            let t = w.min(h) * 0.24;
            return polygon(&[[0.0, 0.0], [w, 0.0], [w - t, t], [t, t], [t, h - t], [0.0, h]]);
        }
        BracketLeft | BracketRight => {
            let (t, s) = ((w * 0.34).min(h * 0.1), if kind == BracketLeft { 0.0 } else { w });
            let x = |v: f32| (s - v).abs();
            return polygon(&[[x(0.0), 0.0], [x(w), 0.0], [x(w), t], [x(t), t], [x(t), h - t], [x(w), h - t], [x(w), h], [x(0.0), h]]);
        }
        Label => {
            let (t, r) = ((h * 0.22).min(w * 0.12), if radius > 0.0 { radius } else { h * 0.14 }.min(h * 0.38).min(w * 0.25));
            let mut out = round_rect(0.0, 0.0, w, h - t, r);
            // The pointer sits in the lower edge.
            let at = out.iter().rposition(|s| matches!(s, Seg::Line(p) if p[1] >= h - t - 0.01 && p[0] <= r + 0.01)).unwrap_or(0);
            out.splice(at..at, [Seg::Line([w / 2.0 + t, h - t]), Seg::Line([w / 2.0, h]), Seg::Line([w / 2.0 - t, h - t])]);
            return out;
        }
        Squircle => data("M 0.5 0 C 0.9 0 1 0.1 1 0.5 C 1 0.9 0.9 1 0.5 1 C 0.1 1 0 0.9 0 0.5 C 0 0.1 0.1 0 0.5 0 Z"),
        Heptagon => star(7, 1.0),
        Decagon => star(10, 1.0),
        Star8 => star(8, 0.6),
        Star12 => star(12, 0.72),
        Seal => star(24, 0.88),
        Shout => fit(&polygon(&[
            [0.5, 0.18], [0.62, 0.0], [0.66, 0.17], [0.84, 0.06], [0.81, 0.26], [1.0, 0.27], [0.87, 0.44], [1.0, 0.6], [0.83, 0.63], [0.88, 0.84], [0.68, 0.77], [0.6, 1.0], [0.47, 0.81], [0.3, 0.95], [0.29, 0.75], [0.07, 0.8], [0.18, 0.6], [0.0, 0.5], [0.17, 0.4], [0.03, 0.19], [0.26, 0.24], [0.3, 0.05],
        ])),
        Flower => petals(6, 0.55, 1.3),
        Clover => petals(4, 0.22, 1.5),
        Badge => petals(14, 0.9, 1.12),
        Sun => {
            let at = |a: f32, r: f32| {
                let (s, c) = (a / 10.0 * std::f32::consts::TAU).sin_cos();
                [0.5 + s * r, 0.5 - c * r]
            };
            let mut out = ellipse(0.25, 0.25, 0.5, 0.5, false);
            (0..10).for_each(|i| out.extend(polygon(&[at(i as f32, 0.52), at(i as f32 + 0.3, 0.32), at(i as f32 - 0.3, 0.32)])));
            fit(&out)
        }
        Moon => data("M 1 0.9 C 0.87 0.97 0.75 1 0.62 1 C 0.28 1 0 0.78 0 0.5 C 0 0.22 0.28 0 0.62 0 C 0.75 0 0.87 0.03 1 0.1 C 0.72 0.16 0.52 0.31 0.52 0.5 C 0.52 0.69 0.72 0.84 1 0.9 Z"),
        Lightning => fit(&polygon(&[[0.62, 0.0], [0.12, 0.56], [0.45, 0.56], [0.32, 1.0], [0.88, 0.38], [0.54, 0.38], [0.78, 0.0]])),
        Gear => {
            let at = |a: f32, r: f32| {
                let (s, c) = (a / 8.0 * std::f32::consts::TAU).sin_cos();
                [s * r, -c * r]
            };
            let mut out = polygon(&(0..8).flat_map(|i| [(-0.3, 0.76), (-0.18, 1.0), (0.18, 1.0), (0.3, 0.76)].map(|(d, r)| at(i as f32 + d, r))).collect::<Vec<_>>());
            out.extend(ellipse(-0.34, -0.34, 0.68, 0.68, true));
            fit(&out)
        }
        Shield => data("M 0.5 0 C 0.64 0.09 0.82 0.14 1 0.14 L 1 0.5 C 1 0.76 0.78 0.92 0.5 1 C 0.22 0.92 0 0.76 0 0.5 L 0 0.14 C 0.18 0.14 0.36 0.09 0.5 0 Z"),
        Flag => data("M 0 0.1 C 0.17 -0.03 0.33 -0.03 0.5 0.1 C 0.67 0.23 0.83 0.23 1 0.1 L 1 0.9 C 0.83 1.03 0.67 1.03 0.5 0.9 C 0.33 0.77 0.17 0.77 0 0.9 Z"),
        Bookmark => polygon(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.5, 0.78], [0.0, 1.0]]),
        TornPaper => polygon(&[
            [0.0, 0.0], [1.0, 0.0], [1.0, 0.9], [0.95, 0.94], [0.9, 0.89], [0.84, 0.97], [0.78, 0.91], [0.71, 0.96], [0.66, 0.9], [0.59, 1.0], [0.53, 0.92], [0.46, 0.97], [0.4, 0.89], [0.33, 0.95], [0.27, 0.91], [0.2, 0.99], [0.13, 0.9], [0.07, 0.95], [0.0, 0.91],
        ]),
        Document => data("M 0 0 L 1 0 L 1 0.84 C 0.75 0.7 0.62 0.8 0.5 0.88 C 0.35 1.02 0.15 1.02 0 0.9 Z"),
        Folder => data("M 0.06 0 L 0.34 0 C 0.4 0 0.42 0.14 0.48 0.14 L 0.94 0.14 C 0.98 0.14 1 0.17 1 0.22 L 1 0.92 C 1 0.97 0.98 1 0.94 1 L 0.06 1 C 0.02 1 0 0.97 0 0.92 L 0 0.08 C 0 0.03 0.02 0 0.06 0 Z"),
        Banner => {
            let mut out = polygon(&[[0.15, 0.0], [0.85, 0.0], [0.85, 0.8], [0.15, 0.8]]);
            out.extend(polygon(&[[0.0, 0.2], [0.135, 0.2], [0.135, 1.0], [0.0, 1.0], [0.06, 0.6]]));
            out.extend(polygon(&[[1.0, 0.2], [0.94, 0.6], [1.0, 1.0], [0.865, 1.0], [0.865, 0.2]]));
            out
        }
        Crown => polygon(&[[0.0, 1.0], [0.0, 0.2], [0.27, 0.55], [0.5, 0.0], [0.73, 0.55], [1.0, 0.2], [1.0, 1.0]]),
        Pin => {
            let mut out = data("M 0.5 1 C 0.38 0.8 0 0.62 0 0.36 C 0 0.16 0.22 0 0.5 0 C 0.78 0 1 0.16 1 0.36 C 1 0.62 0.62 0.8 0.5 1 Z");
            out.extend(ellipse(0.31, 0.21, 0.38, 0.3, true));
            out
        }
        Check => fit(&polygon(&[[0.0, 0.55], [0.14, 0.4], [0.36, 0.63], [0.86, 0.1], [1.0, 0.24], [0.36, 0.93]])),
        Cube => {
            let mut out = polygon(&[[0.5, 0.0], [0.98, 0.24], [0.5, 0.48], [0.02, 0.24]]);
            out.extend(polygon(&[[0.0, 0.27], [0.485, 0.515], [0.485, 1.0], [0.0, 0.755]]));
            out.extend(polygon(&[[1.0, 0.27], [1.0, 0.755], [0.515, 1.0], [0.515, 0.515]]));
            out
        }
        Cylinder => {
            let mut out = ellipse(0.0, 0.0, 1.0, 0.3, false);
            out.extend(data("M 0 0.2 C 0 0.3 0.22 0.36 0.5 0.36 C 0.78 0.36 1 0.3 1 0.2 L 1 0.85 C 1 0.93 0.78 1 0.5 1 C 0.22 1 0 0.93 0 0.85 Z"));
            out
        }
        LShape => polygon(&[[0.0, 0.0], [0.38, 0.0], [0.38, 0.62], [1.0, 0.62], [1.0, 1.0], [0.0, 1.0]]),
        Pie => sector([0.5, 0.5], 0.5, 0.0, 0.25, 1.0),
        Egg => data("M 0.5 0 C 0.76 0 1 0.36 1 0.62 C 1 0.86 0.78 1 0.5 1 C 0.22 1 0 0.86 0 0.62 C 0 0.36 0.24 0 0.5 0 Z"),
        Hourglass => polygon(&[[0.0, 0.0], [1.0, 0.0], [0.56, 0.5], [1.0, 1.0], [0.0, 1.0], [0.44, 0.5]]),
        Funnel => polygon(&[[0.0, 0.0], [1.0, 0.0], [0.62, 0.52], [0.62, 0.86], [0.38, 1.0], [0.38, 0.52]]),
        Plus => polygon(&[[0.41, 0.0], [0.59, 0.0], [0.59, 0.41], [1.0, 0.41], [1.0, 0.59], [0.59, 0.59], [0.59, 1.0], [0.41, 1.0], [0.41, 0.59], [0.0, 0.59], [0.0, 0.41], [0.41, 0.41]]),
        Minus => polygon(&[[0.0, 0.41], [1.0, 0.41], [1.0, 0.59], [0.0, 0.59]]),
        Times => polygon(&[[0.13, 0.0], [0.5, 0.37], [0.87, 0.0], [1.0, 0.13], [0.63, 0.5], [1.0, 0.87], [0.87, 1.0], [0.5, 0.63], [0.13, 1.0], [0.0, 0.87], [0.37, 0.5], [0.0, 0.13]]),
        Divide => {
            let mut out = polygon(&[[0.0, 0.41], [1.0, 0.41], [1.0, 0.59], [0.0, 0.59]]);
            out.extend(ellipse(0.39, 0.06, 0.22, 0.22, false));
            out.extend(ellipse(0.39, 0.72, 0.22, 0.22, false));
            out
        }
        Equals => {
            let mut out = polygon(&[[0.0, 0.22], [1.0, 0.22], [1.0, 0.41], [0.0, 0.41]]);
            out.extend(polygon(&[[0.0, 0.59], [1.0, 0.59], [1.0, 0.78], [0.0, 0.78]]));
            out
        }
        BraceLeft | BraceRight => {
            let left = data("M 1 0 C 0.6 0 0.4 0.03 0.4 0.14 L 0.4 0.38 C 0.4 0.45 0.25 0.49 0 0.5 C 0.25 0.51 0.4 0.55 0.4 0.62 L 0.4 0.86 C 0.4 0.97 0.6 1 1 1 L 1 0.95 C 0.8 0.95 0.7 0.92 0.7 0.86 L 0.7 0.62 C 0.7 0.55 0.6 0.51 0.45 0.5 C 0.6 0.49 0.7 0.45 0.7 0.38 L 0.7 0.14 C 0.7 0.08 0.8 0.05 1 0.05 Z");
            if kind == BraceLeft { left } else { mirrored(left) }
        }
        ArrowTurn => data("M 0 1 L 0 0.5 C 0 0.3 0.15 0.15 0.35 0.15 L 0.65 0.15 L 0.65 0 L 1 0.28 L 0.65 0.56 L 0.65 0.41 L 0.38 0.41 C 0.3 0.41 0.26 0.45 0.26 0.53 L 0.26 1 Z"),
        UTurn => data("M 0 1 L 0 0.4 C 0 0.16 0.16 0 0.4 0 C 0.64 0 0.8 0.16 0.8 0.4 L 0.8 0.55 L 1 0.55 L 0.68 1 L 0.36 0.55 L 0.56 0.55 L 0.56 0.4 C 0.56 0.3 0.5 0.24 0.4 0.24 C 0.3 0.24 0.24 0.3 0.24 0.4 L 0.24 1 Z"),
        ArrowCircle => {
            let mut out = sector([0.5, 0.5], 0.42, 0.26, 0.08, 0.82);
            let (s, c) = (0.82 * std::f32::consts::TAU).sin_cos();
            let at = |r: f32, on: f32| [0.5 + s * r + c * on, 0.5 - c * r + s * on];
            out.extend(polygon(&[at(0.54, 0.0), at(0.34, 0.24), at(0.14, 0.0)]));
            fit(&out)
        }
        Thought => {
            let mut out = map(&outline(Cloud, 1.0, 0.76, 0.0), |p| p);
            out.extend(ellipse(0.16, 0.78, 0.12, 0.12, false));
            out.extend(ellipse(0.06, 0.92, 0.07, 0.08, false));
            out
        }
        Splash => {
            const FAR: [f32; 18] = [1.0, 0.62, 0.86, 0.58, 0.98, 0.6, 0.78, 0.55, 1.0, 0.64, 0.84, 0.56, 0.94, 0.62, 0.8, 0.54, 0.96, 0.6];
            smooth(&FAR.iter().enumerate().map(|(i, r)| {
                let (s, c) = (i as f32 / FAR.len() as f32 * std::f32::consts::TAU).sin_cos();
                [s * r, -c * r]
            }).collect::<Vec<_>>())
        }
    };
    map(&unit, |p| [p[0] * w, p[1] * h])
}

/// Straight pieces of a path; true for closed ones.
pub fn flatten(path: &[Seg], tolerance: f32) -> Vec<(Vec<P>, bool)> {
    let mut out: Vec<(Vec<P>, bool)> = Vec::new();
    for seg in path {
        match *seg {
            Seg::Move(p) => out.push((vec![p], false)),
            Seg::Line(p) => {
                if let Some(l) = out.last_mut() {
                    l.0.push(p);
                }
            }
            Seg::Curve(a, b, c) => {
                let Some(l) = out.last_mut() else { continue };
                let p = l.0[l.0.len() - 1];
                let d = |u: P, v: P| (u[0] - v[0]).hypot(u[1] - v[1]);
                let n = ((d(p, a) + d(a, b) + d(b, c)) / tolerance.max(1e-6)).sqrt().ceil().clamp(2.0, 64.0) as usize;
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let u = 1.0 - t;
                    let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    l.0.push([0, 1].map(|x| k[0] * p[x] + k[1] * a[x] + k[2] * b[x] + k[3] * c[x]));
                }
            }
            Seg::Close => {
                if let Some(l) = out.last_mut() {
                    l.1 = true;
                }
            }
        }
    }
    out
}
