//! Finds the structure of a page: paragraphs, lists, tables, boxes and columns, in reading order.

use std::collections::{HashMap, HashSet};

use super::page::{Area, Fill, Line, Look, Picture, Rule, Target, inside, overlap, union};
use crate::fonts::{LineMetrics, line_metrics};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Debug)]
pub enum Piece {
    /// Text, how it looks, and extra room after every letter in points.
    Text(String, Look, f32),
    Tab(Look),
    Picture(Picture),
    PageNumber(Look),
    PageCount(Look),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabStop {
    pub at: f32,
    pub right: bool,
    pub dots: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Para {
    pub pieces: Vec<Piece>,
    pub align: Align,
    pub left: f32,
    pub right: f32,
    /// First line against the others; negative when it hangs out.
    pub first: f32,
    pub before: f32,
    pub after: f32,
    /// Times the natural line height.
    pub line: f32,
    /// Fixed line height in points, instead of `line`.
    pub exact: Option<f32>,
    pub tabs: Vec<TabStop>,
    /// Position in [`Context::lists`].
    pub list: Option<usize>,
    pub heading: u8,
    /// Line under the paragraph and its distance.
    pub border: Option<(Rule, f32)>,
    pub page_break: bool,
    pub column_break: bool,
    /// Bookmark number, for links to this place.
    pub bookmark: Option<usize>,
    pub floats: Vec<Float>,
    /// Left, top and width of a frame at a fixed place of the page.
    pub frame: Option<[f32; 3]>,

    pub ascent: f32,
    pub height: f32,
    pub lines: usize,
    pub top: f32,
    pub size: f32,
    pub bold: bool,
    pub letters: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Merge {
    #[default]
    None,
    Start,
    Continue,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum VAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Debug, Default)]
pub struct Cell {
    pub span: usize,
    pub width: f32,
    pub merge: Merge,
    pub fill: Option<[u8; 3]>,
    /// Left, top, right, bottom.
    pub borders: [Option<(f32, [u8; 3])>; 4],
    pub margins: [f32; 2],
    pub align: VAlign,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub height: f32,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    /// Distance from the left edge of the region.
    pub left: f32,
    pub widths: Vec<f32>,
    pub rows: Vec<Row>,
    top: f32,
    bottom: f32,
}

#[derive(Clone, Debug)]
pub enum Block {
    Para(Para),
    Table(Table),
}

/// Something at a fixed place of the page, outside the flow.
#[derive(Clone, Debug)]
pub enum Float {
    Box { area: Area, fill: Option<[u8; 3]>, line: Option<(f32, [u8; 3])>, behind: bool },
    Picture(Picture),
    Text { line: Line, angle: f32, behind: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Marker {
    Bullet(char),
    /// Start value, format name as Word spells it, text before and after the number.
    Number(usize, &'static str, String, String),
}

#[derive(Clone, Debug)]
pub struct List {
    pub marker: Marker,
    pub look: Look,
    pub left: f32,
    pub hanging: f32,
    last: usize,
}

impl List {
    /// Look of the marker in Word: fonts for symbols place their characters differently there.
    pub fn shown(&self) -> Look {
        let mut look = Look { underline: false, strike: false, shade: None, raised: 0, link: 0, ..self.look.clone() };
        if let Marker::Bullet(c) = self.marker {
            look.font = if matches!(c, '•' | '–' | '—' | '-' | '·' | '*') { "Calibri" } else { "Segoe UI Symbol" }.into();
        }
        look
    }
}

/// What is shared by the whole document.
#[derive(Default)]
pub struct Context {
    pub lists: Vec<List>,
    pub links: Vec<Target>,
    pub words: HashSet<String>,
    pub floats: Vec<Float>,
    /// Words that were split at the end of a line.
    pub hyphens: usize,
    metrics: HashMap<(String, bool, bool), LineMetrics>,
    pub tables: usize,
    pub images: usize,
    pub paragraphs: usize,
}

#[derive(Clone, Default)]
pub struct Items {
    pub lines: Vec<Line>,
    pub rules: Vec<Rule>,
    pub fills: Vec<Fill>,
    pub pictures: Vec<Picture>,
}

impl Items {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.pictures.is_empty()
    }

    /// Removes and returns what stands inside an area.
    pub fn take_in(&mut self, area: &Area) -> Items {
        self.take(|c| inside(area, c[0], c[1]))
    }

    fn take(&mut self, keep: impl Fn(&Area) -> bool) -> Items {
        fn split<T: Clone>(all: &mut Vec<T>, wanted: impl Fn(&T) -> bool) -> Vec<T> {
            let out = all.iter().filter(|t| wanted(t)).cloned().collect();
            all.retain(|t| !wanted(t));
            out
        }
        let center = |a: Area| [(a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0, (a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0];
        Items {
            lines: split(&mut self.lines, |l| keep(&center([l.x0, l.middle(), l.x1, l.middle()]))),
            rules: split(&mut self.rules, |r| keep(&center(r.area()))),
            fills: split(&mut self.fills, |f| keep(&center(f.area))),
            pictures: split(&mut self.pictures, |p| keep(&center(p.area))),
        }
    }
}

/// One thing in the flow of a region.
#[derive(Clone)]
enum Unit {
    Line(Line),
    Grid(Box<Grid>),
    Picture(Picture),
}

impl Unit {
    fn area(&self) -> Area {
        match self {
            Unit::Line(l) => l.area(),
            Unit::Grid(g) => g.area(),
            Unit::Picture(p) => p.area,
        }
    }
}

#[derive(Clone)]
struct Grid {
    xs: Vec<f32>,
    ys: Vec<f32>,
    edges: Vec<Rule>,
    fills: Vec<Fill>,
    items: Items,
    /// Drawn with lines or colours, rather than found by how its text lines up.
    ruled: bool,
}

impl Grid {
    fn area(&self) -> Area {
        [self.xs[0], self.ys[0], self.xs[self.xs.len() - 1], self.ys[self.ys.len() - 1]]
    }

    /// The line drawn along an edge.
    fn edge(&self, horizontal: bool, at: f32, from: f32, to: f32) -> Option<&Rule> {
        let covered = |r: &&Rule| r.horizontal == horizontal && (r.at - at).abs() < 3.2 + r.width / 2.0 && overlap(r.from, r.to, from, to) > 0.6 * (to - from);
        if let Some(rule) = self.edges.iter().filter(covered).max_by(|a, b| a.width.total_cmp(&b.width)) {
            return Some(rule);
        }
        // The edge may be drawn in pieces.
        let pieces = || self.edges.iter().filter(|r| r.horizontal == horizontal && (r.at - at).abs() < 3.0);
        (pieces().map(|r| overlap(r.from, r.to, from, to)).sum::<f32>() > 0.75 * (to - from)).then(|| pieces().next()).flatten()
    }

    fn fill_at(&self, x: f32, y: f32) -> Option<&Fill> {
        self.fills.iter().rev().find(|f| inside(&f.area, x, y))
    }
}

fn groups(mut values: Vec<f32>, tolerance: f32) -> Vec<f32> {
    values.sort_by(f32::total_cmp);
    let mut out: Vec<(f32, usize)> = Vec::new();
    for v in values {
        match out.last_mut() {
            Some((sum, n)) if v - *sum / *n as f32 <= tolerance => {
                *sum += v;
                *n += 1;
            }
            _ => out.push((v, 1)),
        }
    }
    out.into_iter().map(|(sum, n)| sum / n as f32).collect()
}

/// Free gaps between spans, as (from, to).
fn gaps(mut spans: Vec<(f32, f32)>, least: f32) -> Vec<(f32, f32)> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut end = f32::NAN;
    for (from, to) in spans {
        if from - end >= least {
            out.push((end, from));
        }
        end = if end.is_nan() { to } else { end.max(to) };
    }
    out
}

fn bullet_char(c: char) -> Option<char> {
    Some(match c {
        '•' | '◦' | '▪' | '▫' | '●' | '○' | '■' | '□' | '‣' | '➢' | '➤' | '✓' | '✔' | '❖' | '◆' | '◇' | '►' | '▸' | '▶' | '★' | '☐' | '☑' | '⁃' | '∙' | '·' => c,
        '–' | '—' | '-' | '*' => c,
        '\u{f0b7}' => '•',
        '\u{f0a7}' | '\u{f06e}' => '▪',
        '\u{f0d8}' => '➢',
        '\u{f0fc}' => '✓',
        '\u{f076}' => '❖',
        '\u{e000}'..='\u{f8ff}' => '•',
        _ => return None,
    })
}

const ROMAN: [&str; 20] = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv", "xv", "xvi", "xvii", "xviii", "xix", "xx"];

/// The list marker a line starts with, and how many characters it takes with the space behind it.
fn marker(line: &Line) -> Option<(Marker, usize)> {
    let end = line.glyphs.iter().position(|g| g.ch.is_whitespace())?;
    let next = line.glyphs[end..].iter().position(|g| !g.ch.is_whitespace())? + end;
    if end > 6 || line.glyphs[0].look.link > 0 {
        return None;
    }
    let word: String = line.glyphs[..end].iter().map(|g| g.ch).collect();
    let gap = line.glyphs[next].x0 - line.glyphs[end - 1].x1;
    if end == 1 {
        let c = line.glyphs[0].ch;
        if let Some(b) = bullet_char(c) {
            // A dash or star is only a bullet when set apart from the text.
            let plain = matches!(c, '–' | '—' | '-' | '*' | '·');
            return (!plain || gap > 0.45 * line.size).then_some((Marker::Bullet(b), next));
        }
        if c == 'o' && line.glyphs[0].look.font.starts_with("Courier") && gap > 0.4 * line.size {
            return Some((Marker::Bullet('○'), next));
        }
        return None;
    }
    let (open, rest) = if let Some(r) = word.strip_prefix('(') { ("(", r) } else { ("", word.as_str()) };
    let (body, close) = if let Some(b) = rest.strip_suffix(')') { (b, ")") } else if let Some(b) = rest.strip_suffix('.').filter(|_| open.is_empty()) { (b, ".") } else { return None };
    // Numbered headings keep their number as text.
    if line.glyphs.iter().all(|g| g.look.bold || g.ch.is_whitespace()) {
        return None;
    }
    let (value, format) = if !body.is_empty() && body.len() <= 3 && body.bytes().all(|b| b.is_ascii_digit()) {
        (body.parse().ok()?, if body.starts_with('0') && body.len() == 2 { "decimalZero" } else { "decimal" })
    } else if body.len() > 1 || matches!(body, "i" | "v" | "x") {
        (ROMAN.iter().position(|r| *r == body.to_lowercase())? + 1, if body.chars().all(|c| c.is_lowercase()) { "lowerRoman" } else { "upperRoman" })
    } else {
        let c = body.chars().next().filter(|c| c.is_ascii_alphabetic())?;
        // "A. Smith" is a name, not a list.
        if c.is_ascii_uppercase() && gap < 0.5 * line.size {
            return None;
        }
        ((c.to_ascii_lowercase() as u8 - b'a') as usize + 1, if c.is_lowercase() { "lowerLetter" } else { "upperLetter" })
    };
    Some((Marker::Number(value, format, open.into(), close.into()), next))
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFF60)
}

/// Splits a line at wide gaps, where it holds the cells of a table.
fn fragments(line: &Line) -> Vec<Line> {
    let mut parts: Vec<Vec<_>> = vec![Vec::new()];
    let mut last: Option<f32> = None;
    for g in &line.glyphs {
        if !g.ch.is_whitespace() {
            if last.is_some_and(|x| g.x0 - x > 0.95 * line.size) {
                parts.push(Vec::new());
            }
            last = Some(g.x1);
        }
        parts.last_mut().unwrap().push(g.clone());
    }
    parts.into_iter().filter_map(Line::new).collect()
}

/// Lines on one baseline.
#[derive(Clone)]
struct Level {
    parts: Vec<Line>,
}

impl Level {
    fn area(&self) -> Area {
        self.parts.iter().map(|l| l.area()).reduce(|a, b| union(&a, &b)).unwrap_or_default()
    }
    fn base(&self) -> f32 {
        self.parts[0].base
    }
    fn size(&self) -> f32 {
        self.parts.iter().map(|l| l.size).fold(0.0, f32::max)
    }
}

fn levels(mut lines: Vec<Line>) -> Vec<Level> {
    lines.sort_by(|a, b| a.base.total_cmp(&b.base));
    let mut out: Vec<Level> = Vec::new();
    for line in lines {
        match out.last_mut() {
            Some(level) if (level.base() - line.base).abs() < 0.35 * line.size.min(level.size()) && level.parts.iter().all(|p| overlap(p.x0, p.x1, line.x0, line.x1) < 0.5 * line.size) => level.parts.push(line),
            _ => out.push(Level { parts: vec![line] }),
        }
    }
    for level in &mut out {
        level.parts.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    }
    out
}

/// `Contents .......... 12`: the text before the dots and what follows them.
fn dotted(line: &Line) -> Option<(Line, Line)> {
    let dot = |c: char| matches!(c, '.' | '·' | '…' | '_') || c.is_whitespace();
    let mut best = (0, 0);
    let mut i = 0;
    while i < line.glyphs.len() {
        let len = line.glyphs[i..].iter().take_while(|g| dot(g.ch)).count();
        if len > best.1 {
            best = (i, len);
        }
        i += len.max(1);
    }
    let (at, len) = best;
    if line.glyphs[at..at + len].iter().filter(|g| !g.ch.is_whitespace()).count() < 4 {
        return None;
    }
    let after = Line::new(line.glyphs[at + len..].to_vec()).filter(|l| l.glyphs.len() < 12)?;
    Some((Line::new(line.glyphs[..at].to_vec())?, after))
}

impl Context {
    fn metrics(&mut self, look: &Look) -> LineMetrics {
        *self.metrics.entry((look.font.clone(), look.bold, look.italic)).or_insert_with(|| line_metrics(&look.font, look.bold, look.italic))
    }

    /// Tables, boxes and separators drawn with lines and colours. What is only decoration goes to `floats`.
    fn grids(&mut self, items: &mut Items, area: &Area) -> Vec<Grid> {
        // White boxes do not show, thin ones are lines.
        let mut fills: Vec<Fill> = Vec::new();
        let mut rules: Vec<Rule> = std::mem::take(&mut items.rules);
        for fill in std::mem::take(&mut items.fills) {
            let [x0, y0, x1, y1] = fill.area;
            let (w, h) = (x1 - x0, y1 - y0);
            let beside = |a: f32| items.lines.iter().any(|l| l.x0 > a && l.x0 - a < 40.0 && l.base > y0 && l.base < y1);
            if fill.color.iter().all(|c| *c > 252) && !fills.iter().any(|f| overlap(f.area[0], f.area[2], x0, x1) * overlap(f.area[1], f.area[3], y0, y1) > 0.0) {
                continue;
            }
            if w <= 8.0 && h > 2.0 * w && (h > 14.0 || beside(x1)) {
                // The coloured bar of a note belongs to the edge it touches.
                rules.push(Rule { horizontal: false, at: if w > 4.0 { x0 + 2.0 } else { (x0 + x1) / 2.0 }, from: y0, to: y1, width: w, color: fill.color });
            } else if h <= 5.0 && w > 3.0 * h {
                rules.push(Rule { horizontal: true, at: (y0 + y1) / 2.0, from: x0, to: x1, width: h, color: fill.color });
            } else {
                fills.push(fill);
            }
        }
        let areas: Vec<Area> = rules.iter().map(|r| r.area()).chain(fills.iter().map(|f| f.area)).collect();
        let n = areas.len();
        let touch = |i: usize, j: usize| {
            let (a, b) = (&areas[i], &areas[j]);
            let reach = 1.6;
            if a[0] > b[2] + reach || b[0] > a[2] + reach || a[1] > b[3] + reach || b[1] > a[3] + reach {
                return false;
            }
            // One well within the other is something of its own.
            let within = |a: &Area, b: &Area| a[0] > b[0] + 2.0 && a[1] > b[1] + 2.0 && a[2] < b[2] - 2.0 && a[3] < b[3] - 2.0;
            !(j >= rules.len() && within(a, b) || i >= rules.len() && within(b, a))
        };
        let mut group: Vec<usize> = (0..n).collect();
        for i in 0..n {
            for j in 0..i {
                if group[i] != group[j] && touch(i, j) {
                    let (from, to) = (group[i], group[j]);
                    group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
                }
            }
        }
        let mut ids: Vec<usize> = group.clone();
        ids.sort();
        ids.dedup();
        let mut out: Vec<Grid> = Vec::new();
        for id in ids {
            let members: Vec<usize> = (0..n).filter(|i| group[*i] == id).collect();
            let edges: Vec<Rule> = members.iter().filter(|i| **i < rules.len()).map(|i| rules[*i]).collect();
            let boxes: Vec<Fill> = members.iter().filter(|i| **i >= rules.len()).map(|i| fills[*i - rules.len()]).collect();
            let mut xs: Vec<f32> = edges.iter().filter(|r| !r.horizontal).map(|r| r.at).collect();
            let mut ys: Vec<f32> = edges.iter().filter(|r| r.horizontal).map(|r| r.at).collect();
            for f in &boxes {
                xs.extend([f.area[0], f.area[2]]);
                ys.extend([f.area[1], f.area[3]]);
            }
            if edges.iter().filter(|r| r.horizontal).count() > 1 || !boxes.is_empty() {
                let long = edges.iter().filter(|r| r.horizontal);
                xs.extend(long.clone().map(|r| r.from).reduce(f32::min));
                xs.extend(long.map(|r| r.to).reduce(f32::max));
            }
            if edges.iter().filter(|r| !r.horizontal).count() > 1 {
                let long = edges.iter().filter(|r| !r.horizontal);
                ys.extend(long.clone().map(|r| r.from).reduce(f32::min));
                ys.extend(long.map(|r| r.to).reduce(f32::max));
            }
            let (xs, ys) = (groups(xs, 3.0), groups(ys, 2.8));
            let mut decoration = || {
                self.floats.extend(boxes.iter().map(|f| Float::Box { area: f.area, fill: Some(f.color), line: None, behind: true }));
                items.rules.extend(edges.iter().copied());
            };
            if xs.len() < 2 || ys.len() < 2 {
                decoration();
                continue;
            }
            let grid = Grid { xs, ys, edges: edges.clone(), fills: boxes.clone(), items: Items::default(), ruled: true };
            let place = grid.area();
            let (w, h) = (place[2] - place[0], place[3] - place[1]);
            let around = [place[0] - 2.0, place[1] - 2.0, place[2] + 2.0, place[3] + 2.0];
            let held: Vec<&Line> = items.lines.iter().filter(|l| inside(&around, (l.x0 + l.x1) / 2.0, l.middle())).collect();
            // Text running over the edge means the box is only a backdrop.
            let crossing = items.lines.iter().filter(|l| l.middle() > place[1] && l.middle() < place[3] && overlap(l.x0, l.x1, place[0], place[2]) > 4.0 && (l.x0 < place[0] - 4.0 || l.x1 > place[2] + 4.0)).count();
            let one = grid.xs.len() == 2 && grid.ys.len() == 2;
            let backdrop = one && (w > 0.97 * (area[2] - area[0]) + 40.0 || h > 0.75 * (area[3] - area[1]) && held.len() > 12);
            let cells = (grid.xs.len() - 1) * (grid.ys.len() - 1);
            let blank = held.is_empty() && !(cells >= 4 && !edges.is_empty() && w > 60.0 && h > 20.0) && !items.pictures.iter().any(|p| inside(&place, (p.area[0] + p.area[2]) / 2.0, (p.area[1] + p.area[3]) / 2.0));
            if crossing * 4 > held.len() || backdrop || blank || h < 7.0 {
                decoration();
                continue;
            }
            out.push(grid);
        }
        // Large ones first: they take what is inside them, smaller tables included.
        out.sort_by(|a, b| {
            let size = |g: &Grid| (g.area()[2] - g.area()[0]) * (g.area()[3] - g.area()[1]);
            size(b).total_cmp(&size(a))
        });
        let mut outer: Vec<Grid> = Vec::new();
        for mut grid in out {
            let a = grid.area();
            let holder = outer.iter_mut().find(|g| {
                let b = g.area();
                a[0] > b[0] - 1.0 && a[1] > b[1] - 1.0 && a[2] < b[2] + 1.0 && a[3] < b[3] + 1.0
            });
            match holder {
                Some(holder) => {
                    holder.items.rules.append(&mut grid.edges);
                    holder.items.fills.append(&mut grid.fills);
                }
                None => {
                    let place = [a[0] - 2.0, a[1] - 2.0, a[2] + 2.0, a[3] + 2.0];
                    grid.items = items.take(|c| inside(&place, c[0], c[1]));
                    outer.push(grid);
                }
            }
        }
        outer
    }

    /// Turns a ruled grid into a Word table.
    fn table(&mut self, mut grid: Grid, left: f32) -> Table {
        self.split_open_rows(&mut grid);
        let (cols, rows) = (grid.xs.len() - 1, grid.ys.len() - 1);
        let mid = |v: &[f32], i: usize| (v[i] + v[i + 1]) / 2.0;
        // Is there an edge at the right of / below a cell?
        let parted = |fill: (Option<&Fill>, Option<&Fill>)| match fill {
            (Some(a), Some(b)) => a.area != b.area,
            (None, None) => false,
            _ => true,
        };
        let right_edge = |r: usize, c: usize| {
            let y = mid(&grid.ys, r);
            grid.edge(false, grid.xs[c + 1], grid.ys[r], grid.ys[r + 1]).is_some() || !grid.ruled || parted((grid.fill_at(mid(&grid.xs, c), y), grid.fill_at(mid(&grid.xs, c + 1), y)))
        };
        let bottom_edge = |r: usize, c: usize| {
            let x = mid(&grid.xs, c);
            grid.edge(true, grid.ys[r + 1], grid.xs[c], grid.xs[c + 1]).is_some() || !grid.ruled || parted((grid.fill_at(x, mid(&grid.ys, r)), grid.fill_at(x, mid(&grid.ys, r + 1))))
        };
        // Which cell each place belongs to: (row, column) of its top left, with its size there.
        let mut owner = vec![vec![None::<(usize, usize)>; cols]; rows];
        let mut spans: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        for r in 0..rows {
            for c in 0..cols {
                if owner[r][c].is_some() {
                    continue;
                }
                let mut w = 1;
                while c + w < cols && owner[r][c + w].is_none() && !right_edge(r, c + w - 1) {
                    w += 1;
                }
                let mut h = 1;
                while r + h < rows && (c..c + w).all(|k| owner[r + h][k].is_none() && !bottom_edge(r + h - 1, k)) && (c..c + w - 1).all(|k| !right_edge(r + h, k)) {
                    h += 1;
                }
                (r..r + h).for_each(|y| (c..c + w).for_each(|x| owner[y][x] = Some((r, c))));
                spans.insert((r, c), (w, h));
            }
        }
        // Put the contents in.
        let mut held: HashMap<(usize, usize), Items> = HashMap::new();
        let find = |v: &[f32], x: f32| v.windows(2).position(|w| x < w[1]).unwrap_or(v.len() - 2);
        let mut all = std::mem::take(&mut grid.items);
        // A line may run through several cells.
        let mut lines = Vec::new();
        for line in std::mem::take(&mut all.lines) {
            let r = find(&grid.ys, line.middle());
            let place = |x: f32| owner[r][find(&grid.xs, x)];
            if place(line.x0 + 1.0) == place(line.x1 - 1.0) {
                lines.push(line);
                continue;
            }
            let mut part = Vec::new();
            let mut at = None;
            for g in line.glyphs {
                let here = if g.ch.is_whitespace() { at } else { place((g.x0 + g.x1) / 2.0) };
                if here != at && !part.is_empty() {
                    lines.extend(Line::new(std::mem::take(&mut part)));
                }
                at = here;
                part.push(g);
            }
            lines.extend(Line::new(part));
        }
        for line in lines {
            let key = owner[find(&grid.ys, line.middle())][find(&grid.xs, (line.x0 + line.x1) / 2.0)].unwrap();
            held.entry(key).or_default().lines.push(line);
        }
        for picture in all.pictures {
            let key = owner[find(&grid.ys, (picture.area[1] + picture.area[3]) / 2.0)][find(&grid.xs, (picture.area[0] + picture.area[2]) / 2.0)].unwrap();
            held.entry(key).or_default().pictures.push(picture);
        }
        for rule in all.rules {
            let a = rule.area();
            let key = owner[find(&grid.ys, (a[1] + a[3]) / 2.0)][find(&grid.xs, (a[0] + a[2]) / 2.0)].unwrap();
            held.entry(key).or_default().rules.push(rule);
        }
        for fill in all.fills {
            let key = owner[find(&grid.ys, (fill.area[1] + fill.area[3]) / 2.0)][find(&grid.xs, (fill.area[0] + fill.area[2]) / 2.0)].unwrap();
            held.entry(key).or_default().fills.push(fill);
        }

        let outer = |key: (usize, usize)| {
            let (w, h) = spans[&key];
            [grid.xs[key.1], grid.ys[key.0], grid.xs[key.1 + w], grid.ys[key.0 + h]]
        };
        let extent = |items: &Items| items.lines.iter().map(|l| (l.x0, l.x1)).chain(items.pictures.iter().map(|p| (p.area[0], p.area[2]))).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        // Room between the edges and the text: the same for all cells of a drawn table, else per column.
        let common = held.iter().filter_map(|(k, items)| extent(items).map(|e| e.0 - outer(*k)[0])).fold(f32::MAX, f32::min).clamp(0.0, 14.0);
        let tight = held.iter().filter_map(|(k, items)| extent(items).map(|e| outer(*k)[2] - e.1)).fold(f32::MAX, f32::min).clamp(0.0, common.max(3.0));
        let mut margins = vec![[common, tight]; cols];
        if !grid.ruled {
            for (c, margin) in margins.iter_mut().enumerate() {
                let here = || held.iter().filter(|(k, _)| k.1 == c && spans[k].0 == 1).filter_map(|(_, items)| extent(items));
                let from = here().map(|e| e.0).fold(f32::MAX, f32::min);
                let to = here().map(|e| e.1).fold(f32::MIN, f32::max);
                if from < to {
                    *margin = [(from - grid.xs[c]).max(0.0), (grid.xs[c + 1] - to).max(0.0)];
                }
            }
        }
        // Columns whose cells are centred or set to the right.
        let mut votes: HashMap<usize, HashMap<Align, usize>> = HashMap::new();
        for (key, items) in &held {
            if spans[key].0 == 1 && items.pictures.is_empty() {
                let o = outer(*key);
                let room = [o[0] + margins[key.1][0], o[2] - margins[key.1][1].max(if grid.ruled { common } else { 0.0 })];
                for align in fits(&items.lines, room) {
                    *votes.entry(key.1).or_default().entry(align).or_default() += 1;
                }
            }
        }
        let mut out = Table { left: grid.xs[0] - left, widths: grid.xs.windows(2).map(|w| w[1] - w[0]).collect(), top: grid.ys[0], bottom: grid.ys[rows], ..Default::default() };
        for r in 0..rows {
            let mut row = Row { height: grid.ys[r + 1] - grid.ys[r], cells: Vec::new() };
            let mut c = 0;
            let mut thickest = 0.0f32;
            while c < cols {
                let key = owner[r][c].unwrap();
                let (w, h) = spans[&key];
                let o = outer(key);
                let (ax, ay) = ((o[0] + o[2]) / 2.0, mid(&grid.ys, r));
                let line = |rule: Option<&Rule>| rule.filter(|r| r.width > 0.0).map(|r| (r.width, r.color));
                let mut cell = Cell {
                    span: w,
                    width: o[2] - o[0],
                    merge: if h == 1 { Merge::None } else if key.0 == r { Merge::Start } else { Merge::Continue },
                    fill: grid.fill_at(ax, ay).map(|f| f.color),
                    borders: [
                        line(grid.edge(false, o[0], grid.ys[r], grid.ys[r + 1])),
                        line(grid.edge(true, o[1], o[0], o[2])).filter(|_| key.0 == r),
                        line(grid.edge(false, o[2], grid.ys[r], grid.ys[r + 1])),
                        line(grid.edge(true, o[3], o[0], o[2])).filter(|_| key.0 + h == r + 1),
                    ],
                    margins: [margins[c][0], margins[c + w - 1][1]],
                    ..Default::default()
                };
                thickest = thickest.max(cell.borders[1].map(|b| b.0).unwrap_or(0.0));
                if key.0 == r {
                    let items = held.remove(&key).unwrap_or_default();
                    let content = extent_y(&items);
                    let vote = votes.get(&c).and_then(|v| v.iter().max_by_key(|(_, n)| **n)).map(|(a, _)| *a).filter(|_| w == 1);
                    let room = [o[0] + cell.margins[0], o[2] - cell.margins[1].max(if grid.ruled { common } else { 0.0 }).min((o[2] - o[0]) / 3.0)];
                    let flat = items.lines.iter().map(|l| (l.base * 2.0) as i32).collect::<HashSet<_>>().len();
                    if let Some((top, bottom)) = content {
                        let (above, below) = (top - o[1], o[3] - bottom);
                        let slack = above + below;
                        cell.align = if h == 1 && flat <= 1 && slack < 6.0 || (above - below).abs() < 0.12 * slack.max(20.0) { VAlign::Center } else if above > below { VAlign::Bottom } else { VAlign::Top };
                    }
                    let start = if cell.align == VAlign::Top { o[1] + cell.borders[1].map(|b| b.0 / 2.0).unwrap_or(0.0) } else { content.map(|c| c.0).unwrap_or(o[1]) };
                    cell.blocks = self.region(items, [room[0], start, room[1], o[3]], vote);
                    cell.margins[1] = (o[2] - room[1]).max(0.0).min(cell.margins[1].max(0.0));
                    if cell.align != VAlign::Top
                        && let Some(Block::Para(p)) = cell.blocks.first_mut()
                    {
                        p.before = 0.0;
                    }
                }
                row.cells.push(cell);
                c += w;
            }
            // Word adds the thickness of the line above to every row.
            row.height = (row.height - thickest).max(1.0);
            out.rows.push(row);
        }
        self.tables += usize::from(grid.ruled || cols > 1 && rows > 1);
        out
    }

    /// Splits tall rows of tables that only rule some of their lines, and finds columns without rules between them.
    fn split_open_rows(&mut self, grid: &mut Grid) {
        if !grid.ruled || grid.xs.len() < 2 {
            return;
        }
        let place = grid.area();
        let one_box = grid.ys.len() == 2 && grid.xs.len() == 2;
        if one_box {
            return;
        }
        // No line between any columns: read them from the text.
        let inner = grid.edges.iter().any(|r| !r.horizontal && r.at > place[0] + 4.0 && r.at < place[2] - 4.0) || grid.xs.len() > 2;
        if !inner && grid.ys.len() > 2 {
            let parts: Vec<Line> = grid.items.lines.iter().flat_map(fragments).collect();
            let found = gaps(parts.iter().filter(|p| p.x1 - p.x0 < 0.7 * (place[2] - place[0])).map(|p| (p.x0, p.x1)).collect(), 5.0);
            if !found.is_empty() && parts.len() >= grid.ys.len() {
                for (a, b) in found {
                    let x = b - ((b - a) / 2.0).min(6.0);
                    grid.xs.push(x);
                    for w in grid.ys.windows(2) {
                        // Open cells: an edge without a line.
                        let crossed = grid.items.lines.iter().any(|l| l.middle() > w[0] && l.middle() < w[1] && l.x0 < a && l.x1 > b && fragments(l).len() == 1);
                        if !crossed {
                            grid.edges.push(Rule { horizontal: false, at: x, from: w[0], to: w[1], width: 0.0, color: [255; 3] });
                        }
                    }
                }
                grid.xs.sort_by(f32::total_cmp);
                grid.items.lines = parts;
            }
        }
        if grid.xs.len() < 3 {
            return;
        }
        let mut more: Vec<f32> = Vec::new();
        for r in 0..grid.ys.len() - 1 {
            let (y0, y1) = (grid.ys[r], grid.ys[r + 1]);
            let lines: Vec<Line> = grid.items.lines.iter().filter(|l| l.middle() > y0 && l.middle() < y1).cloned().collect();
            let rows = levels(lines);
            if rows.len() < 3 || y1 - y0 < 40.0 {
                continue;
            }
            let column = |x: f32| grid.xs.windows(2).position(|w| x < w[1]);
            let filled = |l: &Level| l.parts.iter().filter_map(|p| column((p.x0 + p.x1) / 2.0)).collect::<HashSet<_>>().len();
            let full = rows.iter().filter(|l| filled(l) * 2 > grid.xs.len() - 1).count();
            let leads: Vec<bool> = rows.iter().map(|l| l.parts.iter().any(|p| column(p.x0 + 1.0) == Some(0))).collect();
            let pitch: Vec<f32> = rows.windows(2).map(|w| w[1].base() - w[0].base()).collect();
            // Several rows of short entries, not one row of wrapped text.
            if full * 10 >= rows.len() * 8 && leads.iter().all(|l| *l) && pitch.iter().all(|p| *p > 1.45 * rows[0].size()) {
                more.extend(rows.windows(2).map(|w| (w[0].area()[3] + w[1].area()[1]) / 2.0));
            }
        }
        for y in more {
            grid.ys.push(y);
            grid.edges.push(Rule { horizontal: true, at: y, from: place[0], to: place[2], width: 0.0, color: [255; 3] });
        }
        grid.ys.sort_by(f32::total_cmp);
    }

    /// Everything inside an area, as paragraphs and tables from top to bottom.
    pub fn region(&mut self, mut items: Items, area: Area, vote: Option<Align>) -> Vec<Block> {
        let grids = self.grids(&mut items, &area);
        // Pictures under text stay behind it.
        let mut units: Vec<Unit> = Vec::new();
        for picture in std::mem::take(&mut items.pictures) {
            let covered = items.lines.iter().filter(|l| inside(&picture.area, (l.x0 + l.x1) / 2.0, l.middle())).count();
            self.images += 1;
            if picture.behind || covered > 0 {
                self.floats.push(Float::Picture(Picture { behind: true, ..picture }));
            } else {
                units.push(Unit::Picture(picture));
            }
        }
        units.extend(grids.into_iter().map(|g| Unit::Grid(Box::new(g))));
        units.extend(items.lines.into_iter().map(Unit::Line));
        units.sort_by(|a, b| a.area()[1].total_cmp(&b.area()[1]));

        // Bands of things that stand next to each other.
        let mut bands: Vec<(Vec<Unit>, Area)> = Vec::new();
        for unit in units {
            let a = unit.area();
            let slack = if matches!(unit, Unit::Line(_)) { 0.12 * (a[3] - a[1]) } else { 0.5 };
            match bands.last_mut() {
                Some((band, whole)) if a[1] < whole[3] - slack => {
                    *whole = union(whole, &a);
                    band.push(unit);
                }
                _ => bands.push((vec![unit], a)),
            }
        }
        let mut out: Vec<Block> = Vec::new();
        let mut waiting: Vec<Line> = Vec::new();
        for (band, whole) in bands {
            if band.iter().all(|u| matches!(u, Unit::Line(_))) {
                waiting.extend(band.into_iter().filter_map(|u| if let Unit::Line(l) = u { Some(l) } else { None }));
                continue;
            }
            out.extend(self.text(std::mem::take(&mut waiting), &mut items.rules, &area, vote));
            if band.len() == 1 {
                out.extend(self.unit(band.into_iter().next().unwrap(), &area));
            } else {
                self.beside(band, whole, &area, &mut items.rules, &mut out, vote);
            }
        }
        out.extend(self.text(waiting, &mut items.rules, &area, vote));
        self.rules(&mut out, items.rules, &area);
        space_out(&mut out, area[1]);
        out
    }

    fn unit(&mut self, unit: Unit, area: &Area) -> Option<Block> {
        match unit {
            Unit::Grid(grid) => Some(Block::Table(self.table(*grid, area[0]))),
            Unit::Picture(picture) => {
                let [x0, y0, x1, y1] = picture.area;
                let (before, behind) = (x0 - area[0], area[2] - x1);
                let align = if before > 6.0 && (before - behind).abs() < 6.0 { Align::Center } else { Align::Left };
                Some(Block::Para(Para {
                    left: if align == Align::Left { before.clamp(-area[0], (area[2] - area[0]) * 0.95) } else { 0.0 },
                    align,
                    pieces: vec![Piece::Picture(picture)],
                    line: 1.0,
                    top: y0,
                    ascent: y1 - y0,
                    height: y1 - y0 + 0.4,
                    lines: 1,
                    size: 1.0,
                    ..Default::default()
                }))
            }
            Unit::Line(_) => None,
        }
    }

    /// Things side by side go into the cells of a table without lines.
    fn beside(&mut self, band: Vec<Unit>, whole: Area, area: &Area, rules: &mut Vec<Rule>, out: &mut Vec<Block>, vote: Option<Align>) {
        let between = gaps(band.iter().map(|u| (u.area()[0], u.area()[2])).collect(), 2.0);
        if between.is_empty() {
            // On top of each other: large things in order, small pictures stay where they are.
            let mut lines = Vec::new();
            let many = band.iter().any(|u| !matches!(u, Unit::Picture(_)));
            let mut rest = Vec::new();
            for unit in band {
                match unit {
                    Unit::Line(line) => lines.push(line),
                    Unit::Picture(p) if many => self.floats.push(Float::Picture(p)),
                    other => rest.push(other),
                }
            }
            for unit in rest {
                let top = unit.area()[1];
                let above: Vec<Line> = lines.iter().filter(|l| l.middle() < top).cloned().collect();
                lines.retain(|l| l.middle() >= top);
                out.extend(self.text(above, rules, area, vote));
                out.extend(self.unit(unit, area));
            }
            out.extend(self.text(lines, rules, area, vote));
            return;
        }
        let mut xs = vec![whole[0].min(area[0].max(whole[0] - 40.0))];
        xs.extend(between.iter().map(|(a, b)| b - ((b - a) / 2.0).min(6.0)));
        xs.push(whole[2].max(area[2].min(whole[2] + 60.0)));
        let mut row = Row { height: whole[3] - whole[1], cells: Vec::new() };
        for w in xs.windows(2) {
            let mut items = Items::default();
            for unit in band.iter().filter(|u| u.area()[0] > w[0] - 1.0 && u.area()[0] < w[1] - 1.0) {
                match unit.clone() {
                    Unit::Line(line) => items.lines.push(line),
                    Unit::Picture(picture) => items.pictures.push(picture),
                    Unit::Grid(mut grid) => {
                        items.rules.append(&mut grid.edges);
                        items.fills.append(&mut grid.fills);
                        items.rules.append(&mut grid.items.rules);
                        items.fills.append(&mut grid.items.fills);
                        items.lines.append(&mut grid.items.lines);
                        items.pictures.append(&mut grid.items.pictures);
                    }
                }
            }
            let from = items.lines.iter().map(|l| l.x0).chain(items.pictures.iter().map(|p| p.area[0])).chain(items.rules.iter().map(|r| r.area()[0])).chain(items.fills.iter().map(|f| f.area[0])).fold(w[1], f32::min).max(w[0]);
            self.images -= items.pictures.len().min(self.images);
            let blocks = self.region(items, [from, whole[1], w[1], whole[3]], None);
            row.cells.push(Cell { span: 1, width: w[1] - w[0], margins: [from - w[0], 0.0], blocks, ..Default::default() });
        }
        out.push(Block::Table(Table { left: xs[0] - area[0], widths: xs.windows(2).map(|w| w[1] - w[0]).collect(), rows: vec![row], top: whole[1], bottom: whole[3] }));
    }

    /// Lines without anything between them: paragraphs, rows with tabs and tables without lines.
    fn text(&mut self, lines: Vec<Line>, rules: &mut Vec<Rule>, area: &Area, vote: Option<Align>) -> Vec<Block> {
        let mut out = Vec::new();
        let mut rows: Vec<Level> = Vec::new();
        for mut level in levels(lines) {
            // A bullet or number set apart from its text belongs to it.
            if level.parts.len() > 1 && level.parts[0].glyphs.len() < 6 && level.parts[1].x0 - level.parts[0].x0 < 4.5 * level.size() {
                let whole = joined(&Level { parts: level.parts[..2].to_vec() });
                if marker(&whole).is_some_and(|m| m.1 == level.parts[0].glyphs.len() + 1) {
                    level.parts.splice(..2, [whole]);
                }
            }
            let parts: Vec<Line> = level.parts.iter().flat_map(|l| if dotted(l).is_some() || marker(l).is_some_and(|m| fragments(l).len() == 2 && l.glyphs[m.1].x0 - l.x0 < 5.0 * l.size) { vec![l.clone()] } else { fragments(l) }).collect();
            rows.push(Level { parts });
        }
        let mut plain: Vec<Line> = Vec::new();
        let mut i = 0;
        while i < rows.len() {
            // Rows of several parts close to each other belong together.
            let mut end = i;
            if rows[i].parts.len() > 1 {
                end = i + 1;
                let mut j = i + 1;
                while j < rows.len() && rows[j].base() - rows[j - 1].base() < 3.2 * rows[j].size().max(rows[j - 1].size()) {
                    let alone = rows[j].parts.len() == 1;
                    let far = j > i + 1 && rows[j].base() - rows[j - 1].base() > 1.5 * (rows[j - 1].base() - rows[j - 2].base());
                    // A heading ends the table.
                    if alone && ((rows[j].size() / rows[i].size() - 1.0).abs() > 0.12 || far) {
                        break;
                    }
                    if !alone {
                        end = j + 1;
                    } else if j - end >= 3 {
                        break;
                    }
                    j += 1;
                }
                // The last cell may go on below.
                while end < rows.len() && end - i > 1 && rows[end].parts.len() == 1 && rows[end].parts[0].x0 > rows[i].parts[1].x0 - 2.0 && rows[end].base() - rows[end - 1].base() < 1.5 * rows[end].size() {
                    end += 1;
                }
            }
            if end == i {
                plain.append(&mut rows[i].parts);
                i += 1;
                continue;
            }
            // Text with stretched spaces is not a table.
            let run = &rows[i..end];
            let whole = run.iter().map(|r| r.area()).reduce(|a, b| union(&a, &b)).unwrap();
            let single = |r: &Level| r.parts.windows(2).all(|w| w[1].x0 - w[0].x1 < 2.6 * r.size()) && r.parts[0].x0 < area[0] + 4.0 && r.area()[2] > area[2] - 4.0;
            if run.len() == 1 && single(&run[0]) && r_len(&run[0]) > 30 {
                plain.push(joined(&run[0]));
                i = end;
                continue;
            }
            let spans: Vec<(f32, f32)> = run.iter().flat_map(|r| r.parts.iter().map(|p| (p.x0, p.x1))).collect();
            let between = gaps(spans, 4.0);
            let filled = run.iter().map(|r| r.parts.len()).sum::<usize>();
            let cols = between.len() + 1;
            let good = !between.is_empty() && (run.len() >= 3 || run.len() == 2 && cols >= 3) && filled * 10 >= run.len() * cols * 4;
            if good {
                out.extend(self.paragraphs(std::mem::take(&mut plain), area, vote));
                let table = self.loose_table(&rows[i..end], &between, whole, rules);
                out.push(Block::Table(self.table(table, area[0])));
            } else {
                for row in &rows[i..end] {
                    if row.parts.len() > 1 {
                        out.extend(self.paragraphs(std::mem::take(&mut plain), area, vote));
                        out.push(Block::Para(self.tabbed(&row.parts, area)));
                    } else {
                        plain.extend(row.parts.iter().cloned());
                    }
                }
            }
            i = end;
        }
        out.extend(self.paragraphs(plain, area, vote));
        out
    }

    /// Text that lines up in columns, without lines around it.
    fn loose_table(&mut self, rows: &[Level], between: &[(f32, f32)], whole: Area, rules: &mut Vec<Rule>) -> Grid {
        let mut xs = vec![whole[0]];
        xs.extend(between.iter().map(|(a, b)| b - ((b - a) / 2.0).min(5.0)));
        xs.push(whole[2]);
        // Lines above, between and below the rows are its borders.
        let mine = |r: &Rule| r.horizontal && r.at > whole[1] - 9.0 && r.at < whole[3] + 9.0 && overlap(r.from, r.to, whole[0], whole[2]) > 0.5 * (r.to - r.from);
        let edges: Vec<Rule> = rules.iter().filter(|r| mine(r)).copied().collect();
        rules.retain(|r| !mine(r));
        if let Some(from) = edges.iter().map(|r| r.from).reduce(f32::min) {
            xs[0] = xs[0].min(from);
            let last = xs.len() - 1;
            xs[last] = xs[last].max(edges.iter().map(|r| r.to).fold(f32::MIN, f32::max));
        }
        let pitch: Vec<f32> = rows.windows(2).map(|w| w[1].base() - w[0].base()).collect();
        let least = pitch.iter().copied().fold(f32::MAX, f32::min);
        let most = pitch.iter().copied().fold(0.0, f32::max);
        let mut ys = vec![edges.iter().map(|r| r.at).filter(|y| *y < rows[0].area()[1] + 3.0).fold(whole[1], f32::min)];
        for (w, p) in rows.windows(2).zip(&pitch) {
            let (above, below) = (w[0].area(), w[1].area());
            let ruled = edges.iter().find(|r| r.at > w[0].base() && r.at < w[1].base());
            let leads = w[1].parts[0].x0 < xs[1];
            let goes_on = *p < 1.45 * w[1].size() && if most > 1.25 * least { *p < 1.12 * least } else { !leads };
            if let Some(rule) = ruled {
                ys.push(rule.at);
            } else if !goes_on {
                ys.push((above[3] + below[1]) / 2.0);
            }
        }
        ys.push(edges.iter().map(|r| r.at).filter(|y| *y > rows[rows.len() - 1].base()).fold(whole[3], f32::max));
        Grid { xs, ys, edges, fills: Vec::new(), items: Items { lines: rows.iter().flat_map(|r| r.parts.clone()).collect(), ..Default::default() }, ruled: false }
    }

    /// One line whose parts stand at tab stops.
    fn tabbed(&mut self, parts: &[Line], area: &Area) -> Para {
        let mut para = self.paragraph(&parts[..1], area, Some(Align::Left));
        para.right = 0.0;
        para.align = Align::Left;
        for (i, part) in parts.iter().enumerate().skip(1) {
            let last = i + 1 == parts.len();
            let right = last && (part.x1 - area[2]).abs() < 3.0;
            para.tabs.push(TabStop { at: if right { area[2] - area[0] } else { part.x0 - area[0] }, right, dots: false });
            para.pieces.push(Piece::Tab(part.glyphs[0].look.clone()));
            let more = self.paragraph(std::slice::from_ref(part), area, Some(Align::Left));
            para.pieces.extend(more.pieces);
            para.letters += more.letters;
        }
        para
    }

    fn paragraphs(&mut self, lines: Vec<Line>, area: &Area, vote: Option<Align>) -> Vec<Block> {
        let mut out: Vec<Block> = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            if let Some((text, number)) = dotted(&lines[i]) {
                let mut para = self.tabbed(&[text, number.clone()], area);
                if let Some(stop) = para.tabs.last_mut() {
                    *stop = TabStop { at: number.x1 - area[0], right: true, dots: true };
                }
                out.push(Block::Para(para));
                i += 1;
                continue;
            }
            let mut end = i + 1;
            while end < lines.len() && self.goes_on(&lines, i, end, area) {
                end += 1;
            }
            out.push(Block::Para(self.paragraph(&lines[i..end], area, vote)));
            i = end;
        }
        out
    }

    /// Does the line at `at` continue the paragraph that starts at `start`?
    fn goes_on(&self, lines: &[Line], start: usize, at: usize, area: &Area) -> bool {
        let (first, before, line) = (&lines[start], &lines[at - 1], &lines[at]);
        let size = before.size;
        if (line.size - size).abs() > 0.08 * size || marker(line).is_some() || dotted(line).is_some() {
            return false;
        }
        let fixed = |l: &Line| l.glyphs.iter().all(|g| ["Consolas", "Courier New", "Cascadia Mono", "Lucida Console"].contains(&g.look.font.as_str()));
        if fixed(line) && fixed(before) {
            return false;
        }
        let pitch = line.base - before.base;
        if pitch < 0.8 * size || pitch > 2.1 * size {
            return false;
        }
        if at - start >= 2 {
            let usual = before.base - lines[at - 2].base;
            if (pitch - usual).abs() > 0.09 * size {
                return false;
            }
        } else {
            // The distance lines usually have here.
            let near = lines[start.saturating_sub(12)..(at + 12).min(lines.len())].windows(2).filter(|w| (w[0].size - size).abs() < 0.3 && (w[1].size - size).abs() < 0.3).map(|w| w[1].base - w[0].base).filter(|p| *p > 0.8 * size).fold(f32::MAX, f32::min);
            if pitch > 1.12 * near || pitch > 1.75 * size {
                return false;
            }
        }
        // A bold line on its own is a heading of what follows.
        let strong = |l: &Line| l.glyphs.iter().filter(|g| !g.ch.is_whitespace()).all(|g| g.look.bold);
        let color = |l: &Line| l.glyphs[0].look.color;
        if strong(before) != strong(line) && (strong(before) && at - start == 1 && color(before) != color(line) || strong(line) && line.glyphs.len() > 3 && before.x1 < area[2] - 0.25 * (area[2] - area[0])) {
            return false;
        }
        let list = marker(first).map(|(_, n)| first.glyphs[n].x0);
        let own_left = if at - start >= 2 { before.x0 } else { list.unwrap_or(first.x0) };
        let centered = ((before.x0 + before.x1) - (line.x0 + line.x1)).abs() < 2.5 && (before.x0 - line.x0).abs() > 2.0;
        if !centered {
            if list.is_some() && line.x0 < own_left - 0.6 * size && line.x0 > first.x0 + 0.5 * size {
                return false;
            }
            if list.is_some() && line.x0 < first.x0 - 2.0 {
                return false;
            }
            // Indented first line of the next paragraph.
            if at - start >= 2 && line.x0 > own_left + 0.7 * size {
                return false;
            }
            if at - start == 1 && list.is_none() && line.x0 > first.x0 + 4.5 * size {
                return false;
            }
        }
        // Text set to the right.
        if (before.x1 - line.x1).abs() < 1.0 && (before.x0 - line.x0).abs() > 1.5 * size && (line.x1 - area[2]).abs() < 3.0 && line.x0 > area[0] + 2.0 * size {
            return before.x0 - area[0] < line.first_word() + 0.35 * size;
        }
        // Would the first word have fitted on the line before?
        let room = |edge: f32| edge - before.x1 > line.first_word() + 0.35 * size;
        let near = &lines[start.saturating_sub(8)..(at + 8).min(lines.len())];
        let same: Vec<&Line> = near.iter().filter(|l| (l.size - size).abs() < 0.3 && (l.x0 - line.x0).abs() < 3.0 * size).collect();
        let edge = same.iter().map(|l| l.x1).fold(before.x1.max(line.x1), f32::max);
        let filling = same.iter().filter(|l| l.x1 > edge - 5.0 * size).count();
        if centered {
            return !room(area[2] - (before.x0 - area[0]).max(0.0)) || pitch < 1.35 * size && !room(area[2] - (before.x0 - area[0]).max(0.0) * 0.5);
        }
        if room(area[2]) {
            // Narrower text than the region: only when several lines end at the same place.
            let narrow = filling >= 2 && filling * 2 >= same.len() && same.len() > 2 && edge - line.x0 > 14.0 * size;
            if !narrow || room(edge) {
                return false;
            }
        }
        true
    }

    /// A line at its exact place on the page.
    pub fn framed(&mut self, line: Line, page_width: f32) -> Para {
        let area = [line.x0, 0.0, line.x1, 0.0];
        let place = (line.x0, line.base, ((line.x1 - line.x0) * 1.05 + line.size).min(page_width - line.x0));
        let plain = Line { glyphs: line.glyphs.clone(), ..line };
        let mut para = self.paragraph(std::slice::from_ref(&plain), &area, Some(Align::Left));
        if let Some(list) = para.list.take() {
            // The marker stays plain text here.
            self.lists.remove(list);
            for look in plain.glyphs.iter().map(|g| &g.look) {
                self.metrics(look);
            }
            para.pieces = self.pieces(std::slice::from_ref(&plain));
        }
        (para.left, para.right, para.first) = (0.0, 0.0, 0.0);
        let height = 1.2 * plain.size;
        para.exact = Some(height);
        para.frame = Some([place.0, place.1 - 0.8 * height, place.2.max(4.0)]);
        para
    }

    fn paragraph(&mut self, lines: &[Line], area: &Area, vote: Option<Align>) -> Para {
        let mark = marker(&lines[0]).filter(|_| lines[0].x0 < area[0] + 0.6 * (area[2] - area[0]));
        let size = lines.iter().map(|l| l.size).fold(0.0, f32::max);
        let mut para = Para { line: 1.0, lines: lines.len(), size, bold: lines.iter().flat_map(|l| &l.glyphs).all(|g| g.look.bold || g.ch.is_whitespace()), ..Default::default() };
        let mut text = lines.to_vec();
        let mut hanging = 0.0;
        let mut own = None;
        if let Some((marker, len)) = mark {
            let look = text[0].glyphs[0].look.clone();
            let from = text[0].x0;
            let rest = Line::new(text[0].glyphs[len..].to_vec());
            if let Some(rest) = rest {
                hanging = rest.x0 - from;
                text[0] = rest;
                own = Some((marker, look));
            }
        }
        let n = text.len();
        para.letters = text.iter().map(|l| l.glyphs.iter().filter(|g| !g.ch.is_whitespace()).count()).sum();

        // Alignment.
        let (left, right) = (area[0], area[2]);
        let low = |f: &dyn Fn(&Line) -> f32, l: &[Line]| l.iter().map(f).fold(f32::MAX, f32::min);
        let high = |f: &dyn Fn(&Line) -> f32, l: &[Line]| l.iter().map(f).fold(f32::MIN, f32::max);
        let spread = |f: &dyn Fn(&Line) -> f32, l: &[Line]| high(f, l) - low(f, l);
        let possible = fits(&text, [left, right]);
        para.align = if own.is_some() {
            Align::Left
        } else if vote.is_some_and(|v| possible.contains(&v)) {
            vote.unwrap()
        } else {
            possible.first().copied().unwrap_or(Align::Left)
        };
        if para.align == Align::Left && n >= 2 {
            let body = &text[..n - 1];
            let full = spread(&|l| l.x1, body) < (if n > 3 { 0.2 * size } else { 1.2 }) && spread(&|l| l.x0, &text[1..]) < 1.5;
            if full && (n >= 3 || (body[0].x1 - right).abs() < 1.0) && high(&|l| l.x1, &text[n - 1..]) < body[0].x1 + 1.0 && stretched(body) {
                para.align = Align::Justify;
            }
        }
        let start = if n > 1 { low(&|l| l.x0, &text[1..]) } else { text[0].x0 };
        match para.align {
            Align::Left | Align::Justify => {
                para.left = start - left;
                para.first = text[0].x0 - start;
                if para.first.abs() < 1.0 {
                    para.first = 0.0;
                }
                // Keep the line breaks where they are.
                let reach = high(&|l| l.x1, &text);
                let next = text.windows(2).map(|w| w[0].x1 + w[1].first_word() + 0.25 * size).fold(f32::MAX, f32::min);
                if n > 1 && para.align == Align::Left && (right > next - 0.5 || right < reach + 0.8) {
                    para.right = right - (reach + ((next - reach) / 2.0).clamp(0.4, 4.0));
                } else if n > 1 && para.align == Align::Justify {
                    para.right = right - text[0].x1;
                    para.right = if para.right.abs() < 1.5 { 0.0 } else { para.right };
                } else if n == 1 {
                    para.right = (right - reach - 0.03 * (reach - text[0].x0) - 2.0).min(0.0);
                }
            }
            Align::Center => {
                // Only as wide as needed when the middle is not the middle of the region.
                para.left = 0.0;
            }
            Align::Right => {}
        }
        if let Some((marker, look)) = own {
            let indent = text[0].x0 - left;
            para.left = if n > 1 { start - left } else { indent };
            para.first = -hanging + (indent - para.left);
            para.list = Some(self.list(marker, look, indent, hanging));
        }

        // Line height.
        let mut natural: Vec<(f32, f32)> = Vec::new();
        let sign = para.list.map(|i| self.lists[i].shown());
        for line in &text {
            let mut own = (1.0f32, 1.0f32);
            let mut last: Option<&Look> = None;
            for g in line.glyphs.iter().filter(|g| g.look.raised == 0) {
                if last != Some(&g.look) {
                    let m = self.metrics(&g.look);
                    own = (own.0.max(m.ascent * g.look.size), own.1.max(m.height * g.look.size));
                    last = Some(&g.look);
                }
            }
            if let Some(look) = sign.as_ref().filter(|_| natural.is_empty()) {
                let m = self.metrics(look);
                own = (own.0.max(m.ascent * look.size), own.1.max(m.height * look.size));
            }
            natural.push(own);
        }
        let sum = natural.iter().map(|l| l.1).sum::<f32>();
        (para.ascent, para.height) = (natural[0].0, sum / n as f32);
        if n > 1 {
            // Word puts the extra room below each line.
            let way = text[n - 1].base - text[0].base + natural[0].0 - natural[n - 1].0;
            para.line = (way / (sum - natural[n - 1].1) * 240.0).round() / 240.0;
        }
        para.top = text[0].base - para.ascent + (1.0 - para.line).max(0.0) * natural[0].1;
        para.pieces = self.pieces(&text);
        self.paragraphs += 1;
        para
    }

    fn list(&mut self, marker: Marker, look: Look, left: f32, hanging: f32) -> usize {
        let near = |l: &List| (l.left - left).abs() < 3.0;
        if let Marker::Number(value, format, open, close) = &marker {
            let found = self.lists.iter().rposition(|l| near(l) && l.last + 1 == *value && matches!(&l.marker, Marker::Number(_, f, o, c) if f == format && o == open && c == close));
            if let Some(i) = found.filter(|i| i + 12 > self.lists.len()) {
                self.lists[i].last = *value;
                return i;
            }
            self.lists.push(List { last: *value, marker, look, left, hanging });
        } else {
            if let Some(i) = self.lists.iter().position(|l| near(l) && l.marker == marker && l.look.color == look.color && l.look.size == look.size && l.look.font == look.font) {
                return i;
            }
            self.lists.push(List { last: 0, marker, look, left, hanging });
        }
        self.lists.len() - 1
    }

    /// Joins the lines of a paragraph and works out how much wider or narrower its letters are than Word's.
    fn pieces(&mut self, lines: &[Line]) -> Vec<Piece> {
        let mut parts: Vec<(String, Look)> = Vec::new();
        let mut sums: Vec<(f32, f32, usize)> = Vec::new();
        let mut add = |text: &str, look: &Look, sum: (f32, f32, usize)| match parts.last_mut() {
            Some((t, l)) if l == look => {
                t.push_str(text);
                let s = sums.last_mut().unwrap();
                *s = (s.0 + sum.0, s.1 + sum.1, s.2 + sum.2);
            }
            _ => {
                parts.push((text.into(), look.clone()));
                sums.push(sum);
            }
        };
        for (i, line) in lines.iter().enumerate() {
            let next = lines.get(i + 1);
            for (k, g) in line.glyphs.iter().enumerate() {
                let last = k + 1 == line.glyphs.len();
                if g.ch == '\u{ad}' || last && g.ch == '-' && next.is_some() {
                    let follows = next.and_then(|n| n.glyphs.first()).is_some_and(|n| n.ch.is_lowercase());
                    if last && follows && self.drops_hyphen(line, next.unwrap()) {
                        self.hyphens += 1;
                        continue;
                    }
                    add("-", &g.look, (0.0, 0.0, 0));
                    continue;
                }
                let mut sum = (0.0, 0.0, 0);
                if let Some(after) = line.glyphs.get(k + 1)
                    && !g.ch.is_whitespace()
                    && !after.ch.is_whitespace()
                    && g.look.raised == 0
                    && after.look.raised == 0
                    && let Some(own) = self.metrics.get(&(g.look.font.clone(), g.look.bold, g.look.italic)).and_then(|m| m.advance(g.ch))
                {
                    sum = (after.x0 - g.x0, own * g.look.size, 1);
                }
                let mut buffer = [0; 4];
                add(g.ch.encode_utf8(&mut buffer), &g.look, sum);
            }
            if let Some(next) = next {
                let (a, b) = (line.glyphs.last().unwrap(), &next.glyphs[0]);
                if a.ch != '-' && a.ch != '\u{ad}' && !(is_cjk(a.ch) && is_cjk(b.ch)) {
                    // The space belongs to neither look when they differ.
                    let look = Look { underline: a.look.underline && b.look.underline, shade: a.look.shade.filter(|_| a.look.shade == b.look.shade), link: if a.look.link == b.look.link { a.look.link } else { 0 }, ..a.look.clone() };
                    add(" ", &look, (0.0, 0.0, 0));
                }
            }
        }
        parts
            .into_iter()
            .zip(sums)
            .map(|((text, look), (real, own, n))| {
                let off = if n >= 3 && (real - own).abs() > 0.012 * own { ((real - own) / n as f32).clamp(-0.12 * look.size, 1.5 * look.size) } else { 0.0 };
                Piece::Text(text, look, off)
            })
            .collect()
    }

    /// Whether a hyphen at the end of a line only splits the word.
    fn drops_hyphen(&self, line: &Line, next: &Line) -> bool {
        let letters = |c: &char| c.is_alphanumeric();
        let head: String = line.text().trim_end_matches(['-', '\u{ad}']).chars().rev().take_while(letters).collect::<Vec<_>>().into_iter().rev().collect();
        let tail: String = next.text().chars().take_while(letters).collect();
        if head.is_empty() || head.chars().any(|c| c.is_ascii_digit()) {
            return false;
        }
        let known = |w: &str| self.words.contains(&w.to_lowercase());
        // Both halves being words of the document speaks for a hyphen that belongs there.
        known(&format!("{head}{tail}")) || !known(&format!("{head}-{tail}")) && !(tail.len() > 3 && known(&tail))
    }

    /// Lines between paragraphs become borders where they fit, else drawings.
    fn rules(&mut self, blocks: &mut [Block], rules: Vec<Rule>, area: &Area) {
        for rule in rules {
            if rule.width == 0.0 {
                continue;
            }
            let above = blocks.iter_mut().filter_map(|b| if let Block::Para(p) = b { Some(p) } else { None }).filter(|p| p.bottom() <= rule.at + 3.0).max_by(|a, b| a.bottom().total_cmp(&b.bottom()));
            let wide = rule.horizontal && (rule.from - area[0]).abs() < 4.0 && (rule.to - area[2]).abs() < 5.0;
            if let Some(para) = above.filter(|p| wide && p.border.is_none() && p.list.is_none()) {
                let gap = rule.at - rule.width / 2.0 - para.bottom();
                if gap < 30.0 && para.left.abs() < 1.5 && para.right.abs() < 8.0 && para.first == 0.0 {
                    para.right = 0.0;
                    para.border = Some((rule, gap.max(0.0)));
                    continue;
                }
            }
            self.floats.push(Float::Box { area: rule.area(), fill: Some(rule.color), line: None, behind: true });
        }
    }
}

fn r_len(level: &Level) -> usize {
    level.parts.iter().map(|p| p.glyphs.len()).sum()
}

fn joined(level: &Level) -> Line {
    let mut glyphs = Vec::new();
    for part in &level.parts {
        if let Some(last) = glyphs.last().cloned() {
            let last: super::page::Glyph = last;
            glyphs.push(super::page::Glyph { ch: ' ', x0: last.x1, x1: part.x0, ..last });
        }
        glyphs.extend(part.glyphs.iter().cloned());
    }
    Line::new(glyphs).unwrap_or_else(|| level.parts[0].clone())
}

/// Do the spaces of these lines differ in width, as they do in justified text?
fn stretched(lines: &[Line]) -> bool {
    let mut widths = Vec::new();
    for line in lines {
        let spaces: Vec<f32> = line.glyphs.windows(3).filter(|w| w[1].ch == ' ').map(|w| w[2].x0 - w[0].x1).collect();
        if !spaces.is_empty() {
            widths.push(spaces.iter().sum::<f32>() / spaces.len() as f32 / line.size);
        }
    }
    widths.is_empty() || widths.len() < 3 || widths.iter().copied().fold(f32::MIN, f32::max) - widths.iter().copied().fold(f32::MAX, f32::min) > 0.012
}

/// Ways these lines could be aligned inside an area, the likeliest first.
fn fits(lines: &[Line], [left, right]: [f32; 2]) -> Vec<Align> {
    let mut out = Vec::new();
    if lines.is_empty() {
        return out;
    }
    let all = |f: &dyn Fn(&Line) -> bool| lines.iter().all(f);
    let least = 0.05 * (right - left);
    let from = lines.iter().map(|l| l.x0).fold(f32::MAX, f32::min);
    let centered = all(&|l| ((l.x0 - left) - (right - l.x1)).abs() < 3.0) && from - left > least.max(3.0);
    // Several centred lines have different starts.
    let same_start = lines.len() > 1 && lines.windows(2).all(|w| (w[0].x0 - w[1].x0).abs() < 1.0);
    if centered && !same_start {
        out.push(Align::Center);
    }
    if all(&|l| (l.x1 - right).abs() < 2.5) && from - left > (0.25 * (right - left)).max(4.0) {
        out.push(Align::Right);
    }
    if all(&|l| l.x0 - left < 2.5) || out.is_empty() {
        out.push(Align::Left);
    }
    out
}

fn extent_y(items: &Items) -> Option<(f32, f32)> {
    let lines = items.lines.iter().map(|l| (l.base - 0.93 * l.size, l.base + 0.26 * l.size));
    lines.chain(items.pictures.iter().map(|p| (p.area[1], p.area[3]))).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

impl Para {
    pub fn total(&self) -> f32 {
        self.exact.unwrap_or(self.line * self.height) * self.lines as f32 + self.border.as_ref().map(|(r, gap)| r.width + gap).unwrap_or(0.0)
    }

    pub fn bottom(&self) -> f32 {
        self.top + self.line * self.height * self.lines as f32
    }

    /// An empty paragraph of a given height.
    pub fn spacer(height: f32) -> Para {
        Para { exact: Some(height.max(1.0)), lines: 1, size: 1.0, line: 1.0, height: 1.0, ..Default::default() }
    }
}

impl Table {
    pub fn total(&self) -> f32 {
        self.bottom - self.top
    }
}

impl Block {
    pub fn top(&self) -> f32 {
        match self {
            Block::Para(p) => p.top,
            Block::Table(t) => t.top,
        }
    }
}

/// Sets the space between blocks so that each lands where it is on the page. Returns nothing; the last block ends
/// wherever its own height puts it.
pub fn space_out(blocks: &mut Vec<Block>, start: f32) {
    let mut out: Vec<Block> = Vec::new();
    let mut y = start;
    for mut block in std::mem::take(blocks) {
        let gap = block.top() - y;
        match &mut block {
            Block::Para(p) => {
                if gap >= 0.0 {
                    p.before = gap;
                } else if p.lines == 1 && !matches!(p.pieces.first(), Some(Piece::Picture(_))) {
                    // Closer than the font would like: take it from the line itself.
                    p.line = (1.0 + gap / p.height).clamp(0.75, 1.0);
                }
                y += p.before + p.total();
            }
            Block::Table(t) => {
                match out.last_mut() {
                    Some(Block::Para(p)) if gap > 0.0 => p.after = gap,
                    Some(Block::Para(_)) => {}
                    Some(Block::Table(_)) => out.push(Block::Para(Para::spacer(gap))),
                    None if gap > 1.0 => out.push(Block::Para(Para::spacer(gap))),
                    None => {}
                }
                y += gap.max(0.0) + t.total();
            }
        }
        out.push(block);
    }
    *blocks = out;
}

/// Where a page of several columns can be cut: parts from top to bottom, each with its columns.
pub fn columns(items: &Items, area: &Area) -> Vec<Vec<Area>> {
    let whole = vec![vec![*area]];
    let width = area[2] - area[0];
    // Boxes and pictures count as a whole.
    let mut units: Vec<(Area, bool)> = items.lines.iter().map(|l| (l.area(), true)).collect();
    units.extend(items.pictures.iter().filter(|p| !p.behind).map(|p| (p.area, false)));
    units.extend(items.fills.iter().map(|f| (f.area, false)).filter(|(a, _)| a[3] - a[1] < 0.8 * (area[3] - area[1])));
    units.extend(items.rules.iter().map(|r| (r.area(), false)));
    if units.iter().filter(|u| u.1).count() < 12 {
        return whole;
    }
    units.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]));
    let mut out: Vec<Vec<Area>> = Vec::new();
    let mut top = area[1];
    let mut i = 0;
    let mut found = false;
    while i < units.len() {
        // The longest stretch from here that some gutter divides.
        let mut best: (usize, Vec<Area>) = (i, Vec::new());
        let mut x = area[0] + 0.15 * width;
        while x < area[2] - 0.15 * width {
            let mut end = i;
            while end < units.len() && !(units[end].0[0] < x + 3.0 && units[end].0[2] > x - 3.0) {
                end += 1;
            }
            // Do not cut through what stands beside the thing that crosses.
            while end > i && end < units.len() && units[end - 1].0[3] > units[end].0[1] + 3.0 {
                end -= 1;
            }
            if end - i >= 8 && end - i > best.0 - i {
                let part = &units[i..end];
                let between = gaps(part.iter().map(|u| (u.0[0], u.0[2])).collect(), 9.0);
                let y = part.iter().map(|u| u.0).reduce(|a, b| union(&a, &b)).unwrap();
                let mut edges = vec![y[0]];
                edges.extend(between.iter().flat_map(|g| [g.0, g.1]));
                edges.push(y[2]);
                let cols: Vec<Area> = edges.chunks(2).map(|c| [c[0], y[1], c[1], y[3]]).collect();
                let prose = |c: &Area| {
                    let mut widths: Vec<f32> = part.iter().filter(|u| u.1 && u.0[0] > c[0] - 1.0 && u.0[2] < c[2] + 1.0).map(|u| u.0[2] - u.0[0]).collect();
                    widths.sort_by(f32::total_cmp);
                    widths.len() >= 4 && widths[widths.len() / 2] > 0.62 * (c[2] - c[0]) && c[2] - c[0] > 0.18 * width
                };
                if (2..=4).contains(&cols.len()) && cols.iter().all(prose) && y[3] - y[1] > 60.0 {
                    best = (end, cols);
                }
            }
            x += 2.0;
        }
        if best.1.is_empty() {
            i += 1;
            continue;
        }
        found = true;
        let from = best.1[0][1];
        if units.iter().any(|u| u.0[1] >= top - 1.0 && u.0[1] < from - 1.0) {
            out.push(vec![[area[0], top, area[2], from]]);
        }
        top = best.1[0][3];
        out.push(best.1);
        i = best.0;
    }
    if !found {
        return whole;
    }
    if units.iter().any(|u| u.0[1] >= top - 1.0) {
        out.push(vec![[area[0], top, area[2], area[3]]]);
    }
    out
}
