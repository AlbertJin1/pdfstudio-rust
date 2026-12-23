//! Opens PowerPoint files as designs: text, shapes, pictures, tables, groups, backgrounds and notes.

use std::collections::HashMap;
use std::io::Cursor;

use anyhow::{Context, Result, bail};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::shape::{Seg, ShapeKind};
use super::text::{Align, List, Run, Style, Text, VAlign};
use super::*;

/// An XML element.
#[derive(Clone, Default, Debug)]
pub(super) struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
    pub text: String,
}

static NONE: Node = Node { name: String::new(), attrs: Vec::new(), kids: Vec::new(), text: String::new() };

impl Node {
    fn get(&self, name: &str) -> Option<&Node> {
        self.kids.iter().find(|k| k.name == name)
    }
    /// Follows names downwards; an empty element when something is missing.
    pub fn at(&self, path: &str) -> &Node {
        path.split('/').try_fold(self, |n, name| n.get(name)).unwrap_or(&NONE)
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == name).map(|a| a.1.as_str())
    }
    pub fn num(&self, name: &str) -> Option<f32> {
        self.attr(name).and_then(|v| v.parse().ok())
    }
    fn on(&self, name: &str) -> Option<bool> {
        self.attr(name).map(|v| v == "1" || v == "true")
    }
    fn is(&self) -> bool {
        !self.name.is_empty()
    }
}

