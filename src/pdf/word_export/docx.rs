//! Writes the document as a Word file.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use anyhow::Result;

use super::layout::{Align, Block, Cell, Context, Float, Marker, Merge, Para, Piece, Row, Table, VAlign};
use super::page::{Area, Look, Picture, Target};

/// Header or footer text.
pub struct Margin {
    pub key: String,
    pub footer: bool,
    pub size: [f32; 2],
    pub blocks: Vec<Block>,
    /// Distance from the edge of the page.
    pub distance: f32,
    /// Where it ends towards the body.
    pub limit: f32,
}

#[derive(Default)]
pub struct Section {
    pub size: [f32; 2],
    /// Left, top, right, bottom.
    pub margins: [f32; 4],
    pub header: Option<usize>,
    pub footer: Option<usize>,
    /// Width of each column and the room behind it.
    pub columns: Vec<(f32, f32)>,
    pub first_of_page: bool,
    pub blocks: Vec<Block>,
}

#[derive(Default)]
pub struct Doc {
    pub sections: Vec<Section>,
    pub margins: Vec<Margin>,
    /// Printed page numbers minus page positions.
    pub offset: i64,
}

/// Height some blocks take in Word.
pub fn height(blocks: &[Block]) -> f32 {
    blocks
        .iter()
        .map(|b| match b {
            Block::Para(p) => p.before + p.total() + p.after,
            Block::Table(t) => t.total(),
        })
        .sum()
}

fn tw(points: f32) -> i32 {
    (points * 20.0).round() as i32
}

fn emu(points: f32) -> i64 {
    (points * 12700.0).round() as i64
}

fn hex(c: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if (c as u32) < 32 && !matches!(c, '\t' | '\n') || matches!(c as u32, 0xFFFE | 0xFFFF) => {}
            c => out.push(c),
        }
    }
    out
}

const NAMES: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" mc:Ignorable="w14 wp14""#;
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// One part of the package (the body, a header or a footer) while it is written.
struct Part<'a> {
    ctx: &'a Context,
    media: &'a mut Vec<Picture>,
    xml: String,
    /// Kind, target, external.
    rels: Vec<(&'static str, String, bool)>,
    ids: &'a mut u32,
}

