//! Fills designs from a list: one copy for every row, `{Name}` stands for the column of that name.

use std::io::Cursor;

use anyhow::{Context, Result, bail};

use super::pptx_in::parse;
use super::text::{Style, Text};
use super::{Item, Kind, Slide, qr, store};

/// Replaces words and keeps the look of the first letter. Returns how often it was done.
pub fn replace(text: &mut Text, find: &str, with: &str, any_case: bool) -> usize {
    let low = |c: char| if any_case { c.to_lowercase().next().unwrap_or(c) } else { c };
    let find: Vec<char> = find.chars().map(low).collect();
    let mut chars = text.chars();
    if find.is_empty() || chars.len() < find.len() {
        return 0;
    }
    let rest = text.style().clone();
    let (mut i, mut count) = (0, 0);
    while i + find.len() <= chars.len() {
        if (0..find.len()).all(|k| low(chars[i + k].0) == find[k]) {
            let style: Style = chars[i].1.clone();
            let new: Vec<_> = with.chars().map(|c| (c, style.clone())).collect();
            let n = new.len();
            chars.splice(i..i + find.len(), new);
            i += n;
            count += 1;
        } else {
            i += 1;
        }
    }
    if count > 0 {
        text.set_chars(&chars, &rest);
    }
    count
}

/// The same for everything that can be written on a layer.
pub fn replace_in(item: &mut Item, find: &str, with: &str, any_case: bool) -> usize {
    let plain = |s: &mut String| {
        let mut t = Text::plain(s, Style::default());
        let n = replace(&mut t, find, with, any_case);
        if n > 0 {
            *s = t.string();
        }
        n
    };
    let mut count = match &mut item.kind {
        Kind::Table(t) => t.rows.iter_mut().flatten().map(plain).sum(),
        Kind::Chart(c) => c.labels.iter_mut().chain(c.series.iter_mut().map(|s| &mut s.name)).map(plain).sum(),
        Kind::Shape(s) if !s.code.is_empty() => {
            let n = plain(&mut s.code);
            if n > 0
                && let Some(code) = qr::encode(&s.code)
            {
                s.path = code.path(s.radius > 0.0);
            }
            n
        }
        _ => 0,
    };
    if let Some(t) = item.text_mut() {
        count += replace(t, find, with, any_case);
    }
    count += plain(&mut item.link);
    if count > 0 {
        item.fit();
    }
    count
}

/// Names in braces that are used on a slide.
pub fn fields(slide: &Slide) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut look = |text: &str| {
        for part in text.split('{').skip(1) {
            if let Some((name, _)) = part.split_once('}')
                && !name.trim().is_empty()
                && name.len() < 60
                && !out.iter().any(|o| o.eq_ignore_ascii_case(name))
            {
                out.push(name.to_string());
            }
        }
    };
    for i in &slide.items {
        if let Some(t) = i.text() {
            look(&t.string());
        }
        match &i.kind {
            Kind::Table(t) => t.rows.iter().flatten().for_each(|c| look(c)),
            Kind::Shape(s) => look(&s.code),
            _ => {}
        }
        look(&i.link);
    }
    out
}

/// A copy of a slide with the values of one row.
pub fn fill(slide: &Slide, heads: &[String], row: &[String]) -> Slide {
    let mut out = slide.duplicate();
    for item in &mut out.items {
        for (i, head) in heads.iter().enumerate().filter(|h| !h.1.trim().is_empty()) {
            let value = row.get(i).map(String::as_str).unwrap_or("");
            replace_in(item, &format!("{{{}}}", head.trim()), value, true);
        }
    }
    out
}

/// Rows of text that was copied from a spreadsheet or read from a CSV file.
pub fn rows(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let first = text.lines().next().unwrap_or("");
    let split = ['\t', ';', ','].into_iter().max_by_key(|c| (first.matches(*c).count(), *c == '\t')).unwrap_or(',');
    let (mut out, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                out.push(std::mem::take(&mut row));
            }
            c if c == split && !quoted => row.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        out.push(row);
    }
    out.iter_mut().flatten().for_each(|c| *c = c.trim().to_string());
    out.retain(|r: &Vec<String>| r.iter().any(|c| !c.is_empty()));
    out
}

