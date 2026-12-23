//! Writes designs as PDF: real text, sharp shapes, clickable links.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use ab_glyph::Font;
use anyhow::Result;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

use super::render::{self, Op, Xf};
use super::shape::{self, Seg};
use super::text::{self, Align, Effect, Face, FaceId, SKEW, Text};
use super::{Adjust, Assets, Dash, Design, Fill, Item, Rgb};

struct FontUse {
    name: String,
    id: ObjectId,
    face: Face,
    family: String,
    used: BTreeMap<u16, char>,
}

struct Writer<'a> {
    doc: Document,
    assets: &'a Assets,
    fonts: HashMap<FaceId, FontUse>,
    pictures: HashMap<String, String>,
    states: BTreeMap<u32, String>,
    objects: Dictionary,
    shadings: Dictionary,
}

fn color(out: &mut String, c: Rgb, stroke: bool) {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let _ = writeln!(out, "{r:.4} {g:.4} {b:.4} {}", if stroke { "RG" } else { "rg" });
}

fn path(out: &mut String, path: &[Seg]) {
    for s in path {
        let _ = match s {
            Seg::Move(p) => writeln!(out, "{:.3} {:.3} m", p[0], p[1]),
            Seg::Line(p) => writeln!(out, "{:.3} {:.3} l", p[0], p[1]),
            Seg::Curve(a, b, c) => writeln!(out, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c", a[0], a[1], b[0], b[1], c[0], c[1]),
            Seg::Close => writeln!(out, "h"),
        };
    }
}

fn matrix(out: &mut String, xf: &Xf) {
    let m = xf.0;
    let _ = writeln!(out, "{:.6} {:.6} {:.6} {:.6} {:.4} {:.4} cm", m[0], m[1], m[2], m[3], m[4], m[5]);
}

impl Writer<'_> {
    fn state(&mut self, alpha: f32) -> String {
        let key = (alpha.clamp(0.0, 1.0) * 1000.0).round() as u32;
        self.states.entry(key).or_insert_with(|| format!("A{key}")).clone()
    }

    fn font(&mut self, face: Face, family: &str) -> &mut FontUse {
        let n = self.fonts.len();
        let doc = &mut self.doc;
        self.fonts.entry(face.id).or_insert_with(|| FontUse { name: format!("F{n}"), id: doc.new_object_id(), face, family: family.into(), used: BTreeMap::new() })
    }

    fn rgba(&mut self, img: &image::RgbaImage, lossy: bool) -> Result<ObjectId> {
        let mut dict = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => img.width() as i64, "Height" => img.height() as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8 };
        if img.pixels().any(|p| p[3] < 255) {
            let mut mask = Stream::new(
                dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => img.width() as i64, "Height" => img.height() as i64, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 },
                img.pixels().map(|p| p[3]).collect(),
            );
            mask.compress()?;
            dict.set("SMask", self.doc.add_object(mask));
        }
        let rgb: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        let stream = if lossy {
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode(&rgb, img.width(), img.height(), image::ExtendedColorType::Rgb8)?;
            dict.set("Filter", "DCTDecode");
            Stream::new(dict, out).with_compression(false)
        } else {
            let mut stream = Stream::new(dict, rgb);
            stream.compress()?;
            stream
        };
        Ok(self.doc.add_object(stream))
    }

    fn object(&mut self, id: ObjectId) -> String {
        let name = format!("X{}", self.objects.len());
        self.objects.set(name.clone(), id);
        name
    }

    fn picture(&mut self, asset: &str, adjust: &Adjust) -> Result<Option<String>> {
        let key = format!("{asset} {adjust:?}");
        if let Some(name) = self.pictures.get(&key) {
            return Ok(Some(name.clone()));
        }
        let Some(a) = self.assets.get(asset) else { return Ok(None) };
        let id = if a.jpeg() && adjust.plain() {
            let dict = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => a.size[0] as i64, "Height" => a.size[1] as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode" };
            self.doc.add_object(Stream::new(dict, a.bytes.clone()).with_compression(false))
        } else {
            self.rgba(&adjusted(a, adjust), a.jpeg())?
        };
        let name = self.object(id);
        self.pictures.insert(key, name.clone());
        Ok(Some(name))
    }

    fn text(&mut self, out: &mut String, t: &Text, rect: [f32; 4]) {
        let layout = t.layout(rect[2]);
        let top = t.top(&layout, rect[3]);
        let _ = writeln!(out, "q");
        matrix(out, &Xf([1.0, 0.0, 0.0, 1.0, rect[0], rect[1]]));
        let boxes = render::text_boxes(t, &layout, top);
        if let Effect::Highlight(c) = t.effect {
            color(out, c, false);
            for (b, _) in boxes.iter().filter(|b| b.1.is_none()) {
                path(out, &shape::round_rect(b[0], b[1], b[2], b[3], b[3] * 0.12));
                let _ = writeln!(out, "f");
            }
        }
        for pass in t.effect.passes(t.curve != 0.0) {
            self.letters(out, t, &layout, top, &pass);
        }
        for (b, run) in &boxes {
            if let Some(run) = run {
                color(out, t.runs[*run].style.color, false);
                let _ = writeln!(out, "{:.3} {:.3} {:.3} {:.3} re f", b[0], b[1], b[2], b[3]);
            }
        }
        let _ = writeln!(out, "Q");
    }

    fn letters(&mut self, out: &mut String, t: &Text, layout: &text::Layout, top: f32, pass: &text::Pass) {
        let _ = writeln!(out, "q");
        if pass.alpha < 0.999 {
            let state = self.state(pass.alpha);
            let _ = writeln!(out, "/{state} gs");
        }
        let _ = writeln!(out, "BT");
        let bent = layout.bend.is_some();
        for line in &layout.lines {
            // Letters that follow each other in one font are written as one piece.
            let mut pieces: Vec<(usize, Face, f32, String, f32)> = Vec::new();
            if let Some((marker, x, run)) = &line.marker {
                pieces.push((*run, text::face(&t.runs[*run].style), *x, marker.clone(), 0.0));
            }
            let mut fresh = true;
            for g in &line.glyphs {
                match pieces.last_mut() {
                    Some(p) if !bent && !fresh && p.0 == g.run && p.1.id == g.face.id => p.3.push(g.ch),
                    _ => pieces.push((g.run, g.face, g.x, g.ch.to_string(), t.spacing / 1000.0 * t.runs[g.run].style.size)),
                }
                fresh = t.align == Align::Justify && g.ch == ' ';
            }
            for (run, face, x, words, spacing) in pieces {
                let style = &t.runs[run].style;
                let font = self.font(face, &style.font);
                let mut codes = String::new();
                for ch in words.chars() {
                    let id = face.font.glyph_id(ch).0;
                    font.used.entry(id).or_insert(ch);
                    let _ = write!(codes, "{id:04X}");
                }
                let _ = writeln!(out, "/{} {:.3} Tf {spacing:.4} Tc", font.name, style.size);
                color(out, pass.color.unwrap_or(style.color), pass.line.is_some());
                if let Some(w) = pass.line {
                    let _ = writeln!(out, "1 Tr {:.3} w 1 j", style.size * w);
                }
                let (dx, dy) = (pass.shift[0] * style.size, pass.shift[1] * style.size);
                let lean = if face.skew { SKEW } else { 0.0 };
                if bent {
                    let half = words.chars().next().map(|c| face.advance(c)).unwrap_or(0.0) * style.size / 2.0;
                    let spot = layout.spot(x + half, top + line.base);
                    let (s, c) = spot.turn.sin_cos();
                    let (px, py) = (spot.at[0] - half * c + dx, spot.at[1] - half * s + dy);
                    let _ = writeln!(out, "{c:.5} {s:.5} {:.5} {:.5} {px:.3} {py:.3} Tm <{codes}> Tj", s + lean * c, -c + lean * s);
                    continue;
                }
                let _ = writeln!(out, "1 0 {lean} -1 {:.3} {:.3} Tm <{codes}> Tj", x + dx, top + line.base + dy);
            }
        }
        let _ = writeln!(out, "ET\nQ");
    }

    fn op(&mut self, out: &mut String, op: &Op) -> Result<()> {
        let _ = writeln!(out, "q");
        let alpha = match op {
            Op::Fill { alpha, .. } | Op::Stroke { alpha, .. } | Op::Picture { alpha, .. } => *alpha,
            Op::Text { .. } => 1.0,
        };
        if alpha < 0.999 {
            let state = self.state(alpha);
            let _ = writeln!(out, "/{state} gs");
        }
        match op {
            Op::Fill { path: p, fill, .. } => match *fill {
                Fill::None => {}
                Fill::Solid(c) => {
                    color(out, c, false);
                    path(out, p);
                    let _ = writeln!(out, "f");
                }
                Fill::Gradient { from, to, angle, radial } => {
                    let (a, b) = render::gradient_ends(render::path_bounds(p), angle, radial);
                    let real = |v: &[f32]| Object::Array(v.iter().map(|v| Object::Real(*v)).collect());
                    let part = |c: Rgb| real(&c.map(|v| v as f32 / 255.0));
                    let coords = if radial { real(&[a[0], a[1], 0.0, a[0], a[1], (b[0] - a[0]).abs()]) } else { real(&[a[0], a[1], b[0], b[1]]) };
                    let shading = dictionary! {
                        "ShadingType" => if radial { 3 } else { 2 },
                        "ColorSpace" => "DeviceRGB",
                        "Coords" => coords,
                        "Extend" => vec![Object::Boolean(true), Object::Boolean(true)],
                        "Function" => dictionary! { "FunctionType" => 2, "Domain" => real(&[0.0, 1.0]), "C0" => part(from), "C1" => part(to), "N" => 1 },
                    };
                    let name = format!("S{}", self.shadings.len());
                    let id = self.doc.add_object(shading);
                    self.shadings.set(name.clone(), id);
                    path(out, p);
                    let _ = writeln!(out, "W n /{name} sh");
                }
                Fill::Pattern { pattern, ink, paper, size } => {
                    path(out, p);
                    let _ = writeln!(out, "W n");
                    color(out, paper, false);
                    path(out, p);
                    let _ = writeln!(out, "f");
                    color(out, ink, false);
                    path(out, &render::pattern(pattern, size, render::path_bounds(p)));
                    let _ = writeln!(out, "f");
                }
            },
            Op::Stroke { path: p, border, round, .. } => {
                color(out, border.color, true);
                let (on, off) = render::dash_lengths(border);
                let round = *round || border.dash == Dash::Dotted;
                let _ = writeln!(out, "{:.3} w {} J {} j 5 M", border.width, i32::from(round), i32::from(round));
                if border.dash != Dash::Solid {
                    let _ = writeln!(out, "[{on:.3} {off:.3}] 0 d");
                }
                path(out, p);
                let _ = writeln!(out, "S");
            }
            Op::Picture { asset, rect, clip, adjust, .. } => {
                if let Some(name) = self.picture(asset, adjust)? {
                    path(out, clip);
                    let _ = writeln!(out, "W n");
                    let _ = writeln!(out, "{:.4} 0 0 {:.4} {:.4} {:.4} cm /{name} Do", rect[2], -rect[3], rect[0], rect[1] + rect[3]);
                }
            }
            Op::Text { text, rect } => self.text(out, text, *rect),
        }
        let _ = writeln!(out, "Q");
        Ok(())
    }

    fn item(&mut self, out: &mut String, item: &Item, resources: ObjectId, page: [f32; 2]) -> Result<()> {
        if item.opacity <= 0.0 {
            return Ok(());
        }
        let mut body = String::new();
        if item.shadow.is_some_and(|s| s.alpha > 0.0) {
            // Two pixels per point are plenty for something blurred.
            let k = 1.0f32.min(1400.0 / item.w.max(item.h));
            if let Some(l) = render::layer(item, self.assets, &Xf::scale(k).after(&Xf::of(item)), 0.0, true, None) {
                let (w, h) = (l.canvas.w as f32 / k, l.canvas.h as f32 / k);
                let id = self.rgba(&l.canvas.into_image(), false)?;
                let name = self.object(id);
                let _ = writeln!(body, "q {w:.4} 0 0 {:.4} {:.4} {:.4} cm /{name} Do Q", -h, l.x as f32 / k, l.y as f32 / k + h);
            }
        }
        let _ = writeln!(body, "q");
        matrix(&mut body, &Xf::of(item));
        for op in render::ops(item) {
            match render::flip(item) {
                Some(f) if !matches!(op, Op::Text { .. }) => {
                    let _ = writeln!(body, "q");
                    matrix(&mut body, &f);
                    self.op(&mut body, &op)?;
                    let _ = writeln!(body, "Q");
                }
                _ => self.op(&mut body, &op)?,
            }
        }
        let _ = writeln!(body, "Q");
        if item.opacity < 0.999 {
            // As one see-through group, so that parts that overlap do not show through each other.
            let dict = dictionary! {
                "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![Object::Real(-page[0]), Object::Real(-page[1]), Object::Real(page[0] * 2.0), Object::Real(page[1] * 2.0)],
                "Group" => dictionary! { "S" => "Transparency", "I" => true, "CS" => "DeviceRGB" }, "Resources" => resources,
            };
            let mut stream = Stream::new(dict, body.into_bytes());
            stream.compress()?;
            let id = self.doc.add_object(stream);
            let name = self.object(id);
            let state = self.state(item.opacity);
            let _ = writeln!(out, "q /{state} gs /{name} Do Q");
        } else {
            out.push_str(&body);
        }
        Ok(())
    }

    fn embed(&mut self, font: &FontUse) -> Result<()> {
        let bytes = font.face.bytes();
        let em = font.face.em();
        let data = subset(bytes, &font.used).unwrap_or_else(|| bytes.to_vec());
        let mut file = Stream::new(dictionary! { "Length1" => data.len() as i64 }, data);
        file.compress()?;
        let file = self.doc.add_object(file);
        let (bold, italic) = match font.face.id {
            FaceId::Bundled(_, b, i) | FaceId::System(_, b, i) => (b, i),
        };
        let style = match (bold, italic) {
            (true, true) => "-BoldItalic",
            (true, false) => "-Bold",
            (false, true) => "-Italic",
            _ => "",
        };
        let family: String = font.family.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let n: usize = font.name[1..].parse().unwrap_or(0);
        let tag: String = (0..6).map(|i| (b'A' + ((n + i * 7) % 26) as u8) as char).collect();
        let name = Object::Name(format!("{tag}+{}{style}", if family.is_empty() { "Font" } else { &family }).into_bytes());
        let up = (font.face.font.ascent_unscaled() / em * 1000.0) as i64;
        let down = (font.face.font.descent_unscaled() / em * 1000.0) as i64;
        let descriptor = self.doc.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => name.clone(), "Flags" => 32 + if italic { 64 } else { 0 },
            "FontBBox" => vec![(-500).into(), down.into(), 1500.into(), up.into()], "ItalicAngle" => if italic { -12 } else { 0 },
            "Ascent" => up, "Descent" => down, "CapHeight" => 700, "StemV" => if bold { 140 } else { 80 }, "FontFile2" => file,
        });
        let widths: Vec<Object> = font.used.keys().flat_map(|id| [Object::Integer(*id as i64), Object::Array(vec![Object::Real(font.face.font.h_advance_unscaled(ab_glyph::GlyphId(*id)) / em * 1000.0)])]).collect();
        let cid = self.doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => name.clone(),
            "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 },
            "FontDescriptor" => descriptor, "W" => widths, "CIDToGIDMap" => "Identity", "DW" => 1000,
        });
        let mut map = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Letters def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
        let all: Vec<_> = font.used.iter().collect();
        for part in all.chunks(100) {
            let _ = writeln!(map, "{} beginbfchar", part.len());
            for (id, ch) in part {
                let units: String = ch.encode_utf16(&mut [0; 2]).iter().map(|u| format!("{u:04X}")).collect();
                let _ = writeln!(map, "<{id:04X}> <{units}>");
            }
            map.push_str("endbfchar\n");
        }
        map.push_str("endcmap end end");
        let mut map = Stream::new(Dictionary::new(), map.into_bytes());
        map.compress()?;
        let map = self.doc.add_object(map);
        self.doc.objects.insert(font.id, Object::Dictionary(dictionary! { "Type" => "Font", "Subtype" => "Type0", "BaseFont" => name, "Encoding" => "Identity-H", "DescendantFonts" => vec![cid.into()], "ToUnicode" => map }));
        Ok(())
    }
}