fn run_look(look: &Look, spacing: f32) -> String {
    let font = escape(&look.font);
    let mut out = format!(r#"<w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:eastAsia="{font}" w:cs="{font}"/>"#);
    if look.bold {
        out.push_str("<w:b/><w:bCs/>");
    }
    if look.italic {
        out.push_str("<w:i/><w:iCs/>");
    }
    if look.strike {
        out.push_str("<w:strike/>");
    }
    if look.color != [0, 0, 0] {
        let _ = write!(out, r#"<w:color w:val="{}"/>"#, hex(look.color));
    }
    if tw(spacing) != 0 {
        let _ = write!(out, r#"<w:spacing w:val="{}"/>"#, tw(spacing));
    }
    let size = ((look.size * 2.0).round() as i32).clamp(2, 3276);
    let _ = write!(out, r#"<w:sz w:val="{size}"/><w:szCs w:val="{size}"/>"#);
    if look.underline {
        out.push_str(r#"<w:u w:val="single"/>"#);
    }
    if let Some(color) = look.shade {
        let _ = write!(out, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, hex(color));
    }
    match look.raised {
        1 => out.push_str(r#"<w:vertAlign w:val="superscript"/>"#),
        -1 => out.push_str(r#"<w:vertAlign w:val="subscript"/>"#),
        _ => {}
    }
    out
}

fn border(name: &str, line: Option<(f32, [u8; 3])>, space: f32) -> String {
    match line {
        Some((width, color)) => format!(r#"<w:{name} w:val="single" w:sz="{}" w:space="{}" w:color="{}"/>"#, ((width * 8.0).round() as i32).clamp(2, 96), (space.round() as i32).clamp(0, 31), hex(color)),
        None => String::new(),
    }
}

impl Part<'_> {
    fn id(&mut self) -> u32 {
        *self.ids += 1;
        *self.ids
    }

    fn rel(&mut self, kind: &'static str, target: String, external: bool) -> String {
        let at = self.rels.iter().position(|r| r.0 == kind && r.1 == target).unwrap_or_else(|| {
            self.rels.push((kind, target, external));
            self.rels.len() - 1
        });
        format!("rId{}", at + 1)
    }

    fn picture(&mut self, picture: &Picture) -> String {
        let at = self.media.iter().position(|m| m.bytes == picture.bytes).unwrap_or_else(|| {
            self.media.push(picture.clone());
            self.media.len() - 1
        });
        let name = format!("media/image{}.{}", at + 1, if picture.jpeg { "jpeg" } else { "png" });
        let (rel, id) = (self.rel("image", name, false), self.id());
        let (w, h) = (emu(picture.area[2] - picture.area[0]), emu(picture.area[3] - picture.area[1]));
        format!(
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{id}" name="Picture {id}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rel}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>"#
        )
    }

    /// A drawing at a fixed place of the page.
    fn anchor(&mut self, area: &Area, behind: bool, order: u32, graphic: &str) {
        let id = self.id();
        let (w, h) = (emu(area[2] - area[0]).max(1), emu(area[3] - area[1]).max(1));
        let _ = write!(
            self.xml,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="{order}" behindDoc="{}" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionV><wp:extent cx="{w}" cy="{h}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/><wp:docPr id="{id}" name="Object {id}"/><wp:cNvGraphicFramePr/>{graphic}</wp:anchor>"#,
            i32::from(behind),
            emu(area[0]),
            emu(area[1])
        );
    }

    fn float(&mut self, float: &Float, order: u32) {
        match float {
            Float::Picture(p) => {
                let graphic = self.picture(p);
                self.xml.push_str("<w:r><w:drawing>");
                self.anchor(&p.area, p.behind, order, &graphic);
                self.xml.push_str("</w:drawing></w:r>");
            }
            Float::Box { area, fill, line, behind } => {
                let paint = fill.map(|c| format!(r#"<a:solidFill><a:srgbClr val="{}"/></a:solidFill>"#, hex(c))).unwrap_or("<a:noFill/>".into());
                let edge = line.map(|(w, c)| format!(r#"<a:ln w="{}"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln>"#, emu(w), hex(c))).unwrap_or("<a:ln><a:noFill/></a:ln>".into());
                let (w, h) = (emu(area[2] - area[0]).max(1), emu(area[3] - area[1]).max(1));
                let graphic = format!(
                    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{paint}{edge}</wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic>"#
                );
                self.xml.push_str(r#"<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>"#);
                self.anchor(area, *behind, order, &graphic);
                self.xml.push_str("</w:drawing></mc:Choice></mc:AlternateContent></w:r>");
            }
            Float::Text { line, angle, behind } => {
                // A text box turned around its middle.
                let (width, height) = ((line.x1 - line.x0) * 1.04 + 0.6 * line.size, 1.3 * line.size);
                let (sin, cos) = angle.to_radians().sin_cos();
                let (along, up) = ((line.x1 - line.x0) / 2.0, 0.3 * line.size);
                let (cx, cy) = (line.x0 + cos * along - sin * up, line.base - sin * along - cos * up);
                let area = [cx - width / 2.0, cy - height / 2.0, cx + width / 2.0, cy + height / 2.0];
                let text: String = line.glyphs.iter().map(|g| g.ch).collect();
                let look = run_look(&line.glyphs[0].look, 0.0);
                let turn = ((360.0 - angle).rem_euclid(360.0) * 60000.0) as i64;
                let (w, h) = (emu(width), emu(height));
                let graphic = format!(
                    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm rot="{turn}"><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:jc w:val="center"/></w:pPr><w:r><w:rPr>{look}</w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr rot="0" vert="horz" wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="ctr"/></wps:wsp></a:graphicData></a:graphic>"#,
                    escape(&text)
                );
                self.xml.push_str(r#"<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>"#);
                self.anchor(&area, *behind, order, &graphic);
                self.xml.push_str("</w:drawing></mc:Choice></mc:AlternateContent></w:r>");
            }
        }
    }

    fn field(&mut self, code: &str, look: &Look) {
        let look = run_look(look, 0.0);
        let _ = write!(
            self.xml,
            r#"<w:r><w:rPr>{look}</w:rPr><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:rPr>{look}</w:rPr><w:instrText xml:space="preserve"> {code} </w:instrText></w:r><w:r><w:rPr>{look}</w:rPr><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:rPr>{look}</w:rPr><w:t>1</w:t></w:r><w:r><w:rPr>{look}</w:rPr><w:fldChar w:fldCharType="end"/></w:r>"#
        );
    }

    fn piece(&mut self, piece: &Piece) {
        match piece {
            Piece::Text(text, look, spacing) => {
                let mut end = "";
                if look.link > 0 {
                    match &self.ctx.links[look.link - 1] {
                        Target::Web(url) => {
                            let rel = self.rel("hyperlink", url.clone(), true);
                            let _ = write!(self.xml, r#"<w:hyperlink r:id="{rel}" w:history="1">"#);
                        }
                        Target::Page(i) => {
                            let _ = write!(self.xml, r#"<w:hyperlink w:anchor="_page{}" w:history="1">"#, i + 1);
                        }
                    }
                    end = "</w:hyperlink>";
                }
                let _ = write!(self.xml, r#"<w:r><w:rPr>{}</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>{end}"#, run_look(look, *spacing), escape(text));
            }
            Piece::Tab(look) => {
                let _ = write!(self.xml, "<w:r><w:rPr>{}</w:rPr><w:tab/></w:r>", run_look(&Look { underline: false, link: 0, ..look.clone() }, 0.0));
            }
            Piece::Picture(p) => {
                let graphic = self.picture(p);
                let id = self.id();
                let (w, h) = (emu(p.area[2] - p.area[0]), emu(p.area[3] - p.area[1]));
                let _ = write!(self.xml, r#"<w:r><w:rPr><w:sz w:val="2"/></w:rPr><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{id}" name="Picture {id}"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr>{graphic}</wp:inline></w:drawing></w:r>"#);
            }
            Piece::PageNumber(look) => self.field("PAGE", look),
            Piece::PageCount(look) => self.field("NUMPAGES", look),
        }
    }

    fn para(&mut self, p: &Para, section: &str) {
        self.xml.push_str("<w:p><w:pPr>");
        if p.heading > 0 {
            let _ = write!(self.xml, r#"<w:pStyle w:val="Heading{}"/>"#, p.heading);
        }
        if p.page_break {
            self.xml.push_str("<w:pageBreakBefore/>");
        }
        if let Some([x, y, w]) = p.frame {
            let _ = write!(self.xml, r#"<w:framePr w:w="{}" w:wrap="around" w:hAnchor="page" w:vAnchor="page" w:x="{}" w:y="{}"/>"#, tw(w), tw(x).max(1), tw(y).max(1));
        }
        self.xml.push_str("<w:widowControl w:val=\"0\"/>");
        if let Some(list) = p.list {
            let _ = write!(self.xml, r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr>"#, list + 1);
        }
        if let Some((rule, gap)) = &p.border {
            let _ = write!(self.xml, "<w:pBdr>{}</w:pBdr>", border("bottom", Some((rule.width, rule.color)), *gap));
        }
        if !p.tabs.is_empty() {
            self.xml.push_str("<w:tabs>");
            for tab in &p.tabs {
                let _ = write!(self.xml, r#"<w:tab w:val="{}"{} w:pos="{}"/>"#, if tab.right { "right" } else { "left" }, if tab.dots { " w:leader=\"dot\"" } else { "" }, tw(tab.at));
            }
            self.xml.push_str("</w:tabs>");
        }
        let (line, rule) = match p.exact {
            Some(h) => (tw(h).max(1), "exact"),
            None => ((p.line * 240.0).round() as i32, "auto"),
        };
        let _ = write!(self.xml, r#"<w:spacing w:before="{}" w:after="{}" w:line="{line}" w:lineRule="{rule}"/>"#, tw(p.before).max(0), tw(p.after).max(0));
        let first = tw(p.first);
        let (left, right) = (tw(p.left), tw(p.right));
        if left != 0 || right != 0 || first != 0 || p.list.is_some() {
            let _ = write!(self.xml, r#"<w:ind w:left="{left}" w:right="{right}" w:{}="{}"/>"#, if first < 0 { "hanging" } else { "firstLine" }, first.abs());
        }
        let align = match p.align {
            Align::Left => "",
            Align::Center => "center",
            Align::Right => "right",
            Align::Justify => "both",
        };
        if !align.is_empty() {
            let _ = write!(self.xml, r#"<w:jc w:val="{align}"/>"#);
        }
        // The mark at the end of the paragraph has a size of its own, which counts for the line height.
        let mark = p.pieces.iter().rev().find_map(|x| if let Piece::Text(_, look, _) = x { Some(run_look(&Look { underline: false, strike: false, shade: None, raised: 0, ..look.clone() }, 0.0)) } else { None });
        let _ = write!(self.xml, "<w:rPr>{}</w:rPr>{section}</w:pPr>", mark.unwrap_or(r#"<w:sz w:val="2"/><w:szCs w:val="2"/>"#.into()));
        if let Some(i) = p.bookmark {
            let id = self.id();
            let _ = write!(self.xml, r#"<w:bookmarkStart w:id="{id}" w:name="_page{}"/><w:bookmarkEnd w:id="{id}"/>"#, i + 1);
        }
        for (i, float) in p.floats.iter().enumerate() {
            self.float(float, i as u32 + 1);
        }
        if p.column_break {
            self.xml.push_str(r#"<w:r><w:br w:type="column"/></w:r>"#);
        }
        for piece in &p.pieces {
            self.piece(piece);
        }
        self.xml.push_str("</w:p>");
    }

    fn table(&mut self, t: &Table) {
        let total: f32 = t.widths.iter().sum();
        let _ = write!(self.xml, r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblInd w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#, tw(total), tw(t.left));
        for w in &t.widths {
            let _ = write!(self.xml, r#"<w:gridCol w:w="{}"/>"#, tw(*w));
        }
        self.xml.push_str("</w:tblGrid>");
        for row in &t.rows {
            self.row(row);
        }
        self.xml.push_str("</w:tbl>");
    }

    fn row(&mut self, row: &Row) {
        let _ = write!(self.xml, r#"<w:tr><w:trPr><w:cantSplit/><w:trHeight w:val="{}" w:hRule="atLeast"/></w:trPr>"#, tw(row.height).max(1));
        for cell in &row.cells {
            self.cell(cell);
        }
        self.xml.push_str("</w:tr>");
    }

    fn cell(&mut self, cell: &Cell) {
        let _ = write!(self.xml, r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>"#, tw(cell.width));
        if cell.span > 1 {
            let _ = write!(self.xml, r#"<w:gridSpan w:val="{}"/>"#, cell.span);
        }
        match cell.merge {
            Merge::None => {}
            Merge::Start => self.xml.push_str(r#"<w:vMerge w:val="restart"/>"#),
            Merge::Continue => self.xml.push_str("<w:vMerge/>"),
        }
        let [left, top, right, bottom] = cell.borders;
        let borders = [border("top", top, 0.0), border("left", left, 0.0), border("bottom", bottom, 0.0), border("right", right, 0.0)].concat();
        if !borders.is_empty() {
            let _ = write!(self.xml, "<w:tcBorders>{borders}</w:tcBorders>");
        }
        if let Some(fill) = cell.fill {
            let _ = write!(self.xml, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, hex(fill));
        }
        let _ = write!(self.xml, r#"<w:tcMar><w:left w:w="{}" w:type="dxa"/><w:right w:w="{}" w:type="dxa"/></w:tcMar>"#, tw(cell.margins[0]).max(0), tw(cell.margins[1]).max(0));
        match cell.align {
            VAlign::Top => {}
            VAlign::Center => self.xml.push_str(r#"<w:vAlign w:val="center"/>"#),
            VAlign::Bottom => self.xml.push_str(r#"<w:vAlign w:val="bottom"/>"#),
        }
        self.xml.push_str("</w:tcPr>");
        self.blocks(&cell.blocks);
        // A cell ends with a paragraph.
        if !matches!(cell.blocks.last(), Some(Block::Para(_))) {
            self.para(&Para::spacer(1.0), "");
        }
        self.xml.push_str("</w:tc>");
    }

    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Para(p) => self.para(p, ""),
                Block::Table(t) => self.table(t),
            }
        }
    }

    fn rels(&self) -> String {
        let mut out = format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
        for (i, (kind, target, external)) in self.rels.iter().enumerate() {
            let _ = write!(out, r#"<Relationship Id="rId{}" Type="{REL}/{kind}" Target="{}"{}/>"#, i + 1, escape(target), if *external { " TargetMode=\"External\"" } else { "" });
        }
        out.push_str("</Relationships>");
        out
    }
}

fn styles() -> String {
    let mut out = format!(
        r#"{XML}<w:styles {NAMES}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#
    );
    for i in 1..=6 {
        let _ = write!(out, r#"<w:style w:type="paragraph" w:styleId="Heading{i}"><w:name w:val="heading {i}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/><w:pPr><w:outlineLvl w:val="{}"/></w:pPr></w:style>"#, i - 1);
    }
    out.push_str("</w:styles>");
    out
}

fn numbering(ctx: &Context) -> String {
    let mut out = format!("{XML}<w:numbering {NAMES}>");
    for (i, list) in ctx.lists.iter().enumerate() {
        let (start, format, text) = match &list.marker {
            Marker::Bullet(c) => (1, "bullet", c.to_string()),
            Marker::Number(value, format, open, close) => (*value, *format, format!("{open}%1{close}")),
        };
        let look = list.shown();
        let _ = write!(
            out,
            r#"<w:abstractNum w:abstractNumId="{i}"><w:multiLevelType w:val="singleLevel"/><w:lvl w:ilvl="0"><w:start w:val="{start}"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="{}"/></w:pPr><w:rPr>{}</w:rPr></w:lvl></w:abstractNum>"#,
            escape(&text),
            tw(list.left),
            tw(list.hanging),
            run_look(&look, 0.0)
        );
    }
    for i in 1..=ctx.lists.len() {
        let _ = write!(out, r#"<w:num w:numId="{i}"><w:abstractNumId w:val="{}"/></w:num>"#, i - 1);
    }
    out.push_str("</w:numbering>");
    out
}

pub fn write(mut doc: Doc, ctx: &Context) -> Result<Vec<u8>> {
    let mut media: Vec<Picture> = Vec::new();
    let mut ids = 100;

    // Headers and footers get files of their own; pages without one get an empty one.
    let mut margins: Vec<(bool, String, String)> = Vec::new();
    for m in &doc.margins {
        let mut part = Part { ctx, media: &mut media, xml: String::new(), rels: Vec::new(), ids: &mut ids };
        part.blocks(&m.blocks);
        let name = if m.footer { "ftr" } else { "hdr" };
        margins.push((m.footer, format!("{XML}<w:{name} {NAMES}>{}</w:{name}>", part.xml), part.rels()));
    }
    let empty = |footer| {
        let name = if footer { "ftr" } else { "hdr" };
        (footer, format!(r#"{XML}<w:{name} {NAMES}><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/></w:pPr></w:p></w:{name}>"#), String::new())
    };
    let none = [margins.len(), margins.len() + 1];
    let any = [doc.sections.iter().any(|s| s.header.is_some()), doc.sections.iter().any(|s| s.footer.is_some())];
    margins.push(empty(false));
    margins.push(empty(true));

    let mut part = Part { ctx, media: &mut media, xml: String::new(), rels: Vec::new(), ids: &mut ids };
    for kind in ["styles", "settings", "numbering", "fontTable"] {
        part.rel(kind, format!("{kind}.xml"), false);
    }
    let names: Vec<String> = margins.iter().enumerate().map(|(i, m)| if m.0 { format!("footer{}.xml", i + 1) } else { format!("header{}.xml", i + 1) }).collect();
    let rels: Vec<String> = names.iter().zip(&margins).map(|(n, m)| part.rel(if m.0 { "footer" } else { "header" }, n.clone(), false)).collect();

    // Pages that need no section of their own only start with a page break.
    let mut merged: Vec<Section> = Vec::new();
    for mut section in std::mem::take(&mut doc.sections) {
        let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0);
        let head = |s: &Section| match s.blocks.first() {
            Some(Block::Para(p)) => p.before,
            _ => 0.0,
        };
        if let Some(last) = merged.last_mut()
            && last.columns.is_empty()
            && section.columns.is_empty()
            && section.first_of_page
            && near(&last.size, &section.size)
            && near(&last.margins[..3], &section.margins[..3])
            && (last.header, last.footer) == (section.header, section.footer)
            && head(&section) < 1.5
        {
            fn first(blocks: &mut [Block]) -> Option<&mut Para> {
                match blocks.first_mut()? {
                    Block::Para(p) => Some(p),
                    Block::Table(t) => first(&mut t.rows.first_mut()?.cells.first_mut()?.blocks),
                }
            }
            if let Some(p) = first(&mut section.blocks) {
                p.page_break = true;
                last.margins[3] = last.margins[3].min(section.margins[3]);
                last.blocks.append(&mut section.blocks);
                continue;
            }
        }
        merged.push(section);
    }

    let count = merged.len();
    for (i, section) in merged.iter().enumerate() {
        let mut props = String::new();
        for (side, own) in [(0, section.header), (1, section.footer)] {
            if any[side] {
                let _ = write!(props, r#"<w:{}Reference w:type="default" r:id="{}"/>"#, ["header", "footer"][side], rels[own.unwrap_or(none[side])]);
            }
        }
        let [w, h] = section.size;
        let distance = |id: Option<usize>| tw(id.map(|i| doc.margins[i].distance).unwrap_or(0.0)).max(0);
        let _ = write!(
            props,
            r#"<w:type w:val="{}"/><w:pgSz w:w="{}" w:h="{}"{}/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/>"#,
            if section.first_of_page { "nextPage" } else { "continuous" },
            tw(w),
            tw(h),
            if w > h { " w:orient=\"landscape\"" } else { "" },
            tw(section.margins[1]),
            tw(section.margins[2]).max(0),
            tw(section.margins[3]).max(0),
            tw(section.margins[0]).max(0),
            distance(section.header),
            distance(section.footer)
        );
        if i == 0 && doc.offset != 0 {
            let _ = write!(props, r#"<w:pgNumType w:start="{}"/>"#, (doc.offset + 1).max(0));
        }
        if section.columns.len() > 1 {
            let _ = write!(props, r#"<w:cols w:num="{}" w:equalWidth="0">"#, section.columns.len());
            for (width, space) in &section.columns {
                let _ = write!(props, r#"<w:col w:w="{}" w:space="{}"/>"#, tw(*width), tw(*space));
            }
            props.push_str("</w:cols>");
        }
        let props = format!("<w:sectPr>{props}</w:sectPr>");
        if i + 1 == count {
            part.blocks(&section.blocks);
            if !matches!(section.blocks.last(), Some(Block::Para(_))) {
                part.para(&Para::spacer(1.0), "");
            }
            part.xml.push_str(&props);
        } else {
            // The last paragraph of a section holds its settings.
            match section.blocks.split_last() {
                Some((Block::Para(last), rest)) => {
                    part.blocks(rest);
                    part.para(last, &props);
                }
                _ => {
                    part.blocks(&section.blocks);
                    part.para(&Para::spacer(1.0), &props);
                }
            }
        }
    }
    let body = format!("{XML}<w:document {NAMES}><w:body>{}</w:body></w:document>", part.xml);
    let body_rels = part.rels();

    let mut types = format!(
        r#"{XML}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#
    );
    for kind in ["styles", "settings", "numbering", "fontTable"] {
        let _ = write!(types, r#"<Override PartName="/word/{kind}.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"/>"#);
    }
    for (name, m) in names.iter().zip(&margins) {
        let _ = write!(types, r#"<Override PartName="/word/{name}" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{}+xml"/>"#, if m.0 { "footer" } else { "header" });
    }
    types.push_str("</Types>");

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let packed = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut add = |name: &str, data: &[u8], pack: bool| -> Result<()> {
        zip.start_file(name, if pack { packed } else { stored })?;
        zip.write_all(data)?;
        Ok(())
    };
    add("[Content_Types].xml", types.as_bytes(), true)?;
    add(
        "_rels/.rels",
        format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#).as_bytes(),
        true,
    )?;
    add("docProps/core.xml", format!(r#"{XML}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:creator>PDF Studio</dc:creator></cp:coreProperties>"#).as_bytes(), true)?;
    add("word/document.xml", body.as_bytes(), true)?;
    add("word/_rels/document.xml.rels", body_rels.as_bytes(), true)?;
    add("word/styles.xml", styles().as_bytes(), true)?;
    add("word/numbering.xml", numbering(ctx).as_bytes(), true)?;
    add("word/fontTable.xml", format!("{XML}<w:fonts {NAMES}/>").as_bytes(), true)?;
    add(
        "word/settings.xml",
        format!(r#"{XML}<w:settings {NAMES}><w:zoom w:percent="100"/>{}<w:defaultTabStop w:val="720"/><w:characterSpacingControl w:val="doNotCompress"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/><w:compatSetting w:name="enableOpenTypeFeatures" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/></w:compat></w:settings>"#, if ctx.hyphens > 2 { "<w:autoHyphenation/>" } else { "" }).as_bytes(),
        true,
    )?;
    for (name, (_, xml, rels)) in names.iter().zip(&margins) {
        add(&format!("word/{name}"), xml.as_bytes(), true)?;
        if !rels.is_empty() {
            add(&format!("word/_rels/{name}.rels"), rels.as_bytes(), true)?;
        }
    }
    for (i, picture) in media.iter().enumerate() {
        add(&format!("word/media/image{}.{}", i + 1, if picture.jpeg { "jpeg" } else { "png" }), &picture.bytes, false)?;
    }
    Ok(zip.finish()?.into_inner())
}
