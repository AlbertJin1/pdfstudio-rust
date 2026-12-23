//! Writes designs as PowerPoint files in which everything stays editable.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use anyhow::Result;

use super::render::{self, Op};
use super::shape::{Path, Seg, ShapeKind};
use super::text::{Align, Effect, List, Style, Text, VAlign};
use super::{Border, Dash, Design, Fill, Item, Kind, P, Pattern, Rgb, Shadow, Slide, Tip, Transition, Way};

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const EMPTY_TREE: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if c < ' ' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// One slide being written.
struct Part<'a> {
    design: &'a Design,
    /// EMU per unit.
    k: f32,
    next: u32,
    rels: Vec<(String, String, bool)>,
    /// Pictures of the whole file: key to file name and bytes.
    media: &'a mut BTreeMap<String, (String, Vec<u8>)>,
}

fn solid(c: Rgb, alpha: f32) -> String {
    let a = if alpha < 0.999 { format!("<a:alpha val=\"{}\"/>", (alpha * 100000.0) as i32) } else { String::new() };
    format!("<a:solidFill><a:srgbClr val=\"{:02X}{:02X}{:02X}\">{a}</a:srgbClr></a:solidFill>", c[0], c[1], c[2])
}

fn fill(f: &Fill, alpha: f32) -> String {
    match *f {
        Fill::None => "<a:noFill/>".into(),
        Fill::Solid(c) => solid(c, alpha),
        Fill::Gradient { from, to, angle, radial } => {
            let stop = |pos: u32, c: Rgb| format!("<a:gs pos=\"{pos}\">{}</a:gs>", solid(c, alpha).replace("<a:solidFill>", "").replace("</a:solidFill>", ""));
            let way = if radial { "<a:path path=\"circle\"><a:fillToRect l=\"50000\" t=\"50000\" r=\"50000\" b=\"50000\"/></a:path>".to_string() } else { format!("<a:lin ang=\"{}\" scaled=\"0\"/>", (angle.rem_euclid(360.0) * 60000.0) as i64) };
            format!("<a:gradFill rotWithShape=\"1\"><a:gsLst>{}{}</a:gsLst>{way}</a:gradFill>", stop(0, from), stop(100000, to))
        }
        Fill::Pattern { pattern, ink, paper, .. } => {
            let name = Pattern::ALL.iter().find(|p| p.0 == pattern).map(|p| p.2).unwrap_or("pct20");
            let part = |c: Rgb| solid(c, alpha).replace("<a:solidFill>", "").replace("</a:solidFill>", "");
            format!("<a:pattFill prst=\"{name}\"><a:fgClr>{}</a:fgClr><a:bgClr>{}</a:bgClr></a:pattFill>", part(ink), part(paper))
        }
    }
}

fn preset(kind: ShapeKind, radius: f32, w: f32, h: f32) -> Option<String> {
    let name = match kind {
        ShapeKind::Rect if radius > 0.0 => {
            let adj = (radius / w.min(h).max(0.01) * 100000.0).min(50000.0) as i32;
            return Some(format!("<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {adj}\"/></a:avLst></a:prstGeom>"));
        }
        ShapeKind::Rect => "rect",
        ShapeKind::Ellipse => "ellipse",
        ShapeKind::Triangle => "triangle",
        ShapeKind::RightTriangle => "rtTriangle",
        ShapeKind::Diamond => "diamond",
        _ => return None,
    };
    Some(format!("<a:prstGeom prst=\"{name}\"><a:avLst/></a:prstGeom>"))
}

/// A path inside a box, in hundredths of a unit.
fn custom(path: &Path, b: [f32; 4]) -> String {
    let p = |p: &P| format!("<a:pt x=\"{}\" y=\"{}\"/>", ((p[0] - b[0]) * 100.0) as i64, ((p[1] - b[1]) * 100.0) as i64);
    let mut out = format!(
        "<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/><a:pathLst><a:path w=\"{}\" h=\"{}\">",
        ((b[2] - b[0]) * 100.0).max(1.0) as i64,
        ((b[3] - b[1]) * 100.0).max(1.0) as i64
    );
    for s in path {
        let _ = match s {
            Seg::Move(a) => write!(out, "<a:moveTo>{}</a:moveTo>", p(a)),
            Seg::Line(a) => write!(out, "<a:lnTo>{}</a:lnTo>", p(a)),
            Seg::Curve(a, b, c) => write!(out, "<a:cubicBezTo>{}{}{}</a:cubicBezTo>", p(a), p(b), p(c)),
            Seg::Close => write!(out, "<a:close/>"),
        };
    }
    out + "</a:path></a:pathLst></a:custGeom>"
}