/// The first sheet of an Excel file.
fn workbook(bytes: &[u8]) -> Result<Vec<Vec<String>>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).context("This is not an Excel file (.xlsx)")?;
    fn all(n: &super::pptx_in::Node, out: &mut String) {
        if n.name == "t" {
            out.push_str(&n.text);
        }
        n.kids.iter().filter(|k| k.name != "rPh").for_each(|k| all(k, out));
    }
    let words = |n: &super::pptx_in::Node| {
        let mut out = String::new();
        all(n, &mut out);
        out
    };
    let shared: Vec<String> = store::part(&mut zip, "xl/sharedStrings.xml").ok().and_then(|b| parse(&b).ok()).map(|n| n.kids.iter().map(words).collect()).unwrap_or_default();
    let mut names: Vec<String> = zip.file_names().flatten().map(|n| n.to_string()).filter(|n| n.starts_with("xl/worksheets/sheet")).collect();
    names.sort_by_key(|n| (n.len(), n.clone()));
    let sheet = parse(&store::part(&mut zip, names.first().context("There is no sheet in this file")?)?)?;
    let mut out = Vec::new();
    for r in &sheet.at("sheetData").kids {
        let mut row: Vec<String> = Vec::new();
        for (i, c) in r.kids.iter().enumerate() {
            // Empty cells are left out in the file, so the letters of the address count.
            let column = c.attr("r").map(|a| a.bytes().take_while(u8::is_ascii_uppercase).fold(0usize, |n, b| (n * 26 + (b - b'A') as usize + 1).min(2000))).filter(|n| *n > 0).map(|n| n - 1).unwrap_or(i);
            let raw = c.at("v").text.clone();
            let value = match c.attr("t") {
                Some("s") => raw.trim().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or_default(),
                Some("inlineStr") => words(c.at("is")),
                Some("b") => if raw.trim() == "1" { "Yes" } else { "No" }.into(),
                // Numbers like 0.1 are stored with all digits of the machine.
                None | Some("n") => raw.trim().parse::<f64>().map(|v| ((v * 1e9).round() / 1e9).to_string()).unwrap_or(raw),
                _ => raw,
            };
            row.resize(row.len().max(column + 1), String::new());
            row[column] = value.trim().to_string();
        }
        if row.iter().any(|c| !c.is_empty()) {
            out.push(row);
        }
        if out.len() > 5000 {
            break;
        }
    }
    Ok(out)
}

/// Reads a list from a file.
pub fn file(bytes: &[u8]) -> Result<Vec<Vec<String>>> {
    let out = if bytes.starts_with(b"PK") {
        workbook(bytes)?
    } else {
        // Excel writes CSV in the code page of Windows unless told otherwise.
        rows(&String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|b| *b as char).collect()))
    };
    if out.len() < 2 {
        bail!("The list needs a row of names and at least one row below it");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::{Shape, Table};
    use super::*;

    #[test]
    fn lists_are_read() {
        assert_eq!(rows("Name\tPrice\nRice, 5 kg\t₱250\n\nEggs\t₱9"), [["Name", "Price"], ["Rice, 5 kg", "₱250"], ["Eggs", "₱9"]]);
        assert_eq!(rows("a;b\r\n\"1;\"\"x\"\"\";2,5"), [["a", "b"], ["1;\"x\"", "2,5"]]);
        assert!(file(b"only one row").is_err());
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        use std::io::Write;
        zip.start_file("xl/sharedStrings.xml", o).unwrap();
        zip.write_all(b"<sst><si><t>Name</t></si><si><r><t>Rice </t></r><r><t>5 kg</t></r></si></sst>").unwrap();
        zip.start_file("xl/worksheets/sheet1.xml", o).unwrap();
        zip.write_all(b"<worksheet><sheetData><row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"C1\" t=\"inlineStr\"><is><t>Price</t></is></c></row><row r=\"2\"><c r=\"A2\" t=\"s\"><v>1</v></c><c r=\"C2\"><v>12.300000000000001</v></c></row></sheetData></worksheet>").unwrap();
        assert_eq!(file(&zip.finish().unwrap().into_inner()).unwrap(), [["Name", "", "Price"], ["Rice 5 kg", "", "12.3"]]);
    }

    #[test]
    fn slides_are_filled() {
        let mut s = Slide::default();
        let bold = Style { bold: true, ..Default::default() };
        let mut t = Text::plain("Only {PR", Style::default());
        t.runs.push(super::super::Run { text: "ICE} today".into(), style: bold });
        s.items.push(Item::new(0.0, 0.0, 300.0, 40.0, Kind::Text(t)));
        s.items.push(Item::new(0.0, 0.0, 100.0, 100.0, Kind::Shape(Shape { code: "https://a.b/{Code}".into(), ..Default::default() })));
        s.items.push(Item::new(0.0, 0.0, 300.0, 100.0, Kind::Table(Table { rows: vec![vec!["{name}".into(), "x".into()]], columns: vec![1.0, 1.0], ..Default::default() })));
        assert_eq!(fields(&s), ["PRICE", "Code", "name"]);
        let done = fill(&s, &["Name", "Price", "Code"].map(String::from), &["Rice", "₱9", "77"].map(String::from));
        assert_eq!(done.items[0].text().unwrap().string(), "Only ₱9 today");
        assert!(done.id != s.id && matches!(&done.items[1].kind, Kind::Shape(x) if x.code == "https://a.b/77" && !x.path.is_empty()));
        assert!(matches!(&done.items[2].kind, Kind::Table(t) if t.rows[0][0] == "Rice"));
    }
}
