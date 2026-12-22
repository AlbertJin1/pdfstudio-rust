//! Word (.docx) → PDF.
//!
//! Fidelity order: Microsoft Word (when installed, via its own "Save as PDF"), then LibreOffice, then the
//! built-in renderer. The built-in renderer understands paragraphs and runs (font size, bold, italic,
//! underline, colour), alignment, indentation, spacing, headings, lists, tables, inline pictures, page breaks
//! and the page size/margins of the document; it lays text out with metric-compatible bundled fonts.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use ab_glyph::FontRef;
use anyhow::{Result, anyhow};
use pdfium_render::prelude::*;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    MicrosoftWord,
    LibreOffice,
    BuiltIn,
}

impl Engine {
    pub fn label(self) -> &'static str {
        match self {
            Engine::MicrosoftWord => "Microsoft Word",
            Engine::LibreOffice => "LibreOffice",
            Engine::BuiltIn => "PDF Studio's built-in renderer",
        }
    }
}

/// Converts a .docx file to PDF bytes, returning which engine did the work.
pub fn convert_file(path: &Path, bytes: &[u8]) -> Result<(Vec<u8>, Engine)> {
    #[cfg(windows)]
    if let Ok(pdf) = via_word(path) {
        return Ok((pdf, Engine::MicrosoftWord));
    }
    if let Some(soffice) = libreoffice_path() {
        if let Ok(pdf) = via_libreoffice(&soffice, path, bytes) {
            return Ok((pdf, Engine::LibreOffice));
        }
    }
    let _ = path;
    Ok((render_builtin(bytes)?, Engine::BuiltIn))
}

#[cfg(windows)]
fn via_word(path: &Path) -> Result<Vec<u8>> {
    let dir = std::env::temp_dir().join(format!("pdfstudio-word-{}-{}", std::process::id(), rand::random::<u32>()));
    std::fs::create_dir_all(&dir)?;
    let input = dir.join("input.docx");
    std::fs::copy(path, &input)?;
    let output = dir.join("output.pdf");
    let script = format!(
        "$ErrorActionPreference='Stop'; $w=$null; try {{ $w=New-Object -ComObject Word.Application; $w.Visible=$false; $w.DisplayAlerts=0; $d=$w.Documents.Open('{}', $false, $true, $false); $d.SaveAs2('{}', 17); $d.Close($false) }} finally {{ if ($w) {{ $w.Quit() }} }}",
        input.display().to_string().replace('\'', "''"),
        output.display().to_string().replace('\'', "''")
    );
    let status = crate::util::command("powershell").args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script]).output()?;
    let result = if status.status.success() && output.exists() { std::fs::read(&output).map_err(Into::into) } else { Err(anyhow!("Word is not available")) };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

pub fn libreoffice_path() -> Option<PathBuf> {
    let extra = vec![PathBuf::from("C:\\Program Files\\LibreOffice\\program"), PathBuf::from("C:\\Program Files (x86)\\LibreOffice\\program")];
    crate::util::find_program(&["soffice.exe", "soffice.com", "soffice", "libreoffice"], &extra)
}

fn via_libreoffice(soffice: &Path, path: &Path, bytes: &[u8]) -> Result<Vec<u8>> {
    let dir = std::env::temp_dir().join(format!("pdfstudio-lo-{}-{}", std::process::id(), rand::random::<u32>()));
    std::fs::create_dir_all(&dir)?;
    let input = dir.join("input.docx");
    if std::fs::copy(path, &input).is_err() {
        std::fs::write(&input, bytes)?;
    }
    let profile = dir.join("profile");
    let output = crate::util::command(soffice)
        .arg(format!("-env:UserInstallation=file:///{}", profile.display().to_string().replace('\\', "/").trim_start_matches('/')))
        .args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"])
        .arg(&dir)
        .arg(&input)
        .output()?;
    let pdf = dir.join("input.pdf");
    let result = if output.status.success() && pdf.exists() { std::fs::read(&pdf).map_err(Into::into) } else { Err(anyhow!("LibreOffice conversion failed")) };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

// ---------------------------------------------------------------------------------------------------------
// Built-in renderer: document model

#[derive(Clone, Debug, Default, PartialEq)]
struct RunStyle {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    size: f32,
    color: [u8; 3],
    serif: bool,
}

#[derive(Clone, Debug)]
enum Inline {
    Text(String, RunStyle),
    Tab(RunStyle),
    Break,
    PageBreak,
    Image { rel: String, width: f32, height: f32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Debug, Default)]
struct Para {
    inlines: Vec<Inline>,
    align: Align,
    indent_left: f32,
    indent_right: f32,
    first_line: f32,
    before: f32,
    after: f32,
    line: f32,
    bullet: Option<String>,
    page_break_before: bool,
}

#[derive(Clone, Debug, Default)]
struct Cell {
    paras: Vec<Para>,
    span: usize,
    shade: Option<[u8; 3]>,
}

#[derive(Clone, Debug, Default)]
struct TableModel {
    grid: Vec<f32>,
    rows: Vec<Vec<Cell>>,
    borders: bool,
}

#[derive(Clone, Debug)]
enum BlockModel {
    Para(Para),
    Table(TableModel),
}

#[derive(Clone, Debug)]
struct Layout {
    width: f32,
    height: f32,
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Self { width: 612.0, height: 792.0, left: 72.0, right: 72.0, top: 72.0, bottom: 72.0 }
    }
}