/// Bent text; PowerPoint fits the letters to the arc of the box.
fn bend(t: &Text, w: f32) -> String {
    let layout = t.layout(w);
    if layout.bend.is_none() {
        return String::new();
    }
    let half = t.curve.clamp(-1.0, 1.0).abs() * 180.0 * 6.0 / std::f32::consts::TAU;
    let (name, from) = if t.curve > 0.0 { ("textArchUp", 270.0 - half) } else { ("textArchDown", 90.0 - half) };
    let from = if t.curve > 0.0 { from.rem_euclid(360.0) } else { (90.0 + half).rem_euclid(360.0) };
    format!("<a:prstTxWarp prst=\"{name}\"><a:avLst><a:gd name=\"adj\" fmla=\"val {}\"/></a:avLst></a:prstTxWarp>", (from * 60000.0) as i64)
}

impl Part<'_> {
    fn emu(&self, v: f32) -> i64 {
        (v * self.k).round() as i64
    }

    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    fn rel(&mut self, kind: &str, target: String, external: bool) -> String {
        self.rels.push((kind.into(), target, external));
        format!("rId{}", self.rels.len())
    }

    fn xfrm(&self, tag: &str, b: [f32; 4], angle: f32, flip: [bool; 2], group: bool) -> String {
        let rot = if angle.rem_euclid(360.0) > 0.001 { format!(" rot=\"{}\"", (angle.rem_euclid(360.0) * 60000.0) as i64) } else { String::new() };
        let f = |on: bool, name: &str| if on { format!(" {name}=\"1\"") } else { String::new() };
        let (x, y, w, h) = (self.emu(b[0]), self.emu(b[1]), self.emu(b[2] - b[0]), self.emu(b[3] - b[1]));
        let child = if group { format!("<a:chOff x=\"{x}\" y=\"{y}\"/><a:chExt cx=\"{w}\" cy=\"{h}\"/>") } else { String::new() };
        format!("<{tag}{rot}{}{}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/>{child}</{tag}>", f(flip[0], "flipH"), f(flip[1], "flipV"))
    }

    fn line(&self, b: &Border, alpha: f32, round: bool, tips: &str) -> String {
        if b.width <= 0.0 {
            return "<a:ln><a:noFill/></a:ln>".into();
        }
        let dash = match b.dash {
            Dash::Solid => "",
            Dash::Dashed => "<a:prstDash val=\"dash\"/>",
            Dash::Dotted => "<a:prstDash val=\"sysDot\"/>",
        };
        let round = round || b.dash == Dash::Dotted;
        format!("<a:ln w=\"{}\"{}>{}{dash}{}{tips}</a:ln>", self.emu(b.width).max(1), if round { " cap=\"rnd\"" } else { "" }, solid(b.color, alpha), if round { "<a:round/>" } else { "<a:miter lim=\"800000\"/>" })
    }

    fn effects(&self, s: &Option<Shadow>) -> String {
        s.map(|s| {
            let dir = s.y.atan2(s.x).to_degrees().rem_euclid(360.0) * 60000.0;
            let color = solid(s.color, s.alpha.min(0.998)).replace("<a:solidFill>", "").replace("</a:solidFill>", "");
            format!("<a:effectLst><a:outerShdw blurRad=\"{}\" dist=\"{}\" dir=\"{}\" algn=\"ctr\" rotWithShape=\"0\">{color}</a:outerShdw></a:effectLst>", self.emu(s.blur * 1.6), self.emu(s.x.hypot(s.y)), dir as i64)
        })
        .unwrap_or_default()
    }

    fn letters(&self, s: &Style, t: &Text, alpha: f32) -> String {
        let flag = |on: bool, a: &str| if on { a.to_string() } else { String::new() };
        let size = (s.size * self.design.pt * 100.0).round().clamp(100.0, 400000.0) as i32;
        let spacing = if t.spacing != 0.0 { format!(" spc=\"{}\"", (t.spacing / 1000.0 * s.size * self.design.pt * 100.0).round() as i32) } else { String::new() };
        let look = match t.effect {
            Effect::Outline => format!("<a:ln w=\"{}\">{}</a:ln><a:noFill/>", self.emu(s.size * 0.028), solid(s.color, alpha)),
            Effect::Highlight(c) => format!("{}<a:highlight><a:srgbClr val=\"{:02X}{:02X}{:02X}\"/></a:highlight>", solid(s.color, alpha), c[0], c[1], c[2]),
            // The other effects are written as letters on top of each other.
            _ => solid(s.color, alpha),
        };
        let font = esc(&s.font);
        format!(
            "lang=\"en-US\" sz=\"{size}\"{}{}{}{}{spacing} dirty=\"0\">{look}<a:latin typeface=\"{font}\"/><a:ea typeface=\"{font}\"/><a:cs typeface=\"{font}\"/>",
            if s.bold { " b=\"1\"" } else { " b=\"0\"" },
            flag(s.italic, " i=\"1\""),
            flag(s.underline, " u=\"sng\""),
            flag(s.strike, " strike=\"sngStrike\"")
        )
    }

    /// Paragraphs of a text.
    fn paragraphs(&self, t: &Text, alpha: f32) -> String {
        let align = match t.align {
            Align::Left => "l",
            Align::Center => "ctr",
            Align::Right => "r",
            Align::Justify => "just",
        };
        let face = super::text::face(t.style());
        let natural = {
            use ab_glyph::Font;
            (face.font.ascent_unscaled() - face.font.descent_unscaled()) / face.em()
        };
        let indent = self.emu(t.style().size * 1.25);
        let (hang, bullet) = match t.list {
            List::None => (" marL=\"0\" indent=\"0\"".to_string(), "<a:buNone/>"),
            List::Bullets => (format!(" marL=\"{indent}\" indent=\"-{indent}\""), "<a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>"),
            List::Numbers => (format!(" marL=\"{indent}\" indent=\"-{indent}\""), "<a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"arabicPeriod\"/>"),
        };
        let gap = if t.gap > 0.0 { format!("<a:spcBef><a:spcPts val=\"{}\"/></a:spcBef>", (t.gap * self.design.pt * 100.0) as i32) } else { "<a:spcBef><a:spcPts val=\"0\"/></a:spcBef>".into() };
        let open = format!("<a:p><a:pPr{hang} algn=\"{align}\"><a:lnSpc><a:spcPct val=\"{}\"/></a:lnSpc>{gap}{bullet}</a:pPr>", (t.leading / natural * 100000.0) as i32);
        let mut out = open.clone();
        let mut last = t.style();
        for run in &t.runs {
            for (i, part) in run.text.split('\n').enumerate() {
                if i > 0 {
                    let _ = write!(out, "<a:endParaRPr {}</a:endParaRPr></a:p>{open}", self.letters(&run.style, t, alpha));
                }
                if !part.is_empty() {
                    let _ = write!(out, "<a:r><a:rPr {}</a:rPr><a:t>{}</a:t></a:r>", self.letters(&run.style, t, alpha), esc(part));
                }
            }
            last = &run.style;
        }
        let _ = write!(out, "<a:endParaRPr {}</a:endParaRPr></a:p>", self.letters(last, t, alpha));
        out
    }

    fn body(&self, t: &Text, w: f32, alpha: f32) -> String {
        let anchor = match t.valign {
            VAlign::Top => "t",
            VAlign::Middle => "ctr",
            VAlign::Bottom => "b",
        };
        let pad = self.emu(t.pad);
        // Text without broken lines must not break in PowerPoint over a fraction of a point.
        let broken = t.layout(w).lines.len() > t.string().split('\n').count();
        let wrap = if broken || t.is_empty() { "square" } else { "none" };
        format!("<p:txBody><a:bodyPr wrap=\"{wrap}\" lIns=\"{pad}\" tIns=\"{pad}\" rIns=\"{pad}\" bIns=\"{pad}\" anchor=\"{anchor}\" rtlCol=\"0\">{}<a:noAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody>", bend(t, w), self.paragraphs(t, alpha))
    }

    fn names(&mut self, item: &Item) -> String {
        let link = if item.link.trim().is_empty() {
            String::new()
        } else {
            let id = self.rel("hyperlink", super::pdf::web_address(&item.link), true);
            format!("<a:hlinkClick r:id=\"{id}\"/>")
        };
        format!("<p:cNvPr id=\"{}\" name=\"{}\"{}>{link}</p:cNvPr>", self.id(), esc(&item.label()), if item.hidden { " hidden=\"1\"" } else { "" })
    }

    fn sp(&mut self, names: &str, text_box: bool, xfrm: &str, geometry: &str, paint: &str, body: &str) -> String {
        let empty = "<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></p:txBody>";
        format!("<p:sp><p:nvSpPr>{names}<p:cNvSpPr{}/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm}{geometry}{paint}</p:spPr>{}</p:sp>", if text_box { " txBox=\"1\"" } else { "" }, if body.is_empty() { empty } else { body })
    }

    /// Picture file of the presentation; returns its relationship.
    fn blip(&mut self, asset: &str, adjust: &super::Adjust) -> Result<Option<String>> {
        let Some(a) = self.design.assets.get(asset) else { return Ok(None) };
        let key = format!("{asset} {adjust:?}");
        if !self.media.contains_key(&key) {
            let n = self.media.len() + 1;
            let file = if adjust.plain() {
                (format!("image{n}.{}", if a.jpeg() { "jpeg" } else { "png" }), a.bytes.clone())
            } else if a.jpeg() {
                let rgb = image::DynamicImage::ImageRgba8(super::pdf::adjusted(a, adjust)).to_rgb8();
                let mut out = Vec::new();
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&rgb)?;
                (format!("image{n}.jpeg"), out)
            } else {
                let mut out = Vec::new();
                super::pdf::adjusted(a, adjust).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)?;
                (format!("image{n}.png"), out)
            };
            self.media.insert(key.clone(), file);
        }
        let target = format!("../media/{}", self.media[&key].0);
        Ok(Some(self.rel("image", target, false)))
    }

    /// Fill of a box. The patterns of PowerPoint are tiny and few, so ours go along as a picture of the box; a note in
    /// it tells which pattern it was, for when the file is opened here again.
    fn filled(&mut self, f: &Fill, w: f32, h: f32, alpha: f32) -> Result<String> {
        let Fill::Pattern { pattern, ink, paper, size } = *f else { return Ok(fill(f, alpha)) };
        let key = format!("{f:?} {w:.1} {h:.1}");
        if !self.media.contains_key(&key) {
            let whole = Item::new(0.0, 0.0, w, h, Kind::Shape(super::Shape { fill: *f, ..Default::default() }));
            let scale = (2400.0 / w.max(h).max(1.0)).min(1.5);
            let picture = render::slide(&Slide { items: vec![whole], fill: Fill::Solid(paper), ..Default::default() }, &self.design.assets, [w, h], scale, false).into_image();
            let mut out = Vec::new();
            let small = image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Best, image::codecs::png::FilterType::NoFilter);
            image::DynamicImage::ImageRgba8(picture).to_rgb8().write_with_encoder(small)?;
            self.media.insert(key.clone(), (format!("image{}.png", self.media.len() + 1), out));
        }
        let target = format!("../media/{}", self.media[&key].0);
        let id = self.rel("image", target, false);
        let see = if alpha < 0.999 { format!("<a:alphaModFix amt=\"{}\"/>", (alpha * 100000.0) as i32) } else { String::new() };
        let hex = |c: Rgb| format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
        let name = Pattern::ALL.iter().find(|p| p.0 == pattern).map(|p| p.2).unwrap_or("pct20");
        let part = size / self.design.size[0].max(self.design.size[1]);
        Ok(format!(
            "<a:blipFill dpi=\"0\" rotWithShape=\"1\"><a:blip r:embed=\"{id}\">{see}<a:extLst><a:ext uri=\"{{7B0B6C52-3E0B-4C35-9A43-5D1F0C2E8A61}}\"><ps:pattern xmlns:ps=\"urn:pdf-studio:design\" prst=\"{name}\" ink=\"{}\" paper=\"{}\" size=\"{part}\"/></a:ext></a:extLst></a:blip><a:srcRect/><a:stretch><a:fillRect/></a:stretch></a:blipFill>",
            hex(ink),
            hex(paper)
        ))
    }

    fn item(&mut self, item: &Item) -> Result<String> {
        let b = [item.x, item.y, item.x + item.w, item.y + item.h];
        let alpha = item.opacity;
        let xfrm = self.xfrm("a:xfrm", b, item.angle, item.flip, false);
        let effects = self.effects(&item.shadow);
        Ok(match &item.kind {
            Kind::Text(t) if !matches!(t.effect, Effect::None | Effect::Outline | Effect::Highlight(_)) => self.stacked(item, t),
            Kind::Text(t) => {
                let names = self.names(item);
                let body = self.body(t, item.w, alpha);
                let straight = self.xfrm("a:xfrm", b, item.angle, [false; 2], false);
                self.sp(&names, true, &straight, "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>", &format!("<a:noFill/>{effects}"), &body)
            }
            Kind::Shape(s) => {
                let names = self.names(item);
                let own = || custom(&s.outline(item.w, item.h), [0.0, 0.0, item.w, item.h]);
                let geometry = if s.path.is_empty() { preset(s.kind, s.radius, item.w, item.h).unwrap_or_else(own) } else { own() };
                let paint = format!("{}{}{effects}", self.filled(&s.fill, item.w, item.h, alpha)?, self.line(&s.border, alpha, false, ""));
                let body = if s.text.is_empty() { String::new() } else { self.body(&s.text, item.w, alpha) };
                self.sp(&names, false, &xfrm, &geometry, &paint, &body)
            }
            Kind::Picture(p) => {
                let Some(id) = self.blip(&p.asset, &p.adjust)? else { return self.drawn(item) };
                let names = self.names(item);
                let geometry = preset(p.mask, p.radius, item.w, item.h).unwrap_or_else(|| custom(&super::shape::outline(p.mask, item.w, item.h, p.radius), [0.0, 0.0, item.w, item.h]));
                let c = p.crop;
                let cut = [c[0], c[1], 1.0 - c[0] - c[2], 1.0 - c[1] - c[3]].map(|v| (v * 100000.0).round() as i32);
                let see = if alpha < 0.999 { format!("<a:alphaModFix amt=\"{}\"/>", (alpha * 100000.0) as i32) } else { String::new() };
                format!(
                    "<p:pic><p:nvPicPr>{names}<p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"{id}\">{see}</a:blip><a:srcRect l=\"{}\" t=\"{}\" r=\"{}\" b=\"{}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{xfrm}{geometry}{}{effects}</p:spPr></p:pic>",
                    cut[0],
                    cut[1],
                    cut[2],
                    cut[3],
                    if p.border.width > 0.0 { self.line(&p.border, alpha, false, "") } else { String::new() }
                )
            }
            Kind::Line(l) => {
                let names = self.names(item);
                let tip = |t: Tip, tag: &str| match t {
                    Tip::None | Tip::Bar => String::new(),
                    Tip::Arrow => format!("<a:{tag} type=\"triangle\"/>"),
                    Tip::Circle => format!("<a:{tag} type=\"oval\"/>"),
                };
                let line = self.line(&l.stroke, alpha, false, &format!("{}{}", tip(l.start, "headEnd"), tip(l.end, "tailEnd")));
                let y = item.y + item.h / 2.0;
                let (sin, cos) = item.angle.to_radians().sin_cos();
                let (dx, dy) = (item.w * cos, item.w * sin);
                let c = item.center();
                let around = |w: f32, h: f32| [c[0] - w / 2.0, c[1] - h / 2.0, c[0] + w / 2.0, c[1] + h / 2.0];
                let ready = |name: &str| format!("<a:prstGeom prst=\"{name}\"><a:avLst/></a:prstGeom>");
                if l.way == Way::Arc {
                    // PowerPoint does not open files with connectors of a free form: arcs are shapes without a fill.
                    let geometry = custom(&super::line_path(l.way, item.w, item.h, 0.0), [0.0, 0.0, item.w, item.h]);
                    let xfrm = self.xfrm("a:xfrm", b, item.angle, item.flip, false);
                    return Ok(self.sp(&names, false, &xfrm, &geometry, &format!("<a:noFill/>{line}{effects}"), ""));
                }
                let (xfrm, geometry) = match l.way {
                    Way::Straight => (self.xfrm("a:xfrm", [item.x, y, item.x + item.w, y], item.angle, item.flip, false), ready("line")),
                    way => {
                        // Connectors start sideways; the ones that start downwards are the same, turned.
                        let sideways = way == Way::Corner || (way != Way::Tree && dx.abs() >= dy.abs());
                        let xfrm = if sideways { self.xfrm("a:xfrm", around(dx.abs(), dy.abs()), 0.0, [dx < 0.0, dy < 0.0], false) } else { self.xfrm("a:xfrm", around(dy.abs(), dx.abs()), 90.0, [dy < 0.0, dx > 0.0], false) };
                        (xfrm, ready(match way {
                            Way::Corner => "bentConnector2",
                            Way::Curve => "curvedConnector3",
                            _ => "bentConnector3",
                        }))
                    }
                };
                format!("<p:cxnSp><p:nvCxnSpPr>{names}<p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>{xfrm}{geometry}{line}{effects}</p:spPr></p:cxnSp>")
            }
            Kind::Table(t) if item.angle == 0.0 => {
                let names = self.names(item);
                let heights = t.heights(item.w, item.h);
                let mut out = format!(
                    "<p:graphicFrame><p:nvGraphicFramePr>{names}<p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>{}<a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr{}/><a:tblGrid>",
                    self.xfrm("p:xfrm", b, 0.0, [false; 2], false),
                    if t.header { " firstRow=\"1\"" } else { "" }
                );
                for c in 0..t.columns.len() {
                    let _ = write!(out, "<a:gridCol w=\"{}\"/>", self.emu(t.column(c).1 * item.w));
                }
                out.push_str("</a:tblGrid>");
                for (r, h) in heights.iter().enumerate() {
                    let _ = write!(out, "<a:tr h=\"{}\">", self.emu(*h));
                    for c in 0..t.columns.len() {
                        let cell = t.cell(r, c);
                        let pad = self.emu(cell.pad);
                        let color = if t.header && r == 0 { t.header_fill } else if (r + usize::from(!t.header)) % 2 == 0 { t.band } else { t.fill };
                        let border = Border { width: t.line_width, color: t.lines, dash: Dash::Solid };
                        let edges: String = ["lnL", "lnR", "lnT", "lnB"].iter().map(|e| self.line(&border, alpha, false, "").replacen("<a:ln", &format!("<a:{e}"), 1).replace("</a:ln>", &format!("</a:{e}>"))).collect();
                        let _ = write!(
                            out,
                            "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr marL=\"{pad}\" marR=\"{pad}\" marT=\"{half}\" marB=\"{half}\" anchor=\"ctr\">{edges}{}</a:tcPr></a:tc>",
                            self.paragraphs(&cell, alpha),
                            solid(color, alpha),
                            half = pad / 2
                        );
                    }
                    out.push_str("</a:tr>");
                }
                out + "</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"
            }
            _ => self.drawn(item)?,
        })
    }

    /// Text whose effect needs several copies of the letters.
    fn stacked(&mut self, item: &Item, t: &Text) -> String {
        let names = self.names(item);
        let mut parts = String::new();
        for pass in t.effect.passes(t.curve != 0.0) {
            let mut copy = Text { effect: Effect::None, ..t.clone() };
            let size = t.style().size;
            if let Some(c) = pass.color {
                copy.restyle(|s| s.color = c);
            }
            let id = self.id();
            let (dx, dy) = (pass.shift[0] * size, pass.shift[1] * size);
            let xfrm = self.xfrm("a:xfrm", [item.x + dx, item.y + dy, item.x + item.w + dx, item.y + item.h + dy], 0.0, [false; 2], false);
            let mut body = self.body(&copy, item.w, item.opacity * pass.alpha);
            if let Some(w) = pass.line {
                let ink = solid(copy.style().color, item.opacity * pass.alpha);
                body = body.replace(&format!("dirty=\"0\">{ink}"), &format!("dirty=\"0\"><a:ln w=\"{}\">{ink}<a:round/></a:ln><a:noFill/>", self.emu(size * w)));
            }
            parts += &self.sp(&format!("<p:cNvPr id=\"{id}\" name=\"Letters\"/>"), true, &xfrm, "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>", "<a:noFill/>", &body);
        }
        let b = [item.x, item.y, item.x + item.w, item.y + item.h];
        format!("<p:grpSp><p:nvGrpSpPr>{names}<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{}{}</p:grpSpPr>{parts}</p:grpSp>", self.xfrm("a:xfrm", b, item.angle, [false; 2], true), self.effects(&item.shadow))
    }

    /// Anything PowerPoint has no counterpart for, as a group of shapes.
    fn drawn(&mut self, item: &Item) -> Result<String> {
        let names = self.names(item);
        let (x, y, alpha) = (item.x, item.y, item.opacity);
        let mut parts = String::new();
        for op in render::ops(item) {
            let id = self.id();
            let name = |what: &str| format!("<p:cNvPr id=\"{id}\" name=\"{what}\"/>");
            match op {
                Op::Fill { path, fill: f, alpha: a } => {
                    let b = render::path_bounds(&path);
                    let xfrm = self.xfrm("a:xfrm", [x + b[0], y + b[1], x + b[2], y + b[3]], 0.0, [false; 2], false);
                    parts += &self.sp(&name("Shape"), false, &xfrm, &custom(&path, b), &format!("{}<a:ln><a:noFill/></a:ln>", fill(&f, a * alpha)), "");
                }
                Op::Stroke { path, border, round, alpha: a } => {
                    let b = render::path_bounds(&path);
                    let xfrm = self.xfrm("a:xfrm", [x + b[0], y + b[1], x + b[2], y + b[3]], 0.0, [false; 2], false);
                    let paint = format!("<a:noFill/>{}", self.line(&border, a * alpha, round, ""));
                    parts += &self.sp(&name("Line"), false, &xfrm, &custom(&path, b), &paint, "");
                }
                Op::Text { text, rect } => {
                    let xfrm = self.xfrm("a:xfrm", [x + rect[0], y + rect[1], x + rect[0] + rect[2], y + rect[1] + rect[3]], 0.0, [false; 2], false);
                    let body = self.body(&text, rect[2], alpha);
                    parts += &self.sp(&name("Text"), true, &xfrm, "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>", "<a:noFill/>", &body);
                }
                Op::Picture { .. } => {}
            }
        }
        let b = [x, y, x + item.w, y + item.h];
        Ok(format!("<p:grpSp><p:nvGrpSpPr>{names}<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{}{}</p:grpSpPr>{parts}</p:grpSp>", self.xfrm("a:xfrm", b, item.angle, item.flip, true), self.effects(&item.shadow)))
    }

    fn slide(&mut self, slide: &Slide) -> Result<String> {
        let [w, h] = self.design.size;
        let mut back = self.filled(&if slide.fill == Fill::None { Fill::Solid([255; 3]) } else { slide.fill }, w, h, 1.0)?;
        let mut items = String::new();
        if let Some(a) = self.design.assets.get(&slide.picture) {
            // The picture covers the slide; what sticks out is cut off.
            let (iw, ih) = (a.size[0] as f32, a.size[1] as f32);
            let [w, h] = self.design.size;
            let k = (w / iw).max(h / ih);
            let (cx, cy) = ((1.0 - w / (iw * k)) / 2.0, (1.0 - h / (ih * k)) / 2.0);
            if slide.picture_alpha > 0.999 {
                if let Some(id) = self.blip(&slide.picture, &Default::default())? {
                    let (x, y) = ((cx * 100000.0) as i32, (cy * 100000.0) as i32);
                    back = format!("<a:blipFill rotWithShape=\"1\"><a:blip r:embed=\"{id}\"/><a:srcRect l=\"{x}\" t=\"{y}\" r=\"{x}\" b=\"{y}\"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>");
                }
            } else {
                let picture = super::Picture { asset: slide.picture.clone(), crop: [cx, cy, 1.0 - 2.0 * cx, 1.0 - 2.0 * cy], ..Default::default() };
                items += &self.item(&Item { opacity: slide.picture_alpha, name: "Background picture".into(), ..Item::new(0.0, 0.0, w, h, Kind::Picture(picture)) })?;
            }
        }
        let mut i = 0;
        while i < slide.items.len() {
            let group = slide.items[i].group;
            let n = if group.is_some() { slide.items[i..].iter().take_while(|x| x.group == group).count() } else { 1 };
            let members = &slide.items[i..i + n];
            let mut inside = String::new();
            for item in members {
                inside += &self.item(item)?;
            }
            if n > 1 {
                let b = super::bounds_of(&members.iter().flat_map(|m| [[m.x, m.y], [m.x + m.w, m.y + m.h]]).collect::<Vec<_>>());
                let id = self.id();
                let _ = write!(items, "<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"{id}\" name=\"Group\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{}</p:grpSpPr>{inside}</p:grpSp>", self.xfrm("a:xfrm", b, 0.0, [false; 2], true));
            } else {
                items += &inside;
            }
            i += n;
        }
        let way = match slide.transition {
            Transition::None => "",
            // Moving along needs a newer PowerPoint than the format promises; it fades instead.
            Transition::Fade | Transition::Morph => "<p:fade/>",
            Transition::Slide => "<p:cover dir=\"l\"/>",
            Transition::Push => "<p:push dir=\"l\"/>",
            Transition::Up => "<p:push dir=\"u\"/>",
            Transition::Uncover => "<p:pull dir=\"l\"/>",
            Transition::Wipe => "<p:wipe dir=\"r\"/>",
            Transition::Split => "<p:split orient=\"vert\" dir=\"out\"/>",
            Transition::Blinds => "<p:blinds dir=\"vert\"/>",
            Transition::Zoom => "<p:zoom dir=\"in\"/>",
            Transition::Black => "<p:fade thruBlk=\"1\"/>",
        };
        let after = if slide.seconds > 0.0 { format!(" advTm=\"{}\"", (slide.seconds * 1000.0) as u32) } else { String::new() };
        let change = if way.is_empty() && after.is_empty() { String::new() } else { format!("<p:transition spd=\"med\"{after}>{way}</p:transition>") };
        Ok(format!(
            "{HEAD}<p:sld {NS}{}><p:cSld><p:bg><p:bgPr>{back}<a:effectLst/></p:bgPr></p:bg><p:spTree>{EMPTY_TREE}{items}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{change}</p:sld>",
            if slide.skip { " show=\"0\"" } else { "" }
        ))
    }
}