/// A picture with its corrections worked in.
pub fn adjusted(asset: &super::Asset, adjust: &Adjust) -> image::RgbaImage {
    let mut img = asset.levels()[0].clone();
    if !adjust.plain() {
        for p in img.pixels_mut() {
            let c = adjust.apply([p[0] as f32, p[1] as f32, p[2] as f32]);
            (p[0], p[1], p[2]) = (c[0] as u8, c[1] as u8, c[2] as u8);
        }
    }
    img
}

/// A copy of a TrueType font in which only the used letters are left.
fn subset(font: &[u8], used: &BTreeMap<u16, char>) -> Option<Vec<u8>> {
    let be16 = |b: &[u8], at: usize| Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]) as usize);
    let be32 = |b: &[u8], at: usize| Some(u32::from_be_bytes([*b.get(at)?, *b.get(at + 1)?, *b.get(at + 2)?, *b.get(at + 3)?]) as usize);
    let table = |tag: &[u8; 4]| -> Option<&[u8]> {
        let r = (0..be16(font, 4)?).map(|i| 12 + i * 16).find(|r| font.get(*r..r + 4) == Some(&tag[..]))?;
        let from = be32(font, r + 8)?;
        font.get(from..from + be32(font, r + 12)?)
    };
    let (head, maxp, loca, glyf) = (table(b"head")?, table(b"maxp")?, table(b"loca")?, table(b"glyf")?);
    let long = be16(head, 50)? == 1;
    let count = be16(maxp, 4)?;
    let at = |i: usize| if long { be32(loca, i * 4) } else { be16(loca, i * 2).map(|v| v * 2) };
    let glyph = |i: usize| glyf.get(at(i)?..at(i + 1)?);
    let mut keep = vec![false; count];
    let mut todo: Vec<usize> = std::iter::once(0).chain(used.keys().map(|i| *i as usize)).collect();
    while let Some(i) = todo.pop() {
        if i >= count || std::mem::replace(&mut keep[i], true) {
            continue;
        }
        let g = glyph(i)?;
        // Letters put together from others need those too.
        if g.len() > 10 && g[0] & 0x80 != 0 {
            let mut p = 10;
            loop {
                let flags = be16(g, p)?;
                todo.push(be16(g, p + 2)?);
                p += 4 + if flags & 1 != 0 { 4 } else { 2 } + if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
                if flags & 0x20 == 0 {
                    break;
                }
            }
        }
    }
    let (mut new_glyf, mut new_loca) = (Vec::new(), Vec::new());
    for (i, keep) in keep.iter().enumerate() {
        new_loca.extend((new_glyf.len() as u32).to_be_bytes());
        if *keep {
            new_glyf.extend_from_slice(glyph(i)?);
            new_glyf.resize(new_glyf.len().next_multiple_of(4), 0);
        }
    }
    new_loca.extend((new_glyf.len() as u32).to_be_bytes());
    let mut head = head.to_vec();
    head[50..52].copy_from_slice(&[0, 1]);
    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"head", head), (b"maxp", maxp.to_vec()), (b"loca", new_loca), (b"glyf", new_glyf), (b"hhea", table(b"hhea")?.to_vec()), (b"hmtx", table(b"hmtx")?.to_vec())];
    for tag in [b"cvt ", b"fpgm", b"prep"] {
        tables.extend(table(tag).map(|t| (tag, t.to_vec())));
    }
    Some(crate::fonts::font_file(&tables))
}