#[derive(Clone, Debug, Default)]
struct StyleDef {
    run: RunPatch,
    para: ParaPatch,
}

#[derive(Clone, Debug, Default)]
struct RunPatch {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    size: Option<f32>,
    color: Option<[u8; 3]>,
    serif: Option<bool>,
}

#[derive(Clone, Debug, Default)]
struct ParaPatch {
    align: Option<Align>,
    before: Option<f32>,
    after: Option<f32>,
    line: Option<f32>,
    indent_left: Option<f32>,
}

fn attr(e: &BytesStart, name: &[u8]) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == name || a.key.local_name().as_ref() == name.rsplit(|c| *c == b':').next().unwrap_or(name) && a.key.as_ref().ends_with(name))
        .map(|a| String::from_utf8_lossy(&a.value).to_string())
}

fn w_attr(e: &BytesStart, local: &str) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.local_name().as_ref() == local.as_bytes()).map(|a| String::from_utf8_lossy(&a.value).to_string())
}

fn twips(v: Option<String>) -> Option<f32> {
    v.and_then(|s| s.parse::<f32>().ok()).map(|t| t / 20.0)
}

fn on_off(e: &BytesStart) -> bool {
    !matches!(w_attr(e, "val").as_deref(), Some("0") | Some("false") | Some("none"))
}

fn apply_run_prop(e: &BytesStart, patch: &mut RunPatch) {
    match e.local_name().as_ref() {
        b"b" => patch.bold = Some(on_off(e)),
        b"i" => patch.italic = Some(on_off(e)),
        b"u" => patch.underline = Some(on_off(e)),
        b"sz" => patch.size = w_attr(e, "val").and_then(|v| v.parse::<f32>().ok()).map(|v| v / 2.0),
        b"color" => {
            if let Some(v) = w_attr(e, "val") {
                if v != "auto" && v.len() == 6 {
                    patch.color = Some(crate::util::parse_hex_color(&v));
                }
            }
        }
        b"rFonts" => {
            if let Some(font) = w_attr(e, "ascii").or_else(|| w_attr(e, "hAnsi")) {
                let f = font.to_lowercase();
                patch.serif =
                    Some(f.contains("times") || f.contains("cambria") || f.contains("georgia") || f.contains("garamond") || f.contains("serif") && !f.contains("sans") || f.contains("book antiqua"));
            }
        }
        _ => {}
    }
}

fn apply_patch(style: &mut RunStyle, patch: &RunPatch) {
    if let Some(v) = patch.bold {
        style.bold = v;
    }
    if let Some(v) = patch.italic {
        style.italic = v;
    }
    if let Some(v) = patch.underline {
        style.underline = v;
    }
    if let Some(v) = patch.size {
        style.size = v;
    }
    if let Some(v) = patch.color {
        style.color = v;
    }
    if let Some(v) = patch.serif {
        style.serif = v;
    }
}