fn rels(list: &[(String, String, bool)]) -> String {
    let mut out = format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for (i, (kind, target, external)) in list.iter().enumerate() {
        let _ = write!(out, "<Relationship Id=\"rId{}\" Type=\"{REL}/{kind}\" Target=\"{}\"{}/>", i + 1, esc(target), if *external { " TargetMode=\"External\"" } else { "" });
    }
    out + "</Relationships>"
}

fn theme(d: &Design) -> String {
    let c = |i: usize| {
        let c = d.look.colors[i];
        format!("<a:srgbClr val=\"{:02X}{:02X}{:02X}\"/>", c[0], c[1], c[2])
    };
    let accents: String = [(1, 4), (2, 5), (3, 3), (4, 1), (5, 4), (6, 5)].iter().map(|(n, i)| format!("<a:accent{n}>{}</a:accent{n}>", c(*i))).collect();
    let font = |tag: &str, name: &str| format!("<a:{tag}><a:latin typeface=\"{}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:{tag}>", esc(name));
    let flat = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let line = format!("<a:ln w=\"9525\">{flat}</a:ln>");
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!(
        "{HEAD}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"PDF Studio\"><a:themeElements><a:clrScheme name=\"PDF Studio\"><a:dk1>{}</a:dk1><a:lt1>{}</a:lt1><a:dk2>{}</a:dk2><a:lt2>{}</a:lt2>{accents}<a:hlink>{}</a:hlink><a:folHlink>{}</a:folHlink></a:clrScheme><a:fontScheme name=\"PDF Studio\">{}{}</a:fontScheme><a:fmtScheme name=\"PDF Studio\"><a:fillStyleLst>{flat}{flat}{flat}</a:fillStyleLst><a:lnStyleLst>{line}{line}{line}</a:lnStyleLst><a:effectStyleLst>{effect}{effect}{effect}</a:effectStyleLst><a:bgFillStyleLst>{flat}{flat}{flat}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>",
        c(2), c(0), c(3), c(1), c(4), c(5), font("majorFont", &d.look.heading), font("minorFont", &d.look.body)
    )
}