/// The chosen slides as a PDF.
pub fn write(design: &Design, slides: &[usize], mut progress: impl FnMut(usize)) -> Result<Vec<u8>> {
    let mut w = Writer { doc: Document::with_version("1.7"), assets: &design.assets, fonts: HashMap::new(), pictures: HashMap::new(), states: BTreeMap::new(), objects: Dictionary::new(), shadings: Dictionary::new() };
    let (pages, resources) = (w.doc.new_object_id(), w.doc.new_object_id());
    let k = design.pt;
    let (pw, ph) = (design.size[0] * k, design.size[1] * k);
    let mut kids: Vec<Object> = Vec::new();
    for (n, index) in slides.iter().enumerate() {
        progress(n);
        let Some(slide) = design.slides.get(*index) else { continue };
        let mut out = format!("{k} 0 0 {} 0 {ph:.4} cm\n", -k);
        for op in render::background(slide, &design.assets, design.size) {
            w.op(&mut out, &op)?;
        }
        let mut links: Vec<Object> = Vec::new();
        for item in slide.items.iter().filter(|i| !i.hidden) {
            w.item(&mut out, item, resources, design.size)?;
            if !item.link.trim().is_empty() {
                let b = item.bounds();
                let rect: Vec<Object> = [b[0] * k, ph - b[3] * k, b[2] * k, ph - b[1] * k].map(Object::Real).to_vec();
                let action = dictionary! { "S" => "URI", "URI" => crate::pdf::secure::pdf_string(&web_address(&item.link)) };
                links.push(w.doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => rect, "Border" => vec![0.into(), 0.into(), 0.into()], "A" => action }).into());
            }
        }
        let mut stream = Stream::new(Dictionary::new(), out.into_bytes());
        stream.compress()?;
        let content = w.doc.add_object(stream);
        let mut page = dictionary! { "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), Object::Real(pw), Object::Real(ph)], "Contents" => content, "Resources" => resources };
        if !links.is_empty() {
            page.set("Annots", links);
        }
        kids.push(w.doc.add_object(page).into());
    }
    let fonts = std::mem::take(&mut w.fonts);
    let mut names = Dictionary::new();
    for font in fonts.values() {
        w.embed(font)?;
        names.set(font.name.clone(), font.id);
    }
    let mut states = Dictionary::new();
    for (key, name) in &w.states {
        let a = Object::Real(*key as f32 / 1000.0);
        states.set(name.clone(), dictionary! { "Type" => "ExtGState", "ca" => a.clone(), "CA" => a });
    }
    let all = dictionary! { "Font" => names, "XObject" => std::mem::take(&mut w.objects), "ExtGState" => states, "Shading" => std::mem::take(&mut w.shadings) };
    let mut doc = w.doc;
    doc.objects.insert(resources, Object::Dictionary(all));
    let count = kids.len() as i64;
    doc.objects.insert(pages, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    let info = doc.add_object(dictionary! { "Title" => crate::pdf::secure::pdf_string(&design.name), "Producer" => crate::pdf::secure::pdf_string(&crate::pdf::producer()) });
    doc.trailer.set("Info", info);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)?;
    Ok(bytes)
}

/// An address as typed, completed so that it opens.
pub fn web_address(link: &str) -> String {
    let link = link.trim();
    if link.contains("://") || link.starts_with("mailto:") || link.starts_with("tel:") {
        link.into()
    } else if link.contains('@') && !link.contains('/') {
        format!("mailto:{link}")
    } else {
        format!("https://{link}")
    }
}