fn read_part(archive: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<Vec<u8>> {
    let mut file = archive.by_name(name).ok()?;
    let mut data = Vec::new();
    file.read_to_end(&mut data).ok()?;
    Some(data)
}

fn parse_styles(xml: &[u8]) -> (HashMap<String, StyleDef>, RunPatch, ParaPatch) {
    let mut styles = HashMap::new();
    let mut defaults_run = RunPatch::default();
    let mut defaults_para = ParaPatch::default();
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut current: Option<(String, StyleDef)> = None;
    let mut in_defaults = false;
    let mut in_rpr = false;
    let mut in_ppr = false;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = e.local_name().as_ref().to_vec();
                match name.as_slice() {
                    b"docDefaults" => in_defaults = true,
                    b"style" => current = Some((w_attr(&e, "styleId").unwrap_or_default(), StyleDef::default())),
                    b"rPr" => in_rpr = true,
                    b"pPr" => in_ppr = true,
                    _ => {
                        if in_rpr {
                            if let Some((_, def)) = current.as_mut() {
                                apply_run_prop(&e, &mut def.run);
                            } else if in_defaults {
                                apply_run_prop(&e, &mut defaults_run);
                            }
                        } else if in_ppr {
                            let target = if let Some((_, def)) = current.as_mut() {
                                Some(&mut def.para)
                            } else if in_defaults {
                                Some(&mut defaults_para)
                            } else {
                                None
                            };
                            if let Some(para) = target {
                                apply_para_prop(&e, para);
                            }
                        }
                    }
                }
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"docDefaults" => in_defaults = false,
                b"style" => {
                    if let Some((id, def)) = current.take() {
                        styles.insert(id, def);
                    }
                }
                b"rPr" => in_rpr = false,
                b"pPr" => in_ppr = false,
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    (styles, defaults_run, defaults_para)
}

fn apply_para_prop(e: &BytesStart, para: &mut ParaPatch) {
    match e.local_name().as_ref() {
        b"jc" => {
            para.align = Some(match w_attr(e, "val").as_deref() {
                Some("center") => Align::Center,
                Some("right") | Some("end") => Align::Right,
                Some("both") | Some("distribute") => Align::Justify,
                _ => Align::Left,
            })
        }
        b"spacing" => {
            if let Some(v) = twips(w_attr(e, "before")) {
                para.before = Some(v);
            }
            if let Some(v) = twips(w_attr(e, "after")) {
                para.after = Some(v);
            }
            if let Some(line) = w_attr(e, "line").and_then(|v| v.parse::<f32>().ok()) {
                let rule = w_attr(e, "lineRule").unwrap_or_else(|| "auto".into());
                para.line = Some(if rule == "auto" { line / 240.0 } else { -(line / 20.0) });
            }
        }
        b"ind" => {
            if let Some(v) = twips(w_attr(e, "left").or_else(|| w_attr(e, "start"))) {
                para.indent_left = Some(v);
            }
        }
        _ => {}
    }
}

struct Parser {
    styles: HashMap<String, StyleDef>,
    base_run: RunStyle,
    base_para: ParaPatch,
}

impl Parser {
    fn parse_body(&self, xml: &[u8]) -> (Vec<BlockModel>, Layout) {
        let mut reader = Reader::from_reader(xml);
        let mut buf = Vec::new();
        let mut layout = Layout::default();
        // Stack of tables being built (nested tables are flattened into their cell paragraphs).
        let mut blocks: Vec<BlockModel> = Vec::new();
        let mut table_stack: Vec<(TableModel, Vec<Cell>, Option<Cell>)> = Vec::new();
        let mut para: Option<Para> = None;
        let mut para_style_run = RunPatch::default();
        let mut run_style: Option<RunStyle> = None;
        let mut in_ppr = false;
        let mut in_rpr = false;
        let mut in_text = false;
        let mut in_instr = false;
        let mut drawing: Option<(f32, f32)> = None;
        let mut in_sect = false;

        loop {
            let event = reader.read_event_into(&mut buf);
            match event {
                Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                    let is_empty = matches!(event, Ok(Event::Empty(_)));
                    let name = e.local_name().as_ref().to_vec();
                    match name.as_slice() {
                        b"tbl" => table_stack.push((TableModel { borders: true, ..Default::default() }, Vec::new(), None)),
                        b"gridCol" => {
                            if let Some((table, _, _)) = table_stack.last_mut() {
                                table.grid.push(twips(w_attr(e, "w")).unwrap_or(72.0));
                            }
                        }
                        b"tr" => {
                            if let Some((_, row, _)) = table_stack.last_mut() {
                                row.clear();
                            }
                        }
                        b"tc" => {
                            if let Some((_, _, cell)) = table_stack.last_mut() {
                                *cell = Some(Cell { span: 1, ..Default::default() });
                            }
                        }
                        b"gridSpan" => {
                            if let Some((_, _, Some(cell))) = table_stack.last_mut() {
                                cell.span = w_attr(e, "val").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
                            }
                        }
                        b"shd" if para.is_none() => {
                            if let Some((_, _, Some(cell))) = table_stack.last_mut() {
                                if let Some(fill) = w_attr(e, "fill").filter(|f| f.len() == 6 && f != "auto") {
                                    cell.shade = Some(crate::util::parse_hex_color(&fill));
                                }
                            }
                        }
                        b"tblBorders" => {
                            if let Some((table, _, _)) = table_stack.last_mut() {
                                table.borders = true;
                            }
                        }
                        b"p" => {
                            let mut p = Para::default();
                            p.align = self.base_para.align.unwrap_or_default();
                            p.before = self.base_para.before.unwrap_or(0.0);
                            p.after = self.base_para.after.unwrap_or(8.0);
                            p.line = self.base_para.line.unwrap_or(1.08);
                            para = Some(p);
                            para_style_run = RunPatch::default();
                            if is_empty {
                                self.finish_para(&mut para, &mut blocks, &mut table_stack);
                            }
                        }
                        b"pPr" => in_ppr = true,
                        b"rPr" => in_rpr = true,
                        b"sectPr" => in_sect = true,
                        b"pgSz" if in_sect => {
                            layout.width = twips(w_attr(e, "w")).unwrap_or(layout.width);
                            layout.height = twips(w_attr(e, "h")).unwrap_or(layout.height);
                        }
                        b"pgMar" if in_sect => {
                            layout.left = twips(w_attr(e, "left")).unwrap_or(layout.left);
                            layout.right = twips(w_attr(e, "right")).unwrap_or(layout.right);
                            layout.top = twips(w_attr(e, "top")).unwrap_or(layout.top);
                            layout.bottom = twips(w_attr(e, "bottom")).unwrap_or(layout.bottom);
                        }
                        b"pStyle" if in_ppr => {
                            if let (Some(p), Some(id)) = (para.as_mut(), w_attr(e, "val")) {
                                let lower = id.to_lowercase();
                                if let Some(def) = self.styles.get(&id) {
                                    if let Some(a) = def.para.align {
                                        p.align = a;
                                    }
                                    if let Some(v) = def.para.before {
                                        p.before = v;
                                    }
                                    if let Some(v) = def.para.after {
                                        p.after = v;
                                    }
                                    if let Some(v) = def.para.line {
                                        p.line = v;
                                    }
                                    if let Some(v) = def.para.indent_left {
                                        p.indent_left = v;
                                    }
                                    para_style_run = def.run.clone();
                                }
                                // Reasonable defaults for headings/titles when the style part is minimal.
                                if lower.starts_with("heading") || lower == "title" {
                                    let level: f32 = lower.trim_start_matches("heading").parse().unwrap_or(0.0);
                                    if para_style_run.size.is_none() {
                                        para_style_run.size = Some(if lower == "title" { 26.0 } else { (18.0 - level * 2.0).max(11.0) });
                                    }
                                    if para_style_run.bold.is_none() {
                                        para_style_run.bold = Some(true);
                                    }
                                    p.before = p.before.max(12.0);
                                    p.after = p.after.max(6.0);
                                }
                                if lower.contains("list") && p.bullet.is_none() {
                                    p.bullet = Some("•".into());
                                    p.indent_left = p.indent_left.max(36.0);
                                }
                            }
                        }
                        b"numPr" if in_ppr => {
                            if let Some(p) = para.as_mut() {
                                p.bullet = Some("•".into());
                                if p.indent_left < 18.0 {
                                    p.indent_left = 36.0;
                                }
                            }
                        }
                        b"ilvl" if in_ppr => {
                            if let (Some(p), Some(level)) = (para.as_mut(), w_attr(e, "val").and_then(|v| v.parse::<f32>().ok())) {
                                p.indent_left = 36.0 * (level + 1.0);
                                p.bullet = Some(if level as i32 % 2 == 1 { "◦".into() } else { "•".into() });
                            }
                        }
                        b"pageBreakBefore" if in_ppr => {
                            if let Some(p) = para.as_mut() {
                                p.page_break_before = on_off(e);
                            }
                        }
                        b"jc" | b"spacing" | b"ind" if in_ppr && !in_rpr => {
                            if let Some(p) = para.as_mut() {
                                let mut patch = ParaPatch::default();
                                apply_para_prop(e, &mut patch);
                                if let Some(a) = patch.align {
                                    p.align = a;
                                }
                                if let Some(v) = patch.before {
                                    p.before = v;
                                }
                                if let Some(v) = patch.after {
                                    p.after = v;
                                }
                                if let Some(v) = patch.line {
                                    p.line = v;
                                }
                                if name.as_slice() == b"ind" {
                                    if let Some(v) = twips(w_attr(e, "left").or_else(|| w_attr(e, "start"))) {
                                        p.indent_left = v;
                                    }
                                    if let Some(v) = twips(w_attr(e, "right").or_else(|| w_attr(e, "end"))) {
                                        p.indent_right = v;
                                    }
                                    if let Some(v) = twips(w_attr(e, "firstLine")) {
                                        p.first_line = v;
                                    }
                                    if let Some(v) = twips(w_attr(e, "hanging")) {
                                        p.first_line = -v;
                                    }
                                }
                            }
                        }
                        b"r" => {
                            let mut style = self.base_run.clone();
                            apply_patch(&mut style, &para_style_run);
                            run_style = Some(style);
                        }
                        b"rStyle" if in_rpr => {
                            if let (Some(style), Some(id)) = (run_style.as_mut(), w_attr(e, "val")) {
                                if let Some(def) = self.styles.get(&id) {
                                    apply_patch(style, &def.run);
                                }
                            }
                        }
                        _ if in_rpr && run_style.is_some() => {
                            let mut patch = RunPatch::default();
                            apply_run_prop(e, &mut patch);
                            if name.as_slice() == b"strike" {
                                run_style.as_mut().unwrap().strike = on_off(e);
                            }
                            apply_patch(run_style.as_mut().unwrap(), &patch);
                        }
                        b"t" => in_text = !is_empty,
                        b"instrText" => in_instr = true,
                        b"tab" if !in_ppr => {
                            if let (Some(p), Some(style)) = (para.as_mut(), run_style.as_ref()) {
                                p.inlines.push(Inline::Tab(style.clone()));
                            }
                        }
                        b"br" => {
                            if let Some(p) = para.as_mut() {
                                if w_attr(e, "type").as_deref() == Some("page") {
                                    p.inlines.push(Inline::PageBreak);
                                } else {
                                    p.inlines.push(Inline::Break);
                                }
                            }
                        }
                        b"lastRenderedPageBreak" => {}
                        b"extent" => {
                            let cx = w_attr(e, "cx").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) / 12700.0;
                            let cy = w_attr(e, "cy").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) / 12700.0;
                            drawing = Some((cx, cy));
                        }
                        b"blip" => {
                            if let (Some(p), Some(rel)) = (para.as_mut(), w_attr(e, "embed")) {
                                let (width, height) = drawing.unwrap_or((200.0, 150.0));
                                p.inlines.push(Inline::Image { rel, width, height });
                            }
                        }
                        _ => {}
                    }
                }
                Ok(Event::Text(t)) => {
                    if in_text && !in_instr {
                        if let (Some(p), Some(style)) = (para.as_mut(), run_style.as_ref()) {
                            let text = t.decode().map(|s| s.to_string()).unwrap_or_default();
                            let text = quick_xml::escape::unescape(&text).map(|s| s.to_string()).unwrap_or(text);
                            p.inlines.push(Inline::Text(text, style.clone()));
                        }
                    }
                }
                Ok(Event::GeneralRef(r)) => {
                    if in_text {
                        if let (Some(p), Some(style)) = (para.as_mut(), run_style.as_ref()) {
                            let name = String::from_utf8_lossy(r.as_ref()).to_string();
                            let ch = match name.as_str() {
                                "amp" => "&".to_string(),
                                "lt" => "<".to_string(),
                                "gt" => ">".to_string(),
                                "quot" => "\"".to_string(),
                                "apos" => "'".to_string(),
                                other => other
                                    .strip_prefix("#x")
                                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                                    .or_else(|| other.strip_prefix('#').and_then(|d| d.parse().ok()))
                                    .and_then(char::from_u32)
                                    .map(|c| c.to_string())
                                    .unwrap_or_default(),
                            };
                            p.inlines.push(Inline::Text(ch, style.clone()));
                        }
                    }
                }
                Ok(Event::End(e)) => match e.local_name().as_ref() {
                    b"p" => self.finish_para(&mut para, &mut blocks, &mut table_stack),
                    b"pPr" => in_ppr = false,
                    b"rPr" => in_rpr = false,
                    b"r" => run_style = None,
                    b"t" => in_text = false,
                    b"instrText" => in_instr = false,
                    b"drawing" => drawing = None,
                    b"sectPr" => in_sect = false,
                    b"tc" => {
                        if let Some((_, row, cell)) = table_stack.last_mut() {
                            if let Some(cell) = cell.take() {
                                row.push(cell);
                            }
                        }
                    }
                    b"tr" => {
                        if let Some((table, row, _)) = table_stack.last_mut() {
                            table.rows.push(std::mem::take(row));
                        }
                    }
                    b"tbl" => {
                        if let Some((table, _, _)) = table_stack.pop() {
                            if let Some((_, _, Some(cell))) = table_stack.last_mut() {
                                // Nested table: flatten its text into the parent cell.
                                for row in table.rows {
                                    for c in row {
                                        cell.paras.extend(c.paras);
                                    }
                                }
                            } else {
                                blocks.push(BlockModel::Table(table));
                            }
                        }
                    }
                    _ => {}
                },
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
        (blocks, layout)
    }

    fn finish_para(&self, para: &mut Option<Para>, blocks: &mut Vec<BlockModel>, table_stack: &mut [(TableModel, Vec<Cell>, Option<Cell>)]) {
        if let Some(p) = para.take() {
            if let Some((_, _, Some(cell))) = table_stack.last_mut() {
                cell.paras.push(p);
            } else {
                blocks.push(BlockModel::Para(p));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Built-in renderer: layout and drawing

struct Fonts {
    tokens: HashMap<(bool, bool, bool), PdfFontToken>,
}

struct Writer<'a> {
    doc: PdfDocument<'static>,
    fonts: Fonts,
    layout: Layout,
    page_index: Option<PdfPageIndex>,
    y: f32,
    images: &'a HashMap<String, Vec<u8>>,
}

#[derive(Clone)]
struct Piece {
    text: String,
    style: RunStyle,
    width: f32,
    image: Option<(String, f32, f32)>,
    tab: bool,
}

fn font_for(style: &RunStyle) -> &'static FontRef<'static> {
    crate::fonts::font_ref(style.serif, style.bold, style.italic)
}

impl<'a> Writer<'a> {
    fn ensure_page(&mut self) -> Result<()> {
        if self.page_index.is_none() {
            self.new_page()?;
        }
        Ok(())
    }

    fn new_page(&mut self) -> Result<()> {
        let index = self.doc.pages().len();
        self.doc.pages_mut().create_page_at_end(PdfPagePaperSize::from_points(PdfPoints::new(self.layout.width), PdfPoints::new(self.layout.height))).map_err(|e| anyhow!("{e:?}"))?;
        self.page_index = Some(index);
        self.y = self.layout.top;
        Ok(())
    }

    fn token(&mut self, style: &RunStyle) -> Result<PdfFontToken> {
        let key = (style.serif, style.bold, style.italic);
        if let Some(t) = self.fonts.tokens.get(&key) {
            return Ok(*t);
        }
        let bytes = crate::fonts::bytes_for(style.serif, style.bold, style.italic);
        let token = self.doc.fonts_mut().load_true_type_from_bytes(bytes, true).map_err(|e| anyhow!("{e:?}"))?;
        self.fonts.tokens.insert(key, token);
        Ok(token)
    }

    fn draw_text(&mut self, text: &str, style: &RunStyle, x: f32, baseline: f32, width: f32) -> Result<()> {
        if text.trim().is_empty() && !style.underline {
            return Ok(());
        }
        let token = self.token(style)?;
        let mut page = self.doc.pages().get(self.page_index.unwrap()).map_err(|e| anyhow!("{e:?}"))?;
        let y = self.layout.height - baseline;
        if !text.trim().is_empty() {
            let mut object = PdfPageTextObject::new(&self.doc, text, token, PdfPoints::new(style.size)).map_err(|e| anyhow!("{e:?}"))?;
            let [r, g, b] = style.color;
            object.set_fill_color(PdfColor::new(r, g, b, 255)).map_err(|e| anyhow!("{e:?}"))?;
            object.translate(PdfPoints::new(x), PdfPoints::new(y)).map_err(|e| anyhow!("{e:?}"))?;
            page.objects_mut().add_text_object(object).map_err(|e| anyhow!("{e:?}"))?;
        }
        let [r, g, b] = style.color;
        if style.underline {
            let line_y = y - style.size * 0.12;
            page.objects_mut()
                .create_path_object_line(
                    PdfPoints::new(x),
                    PdfPoints::new(line_y),
                    PdfPoints::new(x + width),
                    PdfPoints::new(line_y),
                    PdfColor::new(r, g, b, 255),
                    PdfPoints::new((style.size / 18.0).max(0.5)),
                )
                .map_err(|e| anyhow!("{e:?}"))?;
        }
        if style.strike {
            let line_y = y + style.size * 0.3;
            page.objects_mut()
                .create_path_object_line(
                    PdfPoints::new(x),
                    PdfPoints::new(line_y),
                    PdfPoints::new(x + width),
                    PdfPoints::new(line_y),
                    PdfColor::new(r, g, b, 255),
                    PdfPoints::new((style.size / 18.0).max(0.5)),
                )
                .map_err(|e| anyhow!("{e:?}"))?;
        }
        Ok(())
    }

    fn draw_image(&mut self, rel: &str, x: f32, top: f32, width: f32, height: f32) -> Result<()> {
        let Some(bytes) = self.images.get(rel) else { return Ok(()) };
        let Ok(decoded) = image::load_from_memory(bytes) else { return Ok(()) };
        let decoded = crate::pdf::render::flatten_alpha(decoded.thumbnail(2400, 2400));
        let mut page = self.doc.pages().get(self.page_index.unwrap()).map_err(|e| anyhow!("{e:?}"))?;
        let mut object = PdfPageImageObject::new(&self.doc, &decoded).map_err(|e| anyhow!("{e:?}"))?;
        object.scale(width, height).map_err(|e| anyhow!("{e:?}"))?;
        object.translate(PdfPoints::new(x), PdfPoints::new(self.layout.height - top - height)).map_err(|e| anyhow!("{e:?}"))?;
        page.objects_mut().add_image_object(object).map_err(|e| anyhow!("{e:?}"))?;
        Ok(())
    }

    fn draw_rect(&mut self, x: f32, top: f32, w: f32, h: f32, stroke: Option<[u8; 3]>, fill: Option<[u8; 3]>) -> Result<()> {
        let mut page = self.doc.pages().get(self.page_index.unwrap()).map_err(|e| anyhow!("{e:?}"))?;
        let bottom = self.layout.height - top - h;
        page.objects_mut()
            .create_path_object_rect(
                PdfRect::new_from_values(bottom, x, bottom + h, x + w),
                stroke.map(|[r, g, b]| PdfColor::new(r, g, b, 255)),
                stroke.map(|_| PdfPoints::new(0.5)),
                fill.map(|[r, g, b]| PdfColor::new(r, g, b, 255)),
            )
            .map_err(|e| anyhow!("{e:?}"))?;
        Ok(())
    }

    /// Splits a paragraph into measured pieces (words, spaces, tabs, images).
    fn pieces(&self, para: &Para) -> Vec<Vec<Piece>> {
        let mut lines: Vec<Vec<Piece>> = vec![Vec::new()];
        if let Some(bullet) = &para.bullet {
            let style = para.inlines.iter().find_map(|i| if let Inline::Text(_, s) = i { Some(s.clone()) } else { None }).unwrap_or_default();
            let text = format!("{bullet}\u{a0}\u{a0}");
            let width = crate::fonts::measure(font_for(&style), &text, style.size.max(1.0));
            lines[0].push(Piece { text, style, width, image: None, tab: false });
        }
        for inline in &para.inlines {
            match inline {
                Inline::Text(text, style) => {
                    let font = font_for(style);
                    let mut word = String::new();
                    for ch in text.chars() {
                        if ch == ' ' {
                            if !word.is_empty() {
                                let w = crate::fonts::measure(font, &word, style.size);
                                lines.last_mut().unwrap().push(Piece { text: std::mem::take(&mut word), style: style.clone(), width: w, image: None, tab: false });
                            }
                            let w = crate::fonts::measure(font, " ", style.size);
                            lines.last_mut().unwrap().push(Piece { text: " ".into(), style: style.clone(), width: w, image: None, tab: false });
                        } else {
                            word.push(ch);
                        }
                    }
                    if !word.is_empty() {
                        let w = crate::fonts::measure(font, &word, style.size);
                        lines.last_mut().unwrap().push(Piece { text: word, style: style.clone(), width: w, image: None, tab: false });
                    }
                }
                Inline::Tab(style) => lines.last_mut().unwrap().push(Piece { text: String::new(), style: style.clone(), width: 36.0, image: None, tab: true }),
                Inline::Break => lines.push(Vec::new()),
                Inline::PageBreak => lines.push(vec![Piece { text: "\u{c}".into(), style: RunStyle::default(), width: 0.0, image: None, tab: false }]),
                Inline::Image { rel, width, height } => {
                    lines.last_mut().unwrap().push(Piece { text: String::new(), style: RunStyle::default(), width: *width, image: Some((rel.clone(), *width, *height)), tab: false })
                }
            }
        }
        lines
    }

    /// Lays out a paragraph inside [x, x + width] starting at the current y. When `draw` is false only measures.
    fn paragraph(&mut self, para: &Para, x: f32, width: f32, draw: bool, paginate: bool) -> Result<f32> {
        if para.page_break_before && paginate && draw {
            self.new_page()?;
        }
        let start_y = self.y;
        self.y += para.before;
        let default_size = para.inlines.iter().find_map(|i| if let Inline::Text(_, s) = i { Some(s.size) } else { None }).unwrap_or(self.base_size());
        let left = x + para.indent_left;
        let avail = (width - para.indent_left - para.indent_right).max(24.0);
        let mut first = true;
        let hard_lines = self.pieces(para);
        let mut any_content = false;
        for hard in hard_lines {
            if hard.first().map(|p| p.text == "\u{c}").unwrap_or(false) {
                if draw && paginate {
                    self.new_page()?;
                }
                continue;
            }
            // Greedy wrap.
            let mut wrapped: Vec<Vec<Piece>> = vec![Vec::new()];
            let mut used = 0.0f32;
            let mut line_limit = avail - if first { para.first_line } else { 0.0 };
            for piece in hard {
                let w = if piece.tab { 36.0 - (used % 36.0) } else { piece.width };
                if used + w > line_limit && !wrapped.last().unwrap().is_empty() && piece.text != " " {
                    wrapped.push(Vec::new());
                    used = 0.0;
                    line_limit = avail;
                }
                if used == 0.0 && piece.text == " " && !wrapped.last().unwrap().is_empty() {
                    continue;
                }
                let mut p = piece;
                p.width = w;
                used += p.width;
                wrapped.last_mut().unwrap().push(p);
            }
            let count = wrapped.len();
            for (index, mut line) in wrapped.into_iter().enumerate() {
                while line.last().map(|p| p.text == " ").unwrap_or(false) {
                    line.pop();
                }
                let max_size = line.iter().map(|p| if p.image.is_some() { 0.0 } else { p.style.size }).fold(0.0f32, f32::max).max(if line.is_empty() { default_size } else { 0.0 });
                let image_height = line.iter().filter_map(|p| p.image.as_ref().map(|i| i.2)).fold(0.0f32, f32::max);
                let text_height = if para.line < 0.0 { -para.line } else { max_size * 1.17 * para.line.max(0.8) };
                let line_height = text_height.max(image_height + max_size * 0.3);
                if draw && paginate && self.y + line_height > self.layout.height - self.layout.bottom && self.y > self.layout.top + 1.0 {
                    self.new_page()?;
                }
                let line_width: f32 = line.iter().map(|p| p.width).sum();
                let indent = if first { para.first_line } else { 0.0 };
                let line_avail = avail - indent;
                let is_last = index + 1 == count;
                let mut cursor = left + indent;
                let mut gap_extra = 0.0;
                match para.align {
                    Align::Center => cursor += ((line_avail - line_width) / 2.0).max(0.0),
                    Align::Right => cursor += (line_avail - line_width).max(0.0),
                    Align::Justify if !is_last => {
                        let spaces = line.iter().filter(|p| p.text == " ").count();
                        if spaces > 0 {
                            gap_extra = ((line_avail - line_width) / spaces as f32).max(0.0);
                        }
                    }
                    _ => {}
                }
                let baseline = self.y + if image_height > 0.0 { image_height } else { 0.0 } + max_size * 0.92 + (text_height - max_size * 1.17).max(0.0) * 0.5;
                if draw {
                    // Merge adjacent same-style pieces into runs to keep the PDF compact.
                    let mut run_text = String::new();
                    let mut run_style: Option<RunStyle> = None;
                    let mut run_x = cursor;
                    let mut run_w = 0.0;
                    for piece in &line {
                        let extra = if piece.text == " " { gap_extra } else { 0.0 };
                        if let Some((rel, w, h)) = &piece.image {
                            if let Some(style) = run_style.take() {
                                self.draw_text(&run_text, &style, run_x, baseline, run_w)?;
                                run_text.clear();
                            }
                            let rel = rel.clone();
                            self.draw_image(&rel, cursor, baseline - h - max_size * 0.92 + max_size * 0.2, *w, *h)?;
                            cursor += w;
                            run_x = cursor;
                            run_w = 0.0;
                            continue;
                        }
                        if piece.tab || extra > 0.0 || run_style.as_ref().map(|s| *s != piece.style).unwrap_or(false) {
                            if let Some(style) = run_style.take() {
                                self.draw_text(&run_text, &style, run_x, baseline, run_w)?;
                            }
                            run_text.clear();
                            run_x = cursor;
                            run_w = 0.0;
                        }
                        if !piece.tab {
                            if run_style.is_none() {
                                run_style = Some(piece.style.clone());
                                run_x = cursor;
                            }
                            run_text.push_str(&piece.text);
                            run_w += piece.width;
                        }
                        cursor += piece.width + extra;
                    }
                    if let Some(style) = run_style.take() {
                        self.draw_text(&run_text, &style, run_x, baseline, run_w)?;
                    }
                }
                self.y += line_height;
                first = false;
                any_content = true;
            }
        }
        if !any_content {
            self.y += default_size * 1.17 * para.line.max(0.8);
        }
        self.y += para.after;
        Ok(self.y - start_y)
    }

    fn base_size(&self) -> f32 {
        11.0
    }

    fn table(&mut self, table: &TableModel) -> Result<()> {
        let content_width = self.layout.width - self.layout.left - self.layout.right;
        let mut grid = table.grid.clone();
        let cols = table.rows.iter().map(|r| r.iter().map(|c| c.span).sum::<usize>()).max().unwrap_or(1).max(grid.len()).max(1);
        if grid.len() < cols {
            grid = vec![content_width / cols as f32; cols];
        }
        let total: f32 = grid.iter().sum();
        if total > content_width * 1.02 {
            let k = content_width / total;
            grid.iter_mut().for_each(|w| *w *= k);
        }
        let pad = 5.0;
        for row in &table.rows {
            // Measure.
            let mut heights = Vec::new();
            let mut col = 0;
            for cell in row {
                let span = cell.span.min(grid.len().saturating_sub(col)).max(1);
                let width: f32 = grid[col.min(grid.len() - 1)..(col + span).min(grid.len())].iter().sum();
                let saved = self.y;
                self.y = 0.0;
                let mut h = 0.0;
                for para in &cell.paras {
                    let mut p = para.clone();
                    p.after = p.after.min(4.0);
                    h += self.paragraph(&p, 0.0, width - pad * 2.0, false, false)?;
                }
                self.y = saved;
                heights.push(h + pad * 2.0 - 4.0);
                col += span;
            }
            let row_height = heights.iter().copied().fold(16.0f32, f32::max);
            if self.y + row_height > self.layout.height - self.layout.bottom && self.y > self.layout.top + 1.0 {
                self.new_page()?;
            }
            let top = self.y;
            let mut x = self.layout.left;
            let mut col = 0;
            for cell in row {
                let span = cell.span.min(grid.len().saturating_sub(col)).max(1);
                let width: f32 = grid[col.min(grid.len() - 1)..(col + span).min(grid.len())].iter().sum();
                if let Some(fill) = cell.shade {
                    self.draw_rect(x, top, width, row_height, None, Some(fill))?;
                }
                if table.borders {
                    self.draw_rect(x, top, width, row_height, Some([60, 60, 60]), None)?;
                }
                self.y = top + pad - 2.0;
                for para in &cell.paras {
                    let mut p = para.clone();
                    p.after = p.after.min(4.0);
                    self.paragraph(&p, x + pad, width - pad * 2.0, true, false)?;
                }
                x += width;
                col += span;
            }
            self.y = top + row_height;
        }
        self.y += 8.0;
        Ok(())
    }
}

pub fn render_builtin(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| anyhow!("This is not a valid .docx file."))?;
    let document = read_part(&mut archive, "word/document.xml").ok_or_else(|| anyhow!("The Word file has no document body."))?;
    let (styles, run_defaults, para_defaults) = read_part(&mut archive, "word/styles.xml").map(|x| parse_styles(&x)).unwrap_or_default();
    let mut images = HashMap::new();
    if let Some(rels) = read_part(&mut archive, "word/_rels/document.xml.rels") {
        let mut reader = Reader::from_reader(rels.as_slice());
        let mut buf = Vec::new();
        let mut targets = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Empty(e)) | Ok(Event::Start(e)) if e.local_name().as_ref() == b"Relationship" => {
                    if let (Some(id), Some(target)) = (attr(&e, b"Id"), attr(&e, b"Target")) {
                        if target.contains("media/") {
                            targets.push((id, target));
                        }
                    }
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
        for (id, target) in targets {
            let path = if let Some(stripped) = target.strip_prefix('/') { stripped.to_string() } else { format!("word/{}", target.trim_start_matches("./")) };
            if let Some(data) = read_part(&mut archive, &path) {
                images.insert(id, data);
            }
        }
    }
    let mut base_run = RunStyle { size: 11.0, ..Default::default() };
    apply_patch(&mut base_run, &run_defaults);
    if let Some(normal) = styles.get("Normal") {
        apply_patch(&mut base_run, &normal.run);
    }
    let parser = Parser { styles, base_run, base_para: para_defaults };
    let (blocks, layout) = parser.parse_body(&document);

    let pdfium = crate::engine::pdfium()?;
    let doc = pdfium.create_new_pdf().map_err(|e| anyhow!("{e:?}"))?;
    let mut writer = Writer { doc, fonts: Fonts { tokens: HashMap::new() }, layout: layout.clone(), page_index: None, y: layout.top, images: &images };
    writer.ensure_page()?;
    let content_width = layout.width - layout.left - layout.right;
    for block in &blocks {
        match block {
            BlockModel::Para(p) => {
                writer.paragraph(p, layout.left, content_width, true, true)?;
            }
            BlockModel::Table(t) => writer.table(t)?,
        }
    }
    writer.doc.save_to_bytes().map_err(|e| anyhow!("{e:?}"))
}