/// The chosen slides as a PowerPoint file.
pub fn write(design: &Design, slides: &[usize], mut progress: impl FnMut(usize)) -> Result<Vec<u8>> {
    let mut media = BTreeMap::new();
    let mut files: Vec<(String, String)> = Vec::new();
    let mut kinds = String::new();
    let map = "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>";
    let chosen: Vec<&Slide> = slides.iter().filter_map(|i| design.slides.get(*i)).collect();
    let noted = chosen.iter().any(|s| !s.notes.trim().is_empty());
    let mut list = String::new();
    let mut main: Vec<(String, String, bool)> = vec![("slideMaster".into(), "slideMasters/slideMaster1.xml".into(), false)];
    for (n, slide) in chosen.iter().enumerate() {
        progress(n);
        let n = n + 1;
        let mut part = Part { design, k: design.pt * 12700.0, next: 1, rels: vec![("slideLayout".into(), "../slideLayouts/slideLayout1.xml".into(), false)], media: &mut media };
        let xml = part.slide(slide)?;
        let mut links = std::mem::take(&mut part.rels);
        if !slide.notes.trim().is_empty() {
            links.push(("notesSlide".into(), format!("../notesSlides/notesSlide{n}.xml"), false));
            let words: String = slide.notes.lines().map(|l| format!("<a:p><a:r><a:rPr lang=\"en-US\"/><a:t>{}</a:t></a:r></a:p>", esc(l))).collect();
            files.push((
                format!("ppt/notesSlides/notesSlide{n}.xml"),
                format!("{HEAD}<p:notes {NS}><p:cSld><p:spTree>{EMPTY_TREE}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Notes\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{words}</p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"),
            ));
            files.push((format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"), rels(&[("notesMaster".into(), "../notesMasters/notesMaster1.xml".into(), false), ("slide".into(), format!("../slides/slide{n}.xml"), false)])));
            let _ = write!(kinds, "<Override PartName=\"/ppt/notesSlides/notesSlide{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml\"/>");
        }
        files.push((format!("ppt/slides/slide{n}.xml"), xml));
        files.push((format!("ppt/slides/_rels/slide{n}.xml.rels"), rels(&links)));
        main.push(("slide".into(), format!("slides/slide{n}.xml"), false));
        let _ = write!(list, "<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + n, main.len());
        let _ = write!(kinds, "<Override PartName=\"/ppt/slides/slide{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>");
    }
    main.push(("theme".into(), "theme/theme1.xml".into(), false));
    let mut notes_master = String::new();
    if noted {
        main.push(("notesMaster".into(), "notesMasters/notesMaster1.xml".into(), false));
        notes_master = format!("<p:notesMasterIdLst><p:notesMasterId r:id=\"rId{}\"/></p:notesMasterIdLst>", main.len());
        let holder = |id: u32, name: &str, kind: &str, y: i64, h: i64, body: &str| {
            format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"{kind}\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"685800\" y=\"{y}\"/><a:ext cx=\"5486400\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>{body}</p:sp>")
        };
        let text = "<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Notes</a:t></a:r></a:p></p:txBody>";
        files.push((
            "ppt/notesMasters/notesMaster1.xml".into(),
            format!("{HEAD}<p:notesMaster {NS}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{EMPTY_TREE}{}{}</p:spTree></p:cSld>{map}</p:notesMaster>", holder(2, "Slide", "sldImg", 1143000, 3086100, ""), holder(3, "Notes", "body\" idx=\"1", 4400550, 3600450, text)),
        ));
        files.push(("ppt/notesMasters/_rels/notesMaster1.xml.rels".into(), rels(&[("theme".into(), "../theme/theme2.xml".into(), false)])));
        files.push(("ppt/theme/theme2.xml".into(), theme(design)));
        kinds += "<Override PartName=\"/ppt/notesMasters/notesMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml\"/><Override PartName=\"/ppt/theme/theme2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>";
    }
    let (w, h) = ((design.size[0] * design.pt * 12700.0).round().clamp(914400.0, 51206400.0) as i64, (design.size[1] * design.pt * 12700.0).round().clamp(914400.0, 51206400.0) as i64);
    files.push(("ppt/presentation.xml".into(), format!("{HEAD}<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>{notes_master}<p:sldIdLst>{list}</p:sldIdLst><p:sldSz cx=\"{w}\" cy=\"{h}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>")));
    files.push(("ppt/_rels/presentation.xml.rels".into(), rels(&main)));
    files.push((
        "ppt/slideMasters/slideMaster1.xml".into(),
        format!("{HEAD}<p:sldMaster {NS}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{EMPTY_TREE}</p:spTree></p:cSld>{map}<p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle/><p:bodyStyle/><p:otherStyle/></p:txStyles></p:sldMaster>"),
    ));
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string(), false);
    files.push(("ppt/slideMasters/_rels/slideMaster1.xml.rels".into(), rels(&[pair("slideLayout", "../slideLayouts/slideLayout1.xml"), pair("theme", "../theme/theme1.xml")])));
    files.push(("ppt/slideLayouts/slideLayout1.xml".into(), format!("{HEAD}<p:sldLayout {NS} type=\"blank\" preserve=\"1\"><p:cSld name=\"Blank\"><p:spTree>{EMPTY_TREE}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>")));
    files.push(("ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(), rels(&[pair("slideMaster", "../slideMasters/slideMaster1.xml")])));
    files.push(("ppt/theme/theme1.xml".into(), theme(design)));
    files.push(("docProps/core.xml".into(), format!("{HEAD}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>", esc(&design.name))));
    files.push((
        "_rels/.rels".into(),
        format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"ppt/presentation.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>"),
    ));
    files.insert(
        0,
        (
            "[Content_Types].xml".into(),
            format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>{kinds}</Types>"),
        ),
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let packed = zip::write::SimpleFileOptions::default();
    for (name, text) in &files {
        zip.start_file(name.as_str(), packed)?;
        zip.write_all(text.as_bytes())?;
    }
    for (name, bytes) in media.values() {
        zip.start_file(format!("ppt/media/{name}"), packed.compression_method(zip::CompressionMethod::Stored))?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}