pub(super) fn parse(xml: &[u8]) -> Result<Node> {
    let mut reader = Reader::from_reader(xml);
    let mut stack = vec![Node::default()];
    let mut buf = Vec::new();
    let local = |raw: &[u8]| String::from_utf8_lossy(raw.rsplit(|b| *b == b':').next().unwrap_or(raw)).to_string();
    let open = |e: &BytesStart| Node {
        name: local(e.name().as_ref()),
        // Relationship ids keep their prefix: `r:id` is something else than `id`.
        attrs: e.attributes().flatten().map(|a| (String::from_utf8_lossy(a.key.as_ref()).to_string(), a.unescape_value().map(|v| v.to_string()).unwrap_or_default())).collect(),
        ..Default::default()
    };
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(e) => {
                if stack.len() > 200 {
                    bail!("The file is nested too deeply");
                }
                stack.push(open(&e));
            }
            Event::Empty(e) => {
                let node = open(&e);
                stack.last_mut().expect("root").kids.push(node);
            }
            Event::End(_) => {
                if stack.len() > 1 {
                    let node = stack.pop().expect("checked");
                    stack.last_mut().expect("root").kids.push(node);
                }
            }
            Event::Text(t) => stack.last_mut().expect("root").text.push_str(&String::from_utf8_lossy(&t)),
            Event::GeneralRef(r) => {
                let name = String::from_utf8_lossy(&r).to_string();
                let plain = quick_xml::escape::unescape(&format!("&{name};")).map(|s| s.to_string()).unwrap_or_default();
                stack.last_mut().expect("root").text.push_str(&plain);
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    stack.swap_remove(0).kids.into_iter().next().context("An empty part")
}

type Zip<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

/// Part named by a link from another part.
fn resolve(from: &str, target: &str) -> String {
    if let Some(whole) = target.strip_prefix('/') {
        return whole.into();
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for p in target.split('/') {
        match p {
            ".." => {
                parts.pop();
            }
            "." => {}
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Links of a part: id to (kind, target).
fn links(zip: &mut Zip, part: &str) -> HashMap<String, (String, String)> {
    let (folder, file) = part.rsplit_once('/').unwrap_or(("", part));
    let Some(node) = store::part(zip, &format!("{folder}/_rels/{file}.rels")).ok().and_then(|b| parse(&b).ok()) else { return HashMap::new() };
    node.kids
        .iter()
        .filter_map(|r| {
            let kind = r.attr("Type")?.rsplit('/').next()?.to_string();
            let target = r.attr("Target")?;
            let target = if r.attr("TargetMode") == Some("External") { target.to_string() } else { resolve(part, target) };
            Some((r.attr("Id")?.to_string(), (kind, target)))
        })
        .collect()
}

/// Slide, layout or master.
struct Page {
    node: Node,
    links: HashMap<String, (String, String)>,
}

impl Page {
    fn load(zip: &mut Zip, part: &str) -> Result<Page> {
        Ok(Page { node: parse(&store::part(zip, part)?)?, links: links(zip, part) })
    }
    fn linked(&self, kind: &str) -> Option<String> {
        self.links.values().find(|l| l.0 == kind).map(|l| l.1.clone())
    }
    fn holder(&self, kind: &str, idx: Option<&str>) -> Option<&Node> {
        let shapes = &self.node.at("cSld/spTree").kids;
        let ph = |n: &Node| n.at("nvSpPr/nvPr").get("ph").map(|p| (p.attr("type").unwrap_or("body").to_string(), p.attr("idx").map(String::from)));
        let same = |a: &str, b: &str| a == b || matches!((a, b), ("ctrTitle", "title") | ("title", "ctrTitle") | ("subTitle", "body"));
        shapes.iter().find(|n| idx.is_some() && ph(n).is_some_and(|p| p.1.as_deref() == idx)).or_else(|| shapes.iter().find(|n| ph(n).is_some_and(|p| same(kind, &p.0))))
    }
}

struct Look2 {
    colors: HashMap<String, Rgb>,
    map: HashMap<String, String>,
    fonts: [String; 2],
}

fn hex(v: &str) -> Rgb {
    crate::util::parse_hex_color(v)
}

fn to_hsl(c: Rgb) -> [f32; 3] {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d < 1e-5 {
        return [0.0, 0.0, l];
    }
    let h = if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    [h / 6.0, d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5), l]
}

fn from_hsl([h, s, l]: [f32; 3]) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    [0.0, 8.0, 4.0].map(|n: f32| {
        let k = (n + h * 12.0).rem_euclid(12.0);
        ((l - c / 2.0 * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u8
    })
}

impl Look2 {
    fn load(theme: &Node, master: &Page) -> Look2 {
        let scheme = theme.at("themeElements/clrScheme");
        let colors = scheme.kids.iter().filter_map(|c| c.kids.first().map(|v| (c.name.clone(), hex(v.attr("lastClr").or(v.attr("val")).unwrap_or("000000"))))).collect();
        let map = master.node.at("clrMap").attrs.iter().cloned().collect();
        let font = |tag: &str| theme.at(&format!("themeElements/fontScheme/{tag}/latin")).attr("typeface").filter(|f| !f.is_empty()).unwrap_or("Arial").to_string();
        Look2 { colors, map, fonts: [font("majorFont"), font("minorFont")] }
    }

    fn named(&self, name: &str) -> Option<Rgb> {
        let name = self.map.get(name).map(String::as_str).unwrap_or(name);
        self.colors.get(name).copied()
    }

    /// Colour and strength from an element that contains a colour. `ph` is the colour a theme style is used with.
    fn color(&self, parent: &Node, ph: Option<Rgb>) -> Option<(Rgb, f32)> {
        let c = parent.kids.iter().find(|k| k.name.ends_with("Clr"))?;
        let val = c.attr("val").unwrap_or("");
        let base = match c.name.as_str() {
            "srgbClr" => hex(val),
            "sysClr" => hex(c.attr("lastClr").unwrap_or("000000")),
            "schemeClr" if val == "phClr" => ph?,
            "schemeClr" => self.named(val)?,
            "prstClr" => match val {
                "white" => [255; 3],
                "red" => [255, 0, 0],
                "blue" => [0, 0, 255],
                "green" => [0, 128, 0],
                "yellow" => [255, 255, 0],
                "gray" | "grey" => [128; 3],
                _ => [0; 3],
            },
            _ => return None,
        };
        let (mut rgb, mut alpha) = (base, 1.0);
        for m in &c.kids {
            let v = m.num("val").unwrap_or(100000.0) / 100000.0;
            let mut hsl = to_hsl(rgb);
            match m.name.as_str() {
                "alpha" => alpha = v,
                "lumMod" => hsl[2] *= v,
                "lumOff" => hsl[2] += v,
                "satMod" => hsl[1] = (hsl[1] * v).min(1.0),
                "shade" => rgb = rgb.map(|c| (c as f32 * v) as u8),
                "tint" => rgb = rgb.map(|c| (255.0 - (255.0 - c as f32) * v) as u8),
                _ => {}
            }
            if matches!(m.name.as_str(), "lumMod" | "lumOff" | "satMod") {
                hsl[2] = hsl[2].clamp(0.0, 1.0);
                rgb = from_hsl(hsl);
            }
        }
        Some((rgb, alpha))
    }

    /// Fill described inside an element; none when it says nothing.
    fn fill(&self, n: &Node, ph: Option<Rgb>) -> Option<(Fill, f32)> {
        if n.get("noFill").is_some() {
            return Some((Fill::None, 1.0));
        }
        if let Some(s) = n.get("solidFill") {
            return self.color(s, ph).map(|(c, a)| (Fill::Solid(c), a));
        }
        let ours = n.at("blipFill/blip/extLst/ext/pattern");
        if ours.is() {
            let color = |name: &str| ours.attr(name).and_then(|v| u32::from_str_radix(v, 16).ok()).map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8]);
            let pattern = Pattern::ALL.iter().find(|p| Some(p.2) == ours.attr("prst"))?.0;
            // The longer side of an opened presentation always has 1920 units.
            let size = (ours.num("size")? * 1920.0).clamp(1.0, 1920.0);
            return Some((Fill::Pattern { pattern, ink: color("ink")?, paper: color("paper")?, size }, n.at("blipFill/blip/alphaModFix").num("amt").unwrap_or(100000.0) / 100000.0));
        }
        if let Some(p) = n.get("pattFill") {
            let (ink, a) = self.color(p.at("fgClr"), ph)?;
            let paper = self.color(p.at("bgClr"), ph).map(|c| c.0).unwrap_or([255; 3]);
            let name = p.attr("prst").unwrap_or_default();
            let near = |words: &[&str]| words.iter().any(|w| name.to_lowercase().contains(w));
            let pattern = Pattern::ALL.iter().find(|p| p.2 == name).map(|p| p.0).unwrap_or(if near(&["diag"]) { Pattern::Stripes } else if near(&["horz", "vert"]) { Pattern::Lines } else if near(&["grid", "cross"]) { Pattern::Grid } else if near(&["check", "brick"]) { Pattern::Checks } else { Pattern::Dots });
            return Some((Fill::Pattern { pattern, ink, paper, size: 36.0 }, a));
        }
        let g = n.get("gradFill")?;
        let stops = &g.at("gsLst").kids;
        let (from, a) = self.color(stops.first()?, ph)?;
        let (to, _) = self.color(stops.last()?, ph)?;
        Some((Fill::Gradient { from, to, angle: g.at("lin").num("ang").unwrap_or(0.0) / 60000.0, radial: g.get("path").is_some() }, a))
    }

    fn font(&self, name: &str) -> String {
        let name = match name {
            n if n.starts_with("+mj") => &self.fonts[0],
            n if n.starts_with("+mn") => &self.fonts[1],
            n => n,
        };
        name.to_string()
    }
}

struct Import<'a, 'z> {
    zip: Zip<'z>,
    design: &'a mut Design,
    look: Look2,
    /// Units per EMU.
    k: f32,
    /// Things that could not be taken over.
    lost: usize,
}

/// From the coordinates of a group to the slide: scale and offset.
#[derive(Clone, Copy)]
struct Frame {
    s: P,
    o: P,
    angle: f32,
}

impl Import<'_, '_> {
    /// Position from `xfrm`, in units.
    fn place(&self, x: &Node, f: Frame) -> Option<([f32; 4], f32, [bool; 2])> {
        let (off, ext) = (x.get("off")?, x.get("ext")?);
        let v = [off.num("x")?, off.num("y")?, ext.num("cx")?, ext.num("cy")?];
        let r = [(v[0] * f.s[0] + f.o[0]) * self.k, (v[1] * f.s[1] + f.o[1]) * self.k, v[2] * f.s[0] * self.k, v[3] * f.s[1] * self.k];
        Some((r, x.num("rot").unwrap_or(0.0) / 60000.0 + f.angle, [x.on("flipH").unwrap_or(false), x.on("flipV").unwrap_or(false)]))
    }

    fn asset(&mut self, page: &Page, id: &str) -> String {
        let Some((_, part)) = page.links.get(id) else { return String::new() };
        let added = store::part(&mut self.zip, part).and_then(|b| self.design.add_picture(&b, part));
        added.unwrap_or_else(|_| {
            self.lost += 1;
            String::new()
        })
    }

    fn border(&self, pr: &Node, style: &Node) -> Border {
        let reference = style.at("lnRef");
        let ph = self.look.color(reference, None).map(|c| c.0);
        let ln = pr.at("ln");
        let own = self.look.fill(ln, ph).and_then(|f| if f.0 == Fill::None { Some(None) } else { f.0.first().map(Some) });
        let color = match own {
            Some(c) => c,
            None if reference.num("idx").unwrap_or(0.0) > 0.0 => ph,
            None => None,
        };
        let dash = match ln.at("prstDash").attr("val") {
            Some("sysDot" | "dot") => Dash::Dotted,
            Some(d) if d != "solid" => Dash::Dashed,
            _ => Dash::Solid,
        };
        color.map(|color| Border { width: ln.num("w").unwrap_or(9525.0) * self.k, color, dash }).unwrap_or_default()
    }

    /// Text of a shape. `chain` holds the places its settings come from, the nearest first.
    fn text(&self, body: &Node, chain: &[&Node], base: Rgb) -> Text {
        let mut out = Text { runs: Vec::new(), leading: 1.2, ..Default::default() };
        let pt = 12700.0 * self.k;
        let bodies: Vec<&Node> = std::iter::once(body).chain(chain.iter().map(|c| c.at("txBody"))).collect();
        let setting = |name: &str| bodies.iter().find_map(|b| b.at("bodyPr").attr(name));
        out.valign = match setting("anchor") {
            Some("ctr") => VAlign::Middle,
            Some("b") => VAlign::Bottom,
            _ => VAlign::Top,
        };
        out.pad = setting("tIns").and_then(|v| v.parse().ok()).unwrap_or(45720.0) * self.k;
        let shrink = body.at("bodyPr/normAutofit").num("fontScale").unwrap_or(100000.0) / 100000.0;
        let mut first = true;
        for p in body.kids.iter().filter(|n| n.name == "p") {
            let pr = p.at("pPr");
            let level = format!("lvl{}pPr", pr.num("lvl").unwrap_or(0.0) as i32 + 1);
            let levels: Vec<&Node> = std::iter::once(pr).chain(bodies.iter().map(|b| b.at("lstStyle").at(&level))).chain(chain.iter().map(|c| c.at(&level))).collect();
            if first {
                out.align = match levels.iter().find_map(|l| l.attr("algn")) {
                    Some("ctr") => Align::Center,
                    Some("r") => Align::Right,
                    Some("just") => Align::Justify,
                    _ => Align::Left,
                };
                let points = |n: &Node, tag: &str| n.get(tag).map(|s| (s.at("spcPct").num("val"), s.at("spcPts").num("val")));
                if let Some((Some(pct), _)) = levels.iter().find_map(|l| points(l, "lnSpc")) {
                    out.leading = 1.2 * pct / 100000.0;
                }
                if let Some((_, Some(p))) = levels.iter().find_map(|l| points(l, "spcBef")) {
                    out.gap = p / 100.0 * pt;
                }
                for l in &levels {
                    if l.get("buNone").is_some() {
                        break;
                    }
                    if l.get("buAutoNum").is_some() || l.get("buChar").is_some() {
                        out.list = if l.get("buChar").is_some() { List::Bullets } else { List::Numbers };
                        break;
                    }
                }
            }
            let style = |own: &Node| {
                let all: Vec<&Node> = std::iter::once(own).chain(levels.iter().map(|l| l.at("defRPr"))).collect();
                let flag = |name: &str| all.iter().find_map(|n| n.on(name)).unwrap_or(false);
                let line = |name: &str, none: &str| all.iter().find_map(|n| n.attr(name)).is_some_and(|v| v != none);
                Style {
                    font: self.look.font(all.iter().find_map(|n| n.at("latin").attr("typeface")).unwrap_or("+mn-lt")),
                    size: all.iter().find_map(|n| n.num("sz")).unwrap_or(1800.0) / 100.0 * pt * shrink,
                    color: all.iter().find_map(|n| self.look.fill(n, None)).and_then(|f| f.0.first()).unwrap_or(base),
                    bold: flag("b"),
                    italic: flag("i"),
                    underline: line("u", "none"),
                    strike: line("strike", "noStrike"),
                }
            };
            if !first {
                match out.runs.last_mut() {
                    Some(r) => r.text.push('\n'),
                    None => out.runs.push(Run { text: "\n".into(), style: style(p.at("endParaRPr")) }),
                }
            }
            first = false;
            for r in &p.kids {
                let text = match r.name.as_str() {
                    "r" | "fld" => r.at("t").text.clone(),
                    "br" => "\n".into(),
                    _ => continue,
                };
                out.runs.push(Run { text, style: style(r.at("rPr")) });
            }
            if out.runs.is_empty() {
                out.runs.push(Run { text: String::new(), style: style(p.at("endParaRPr")) });
            }
        }
        if out.runs.is_empty() {
            out.runs.push(Run { text: String::new(), style: Style { size: 18.0 * pt, font: self.look.fonts[1].clone(), color: base, ..Default::default() } });
        }
        out
    }

    fn geometry(&self, pr: &Node, w: f32, h: f32) -> Shape {
        let mut s = Shape::default();
        if let Some(c) = pr.get("custGeom") {
            for path in c.at("pathLst").kids.iter().filter(|p| p.name == "path") {
                let (pw, ph) = (path.num("w").unwrap_or(w / self.k).max(1.0), path.num("h").unwrap_or(h / self.k).max(1.0));
                let p = |n: &Node| [n.num("x").unwrap_or(0.0) / pw, n.num("y").unwrap_or(0.0) / ph];
                for step in &path.kids {
                    let at: Vec<P> = step.kids.iter().map(p).collect();
                    match (step.name.as_str(), &at[..]) {
                        ("moveTo", [a]) => s.path.push(Seg::Move(*a)),
                        ("lnTo", [a]) => s.path.push(Seg::Line(*a)),
                        ("cubicBezTo", [a, b, c]) => s.path.push(Seg::Curve(*a, *b, *c)),
                        ("quadBezTo", [a, b]) => s.path.push(Seg::Curve(*a, *a, *b)),
                        ("close", _) => s.path.push(Seg::Close),
                        _ => {}
                    }
                }
            }
            return s;
        }
        let name = pr.at("prstGeom").attr("prst").unwrap_or("rect");
        s.kind = match name {
            "ellipse" | "flowChartConnector" => ShapeKind::Ellipse,
            "triangle" => ShapeKind::Triangle,
            "rtTriangle" => ShapeKind::RightTriangle,
            "diamond" | "flowChartDecision" => ShapeKind::Diamond,
            "pentagon" => ShapeKind::Pentagon,
            "hexagon" => ShapeKind::Hexagon,
            "octagon" => ShapeKind::Octagon,
            "parallelogram" => ShapeKind::Parallelogram,
            "trapezoid" => ShapeKind::Trapezoid,
            "star4" => ShapeKind::Star4,
            "star5" => ShapeKind::Star5,
            "star6" => ShapeKind::Star6,
            "star8" => ShapeKind::Star8,
            "star10" | "star12" => ShapeKind::Star12,
            "star24" | "star32" => ShapeKind::Seal,
            "irregularSeal1" | "irregularSeal2" => ShapeKind::Shout,
            "flowChartTerminator" => ShapeKind::Pill,
            "snip2DiagRect" | "octagonal" | "plaque" | "snip2SameRect" => ShapeKind::CutCorners,
            "snip1Rect" | "foldedCorner" => ShapeKind::Page,
            "heptagon" => ShapeKind::Heptagon,
            "decagon" | "dodecagon" => ShapeKind::Decagon,
            "sun" => ShapeKind::Sun,
            "moon" => ShapeKind::Moon,
            "lightningBolt" => ShapeKind::Lightning,
            "gear6" | "gear9" => ShapeKind::Gear,
            "flowChartDocument" => ShapeKind::Document,
            "ribbon" | "ribbon2" | "ellipseRibbon" | "ellipseRibbon2" => ShapeKind::Banner,
            "cube" => ShapeKind::Cube,
            "can" | "flowChartMagneticDisk" => ShapeKind::Cylinder,
            "frame" => ShapeKind::Frame,
            "halfFrame" => ShapeKind::Corner,
            "corner" => ShapeKind::LShape,
            "pie" => ShapeKind::Pie,
            "funnel" => ShapeKind::Funnel,
            "flowChartCollate" => ShapeKind::Hourglass,
            "mathMinus" => ShapeKind::Minus,
            "mathMultiply" => ShapeKind::Times,
            "mathDivide" => ShapeKind::Divide,
            "mathEqual" => ShapeKind::Equals,
            "leftBracket" => ShapeKind::BracketLeft,
            "rightBracket" => ShapeKind::BracketRight,
            "leftBrace" => ShapeKind::BraceLeft,
            "rightBrace" => ShapeKind::BraceRight,
            "bentArrow" => ShapeKind::ArrowTurn,
            "uturnArrow" => ShapeKind::UTurn,
            "circularArrow" => ShapeKind::ArrowCircle,
            n if n.starts_with("star") || n.starts_with("irregularSeal") => ShapeKind::Burst,
            "heart" => ShapeKind::Heart,
            "plus" | "mathPlus" => ShapeKind::Cross,
            "rightArrow" => ShapeKind::ArrowRight,
            "leftArrow" => ShapeKind::ArrowLeft,
            "upArrow" => ShapeKind::ArrowUp,
            "downArrow" => ShapeKind::ArrowDown,
            "leftRightArrow" => ShapeKind::ArrowBoth,
            "chevron" => ShapeKind::Step,
            "wedgeRectCallout" | "wedgeRoundRectCallout" => ShapeKind::Bubble,
            "wedgeEllipseCallout" => ShapeKind::RoundBubble,
            "cloudCallout" => ShapeKind::Thought,
            "cloud" => ShapeKind::Cloud,
            "donut" => ShapeKind::Ring,
            "teardrop" => ShapeKind::Drop,
            "wave" | "doubleWave" => ShapeKind::Wave,
            _ => ShapeKind::Rect,
        };
        if name.starts_with("round") {
            let adj = pr.at("prstGeom/avLst/gd").attr("fmla").and_then(|f| f.strip_prefix("val ")).and_then(|v| v.parse::<f32>().ok()).unwrap_or(16667.0);
            s.radius = adj / 100000.0 * w.min(h);
        }
        s
    }

    fn shapes(&mut self, tree: &Node, page: &Page, back: &[&Page], f: Frame, inherited: bool, group: Option<u64>, out: &mut Vec<Item>) {
        for n in &tree.kids {
            let names = n.kids.iter().find(|k| k.name.starts_with("nv")).unwrap_or(&NONE);
            let cnv = names.at("cNvPr");
            let ph = names.at("nvPr").get("ph");
            // Empty holders of the layout are only drawn while editing in PowerPoint.
            if inherited && ph.is_some() {
                continue;
            }
            let start = out.len();
            let pr = n.at("spPr");
            match n.name.as_str() {
                "grpSp" => {
                    let x = n.at("grpSpPr/xfrm");
                    let num = |tag: &str, name: &str| x.at(tag).num(name).unwrap_or(0.0);
                    let (cw, ch) = (num("chExt", "cx"), num("chExt", "cy"));
                    let s = [if cw > 0.0 { num("ext", "cx") / cw } else { 1.0 }, if ch > 0.0 { num("ext", "cy") / ch } else { 1.0 }];
                    let inner = Frame { s: [f.s[0] * s[0], f.s[1] * s[1]], o: [(num("off", "x") - num("chOff", "x") * s[0]) * f.s[0] + f.o[0], (num("off", "y") - num("chOff", "y") * s[1]) * f.s[1] + f.o[1]], angle: f.angle };
                    self.shapes(n, page, back, inner, inherited, Some(group.unwrap_or_else(new_id)), out);
                    // A turned group turns its members around its middle.
                    let turn = x.num("rot").unwrap_or(0.0) / 60000.0;
                    if turn != 0.0
                        && let Some((b, _, _)) = self.place(x, f)
                    {
                        let whole = Item { angle: turn, ..Item::new(b[0], b[1], b[2], b[3], Kind::Shape(Shape::default())) };
                        for i in &mut out[start..] {
                            let c = i.center();
                            let to = whole.place([c[0] - b[0], c[1] - b[1]]);
                            i.x += to[0] - c[0];
                            i.y += to[1] - c[1];
                            i.angle += turn;
                        }
                    }
                    continue;
                }
                "sp" => {
                    let kind = ph.map(|p| p.attr("type").unwrap_or("body"));
                    let holders: Vec<&Node> = ph.map(|p| back.iter().filter_map(|b| b.holder(kind.unwrap_or("body"), p.attr("idx"))).collect()).unwrap_or_default();
                    let xfrm = std::iter::once(n).chain(holders.iter().copied()).map(|s| s.at("spPr/xfrm")).find(|x| x.get("off").is_some());
                    let Some((r, angle, flip)) = xfrm.and_then(|x| self.place(x, f)) else { continue };
                    let mut shape = self.geometry(pr, r[2], r[3]);
                    let style = n.at("style");
                    let ph_color = self.look.color(style.at("fillRef"), None).map(|c| c.0);
                    let found = self.look.fill(pr, ph_color).or_else(|| holders.iter().find_map(|h| self.look.fill(h.at("spPr"), None)));
                    let (fill, alpha) = match found {
                        Some(f) => f,
                        None if style.at("fillRef").num("idx").unwrap_or(0.0) > 0.0 => (ph_color.map(Fill::Solid).unwrap_or_default(), 1.0),
                        None => (Fill::None, 1.0),
                    };
                    let picture = pr.at("blipFill/blip").attr("r:embed").filter(|_| !matches!(fill, Fill::Pattern { .. })).map(String::from);
                    shape.border = self.border(pr, style);
                    let base = self.look.color(style.at("fontRef"), None).map(|c| c.0).or_else(|| self.look.named("tx1")).unwrap_or([0; 3]);
                    let master = back.last().map(|m| m.node.at("txStyles")).unwrap_or(&NONE);
                    let mut chain = holders.clone();
                    chain.push(match kind {
                        Some("title" | "ctrTitle") => master.at("titleStyle"),
                        Some(_) => master.at("bodyStyle"),
                        None => master.at("otherStyle"),
                    });
                    let body = n.at("txBody");
                    let text = self.text(body, &chain, base);
                    let side = body.at("bodyPr").num("lIns").unwrap_or(91440.0) * self.k - text.pad;
                    let mut item = Item { angle, flip, opacity: if text.is_empty() { alpha } else { 1.0 }, ..Item::new(r[0], r[1], r[2], r[3], Kind::Text(Text::default())) };
                    if let Some(id) = picture {
                        let asset = self.asset(page, &id);
                        item.kind = Kind::Picture(Picture { asset, mask: shape.kind, radius: shape.radius, border: shape.border, ..Default::default() });
                    } else if fill == Fill::None && shape.border.width == 0.0 {
                        if text.is_empty() {
                            continue;
                        }
                        if angle == 0.0 && side > 0.0 {
                            item.x += side;
                            item.w -= 2.0 * side;
                        }
                        if body.at("bodyPr").attr("wrap") == Some("none") {
                            // Such text never breaks: make sure our own measure does not break it either.
                            let extra = item.w * 0.03 + 4.0;
                            item.x -= match text.align {
                                Align::Center => extra / 2.0,
                                Align::Right => extra,
                                _ => 0.0,
                            };
                            item.w += extra;
                        }
                        // Our text boxes are as high as their text: put them where the text was.
                        let layout = text.layout(item.w);
                        let top = text.top(&layout, item.h);
                        let corner = item.place([0.0, top]);
                        item.h = layout.height;
                        let now = item.place([0.0, 0.0]);
                        item.x += corner[0] - now[0];
                        item.y += corner[1] - now[1];
                        item.kind = Kind::Text(text);
                    } else if let ([Seg::Move(a), Seg::Curve(.., b)], Fill::None, true) = (&shape.path[..], &fill, text.is_empty())
                        && (a[0].abs() + (a[1] - 0.5).abs() + (b[0] - 1.0).abs() + (b[1] - 0.5).abs()) < 0.02
                    {
                        // One of our arcs.
                        item.kind = Kind::Line(Line { stroke: shape.border, start: tip(pr, "headEnd"), end: tip(pr, "tailEnd"), way: Way::Arc });
                    } else {
                        shape.fill = fill;
                        shape.text = text;
                        item.kind = Kind::Shape(shape);
                    }
                    out.push(item);
                }
                "pic" => {
                    let Some((r, angle, flip)) = self.place(pr.at("xfrm"), f) else { continue };
                    let blip = n.at("blipFill/blip");
                    let asset = blip.attr("r:embed").map(|id| self.asset(page, id)).unwrap_or_default();
                    let cut = |side: &str| (n.at("blipFill/srcRect").num(side).unwrap_or(0.0) / 100000.0).clamp(0.0, 0.95);
                    let crop = [cut("l"), cut("t"), (1.0 - cut("l") - cut("r")).max(0.02), (1.0 - cut("t") - cut("b")).max(0.02)];
                    let shape = self.geometry(pr, r[2], r[3]);
                    let picture = Picture { asset, crop, mask: shape.kind, radius: shape.radius, border: self.border(pr, &NONE), ..Default::default() };
                    out.push(Item { angle, flip, opacity: blip.at("alphaModFix").num("amt").unwrap_or(100000.0) / 100000.0, ..Item::new(r[0], r[1], r[2], r[3], Kind::Picture(picture)) });
                }
                "cxnSp" => {
                    let Some((r, angle, flip)) = self.place(pr.at("xfrm"), f) else { continue };
                    let stroke = self.border(pr, n.at("style"));
                    let tip = |tag: &str| tip(pr, tag);
                    let (mut a, mut b) = ([r[0], r[1]], [r[0] + r[2], r[1] + r[3]]);
                    if flip[0] {
                        (a[0], b[0]) = (b[0], a[0]);
                    }
                    if flip[1] {
                        (a[1], b[1]) = (b[1], a[1]);
                    }
                    let name = pr.at("prstGeom").attr("prst").unwrap_or_default();
                    let way = if name == "bentConnector2" && angle.abs() < 1.0 {
                        Way::Corner
                    } else if name.starts_with("bent") && r[2] < r[3] && (angle.rem_euclid(180.0) - 90.0).abs() < 1.0 {
                        // Turned, and still wider than high.
                        Way::Tree
                    } else if name.starts_with("bent") {
                        Way::Elbow
                    } else if name.starts_with("curved") {
                        Way::Curve
                    } else if pr.get("custGeom").is_some() {
                        Way::Arc
                    } else {
                        Way::Straight
                    };
                    let mut line = line_between(a, b, Line { stroke, start: tip("headEnd"), end: tip("tailEnd"), way });
                    line.angle += angle;
                    out.push(line);
                }
                "graphicFrame" => {
                    let Some((r, _, _)) = self.place(n.at("xfrm"), f) else { continue };
                    let tbl = n.at("graphic/graphicData/tbl");
                    if !tbl.is() {
                        self.lost += 1;
                        continue;
                    }
                    let columns: Vec<f32> = tbl.at("tblGrid").kids.iter().filter_map(|c| c.num("w")).collect();
                    let rows: Vec<&Node> = tbl.kids.iter().filter(|k| k.name == "tr").collect();
                    let cells = |r: &Node| r.kids.iter().filter(|c| c.name == "tc").map(|c| self.text(c.at("txBody"), &[], self.look.named("tx1").unwrap_or([0; 3]))).collect::<Vec<Text>>();
                    let grid: Vec<Vec<Text>> = rows.iter().map(|r| cells(r)).collect();
                    let color = |r: usize| rows.get(r).and_then(|r| self.look.fill(r.at("tc/tcPr"), None)).and_then(|f| f.0.first());
                    let header = tbl.at("tblPr").on("firstRow").unwrap_or(false);
                    let accent = self.look.named("accent1").unwrap_or([70, 90, 200]);
                    let Some(first) = grid.first().and_then(|r| r.first()) else { continue };
                    let plain = grid.get(1).and_then(|r| r.first()).unwrap_or(first).style().clone();
                    let table = Table {
                        rows: grid.iter().map(|r| r.iter().map(Text::string).collect()).collect(),
                        columns,
                        align: first.align,
                        header,
                        header_fill: color(0).unwrap_or(accent),
                        header_ink: if color(0).is_some() { first.style().color } else { [255; 3] },
                        fill: color(1).unwrap_or([255; 3]),
                        band: color(2).unwrap_or([240, 242, 246]),
                        lines: [205, 210, 220],
                        line_width: 12700.0 * self.k,
                        style: Style { bold: false, ..plain },
                    };
                    let mut item = Item::new(r[0], r[1], r[2], r[3], Kind::Table(table));
                    item.fit();
                    out.push(item);
                }
                _ => continue,
            }
            let link = cnv.at("hlinkClick").attr("r:id").and_then(|id| page.links.get(id)).filter(|l| l.0 == "hyperlink").map(|l| l.1.clone()).unwrap_or_default();
            for item in &mut out[start..] {
                item.group = group;
                item.hidden = cnv.on("hidden").unwrap_or(false);
                item.link = link.clone();
                if inherited {
                    item.name = cnv.attr("name").unwrap_or("Layout").to_string();
                    item.locked = true;
                }
            }
        }
    }
}

fn tip(pr: &Node, tag: &str) -> Tip {
    match pr.at("ln").at(tag).attr("type") {
        None | Some("none") => Tip::None,
        Some("oval") => Tip::Circle,
        Some(_) => Tip::Arrow,
    }
}

/// A line from one point to another.
pub fn line_between(a: P, b: P, line: Line) -> Item {
    let w = (b[0] - a[0]).hypot(b[1] - a[1]).max(1.0);
    let h = (line.stroke.width * 4.0).max(20.0);
    let c = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    Item { angle: (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees(), ..Item::new(c[0] - w / 2.0, c[1] - h / 2.0, w, h, Kind::Line(line)) }
}

/// Opens a presentation. The number tells how many parts could not be taken over.
pub fn read(bytes: &[u8], name: &str) -> Result<(Design, usize)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).context("This is not a PowerPoint presentation (.pptx)")?;
    let main = Page::load(&mut zip, "ppt/presentation.xml").context("This is not a PowerPoint presentation (.pptx)")?;
    let size = main.node.at("sldSz");
    let (cx, cy) = (size.num("cx").unwrap_or(12192000.0).max(1.0), size.num("cy").unwrap_or(6858000.0).max(1.0));
    // The longer side gets 1920 units, as in designs made here.
    let k = 1920.0 / cx.max(cy);
    let mut design = Design { name: name.into(), size: [(cx * k).round(), (cy * k).round()], pt: 1.0 / (k * 12700.0), slides: Vec::new(), ..Default::default() };
    let mut lost = 0;
    let ids: Vec<String> = main.node.at("sldIdLst").kids.iter().filter_map(|s| s.attr("r:id").map(String::from)).collect();
    for id in ids {
        let Some((_, part)) = main.links.get(&id) else { continue };
        let page = Page::load(&mut zip, part)?;
        let mut load = |from: Option<String>| from.and_then(|p| Page::load(&mut zip, &p).ok());
        let layout = load(page.linked("slideLayout"));
        let master = load(layout.as_ref().and_then(|l| l.linked("slideMaster")));
        let theme = master.as_ref().and_then(|m| m.linked("theme")).and_then(|p| store::part(&mut zip, &p).ok()).and_then(|b| parse(&b).ok()).unwrap_or_default();
        let nothing = Page { node: Node::default(), links: HashMap::new() };
        let (layout, master) = (layout.unwrap_or(nothing), master.unwrap_or(Page { node: Node::default(), links: HashMap::new() }));
        let look = Look2::load(&theme, &master);
        if design.slides.is_empty() {
            let c = |n: &str, d: Rgb| look.named(n).unwrap_or(d);
            design.look = Look { colors: [c("bg1", [255; 3]), c("bg2", [240; 3]), c("tx1", [20; 3]), c("tx2", [90; 3]), c("accent1", [70, 90, 200]), c("accent2", [230, 120, 50])], heading: look.fonts[0].clone(), body: look.fonts[1].clone() };
        }
        let mut slide = Slide { skip: page.node.on("show") == Some(false), ..Default::default() };
        slide.transition = match page.node.at("transition").kids.first().map(|t| t.name.as_str()) {
            None => Transition::None,
            Some("push") if matches!(page.node.at("transition/push").attr("dir"), Some("u" | "d")) => Transition::Up,
            Some("push") => Transition::Push,
            Some("fade") if page.node.at("transition/fade").on("thruBlk") == Some(true) => Transition::Black,
            Some("cover") => Transition::Slide,
            Some("pull") => Transition::Uncover,
            Some("wipe") => Transition::Wipe,
            Some("split") => Transition::Split,
            Some("blinds") => Transition::Blinds,
            Some("zoom") => Transition::Zoom,
            Some(_) => Transition::Fade,
        };
        slide.seconds = page.node.at("transition").num("advTm").unwrap_or(0.0) / 1000.0;
        let mut import = Import { zip: zip.clone(), design: &mut design, look, k, lost: 0 };
        for source in [&page, &layout, &master] {
            let bg = source.node.at("cSld/bg");
            if !bg.is() {
                continue;
            }
            let pr = bg.at("bgPr");
            if let Some((fill, _)) = import.look.fill(pr, None) {
                slide.fill = fill;
            } else if let Some(id) = pr.at("blipFill/blip").attr("r:embed") {
                slide.picture = import.asset(source, id);
            } else if let Some((c, _)) = import.look.color(bg.at("bgRef"), None) {
                slide.fill = Fill::Solid(c);
            }
            break;
        }
        let whole = Frame { s: [1.0; 2], o: [0.0; 2], angle: 0.0 };
        let mut items = Vec::new();
        if page.node.on("showMasterSp") != Some(false) {
            if layout.node.on("showMasterSp") != Some(false) {
                import.shapes(master.node.at("cSld/spTree"), &master, &[], whole, true, None, &mut items);
            }
            import.shapes(layout.node.at("cSld/spTree"), &layout, &[&master], whole, true, None, &mut items);
        }
        import.shapes(page.node.at("cSld/spTree"), &page, &[&layout, &master], whole, false, None, &mut items);
        lost += import.lost;
        slide.items = items;
        if let Some(notes) = page.linked("notesSlide").and_then(|p| Page::load(&mut zip, &p).ok()) {
            let words = notes.node.at("cSld/spTree").kids.iter().filter(|s| s.at("nvSpPr/nvPr/ph").attr("type") == Some("body")).flat_map(|s| s.at("txBody").kids.iter().filter(|p| p.name == "p"));
            slide.notes = words.map(|p| p.kids.iter().map(|r| r.at("t").text.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n");
        }
        design.slides.push(slide);
    }
    if design.slides.is_empty() {
        bail!("The presentation has no slides");
    }
    Ok((design, lost))
}

/// Pages of a PDF as pictures that fill their slides.
pub fn read_pdf(bytes: &[u8], password: Option<&str>, name: &str, mut progress: impl FnMut(usize, usize)) -> Result<Design> {
    let doc = crate::engine::load(bytes, password)?;
    let total = doc.pages().len() as usize;
    let mut design: Option<Design> = None;
    for (n, page) in doc.pages().iter().enumerate() {
        progress(n, total);
        let (w, h) = (page.width().value, page.height().value);
        let k = 1920.0 / w.max(h);
        let d = design.get_or_insert_with(|| Design { name: name.into(), size: [(w * k).round(), (h * k).round()], pt: 1.0 / k, slides: Vec::new(), ..Default::default() });
        let image = crate::pdf::render::render_page_fit(&page, 2400, 0)?;
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(&image::DynamicImage::ImageRgba8(image).to_rgb8())?;
        let asset = d.add_picture(&jpeg, "page.jpg")?;
        // Pages of other sizes are fitted into the first one's.
        let s = (d.size[0] / w).min(d.size[1] / h);
        let (iw, ih) = (w * s, h * s);
        let item = Item { name: format!("Page {}", n + 1), locked: true, ..Item::new((d.size[0] - iw) / 2.0, (d.size[1] - ih) / 2.0, iw, ih, Kind::Picture(Picture { asset, ..Default::default() })) };
        d.slides.push(Slide { items: vec![item], ..Default::default() });
    }
    design.context("The PDF has no pages")
}
