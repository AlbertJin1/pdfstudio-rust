//! Find and replace in the text of the document, existing and new.

use egui::{Color32, CornerRadius, Key, Painter, Pos2, Rect, RichText, Ui, vec2};

use super::{Editor, Target, line};
use crate::pdf::blocks;
use crate::pdf::edit::{PageObjects, TextChange};
use crate::ui::app::{App, ToastKind};
use crate::ui::icons::Icon;
use crate::ui::theme::{self, pal};
use crate::ui::widgets::{self, Kind};

#[derive(Clone)]
struct Match {
    /// Page by its lasting id.
    uid: u64,
    target: Target,
    range: std::ops::Range<usize>,
    rects: Vec<[f32; 4]>,
}

#[derive(Default)]
pub struct Find {
    query: String,
    with: String,
    case: bool,
    replacing: bool,
    matches: Vec<Match>,
    current: usize,
    epoch: Option<u64>,
    /// Page content arrived since the last search.
    pub stale: bool,
    focus: bool,
    /// The search text changed: go to the first match from the page in view on.
    jump: bool,
}

/// Character ranges of `query` in `text`.
fn occurrences(text: &str, query: &str, case: bool) -> Vec<std::ops::Range<usize>> {
    // Folding one character at a time keeps positions aligned with the original text.
    let fold = |c: char| if case { c } else { c.to_lowercase().next().unwrap_or(c) };
    let text: Vec<char> = text.chars().map(fold).map(|c| if c == '\n' { ' ' } else { c }).collect();
    let query: Vec<char> = query.chars().map(fold).collect();
    let mut out = Vec::new();
    let mut at = 0;
    while !query.is_empty() && at + query.len() <= text.len() {
        if text[at..at + query.len()] == query[..] {
            out.push(at..at + query.len());
            at += query.len();
        } else {
            at += 1;
        }
    }
    out
}

impl Editor {
    pub(super) fn open_find(&mut self, _ctx: &egui::Context) {
        self.finish_editing();
        let find = self.find.get_or_insert_with(Find::default);
        find.focus = true;
        find.epoch = None;
    }

    fn search(&mut self) {
        let Some(mut find) = self.find.take() else { return };
        if find.epoch != Some(self.epoch) || find.stale {
            find.matches.clear();
            for page in &self.pages {
                let empty = PageObjects::default();
                let objects = page.objects.as_deref().unwrap_or(&empty);
                let mut found = Vec::new();
                for object in &objects.objects {
                    let (Some(block), false) = (object.text(), page.edit(object.index).is_some_and(|e| e.deleted)) else { continue };
                    let change = page.text_of(object.index).unwrap_or_else(|| block.change());
                    let moved = page.edit(object.index).map(|e| [e.dx, e.dy]).unwrap_or_default();
                    for range in occurrences(&change.rich.text, &find.query, find.case) {
                        let mut rects = blocks::range_rects(objects, block, &change, range.clone());
                        rects.iter_mut().for_each(|r| {
                            r[0] += moved[0];
                            r[1] += moved[1];
                        });
                        found.push(Match { uid: page.uid, target: Target::Object(object.index), range, rects });
                    }
                }
                for item in page.items.iter().filter(|i| i.kind.has_text()) {
                    let block = item.block();
                    for range in occurrences(&item.text, &find.query, find.case) {
                        let rects = blocks::range_rects(&empty, &block, &block.change(), range.clone());
                        found.push(Match { uid: page.uid, target: Target::Item(item.id), range, rects });
                    }
                }
                let top = |m: &Match| m.rects.first().map(|r| (r[1], r[0])).unwrap_or_default();
                found.sort_by(|a, b| top(a).0.total_cmp(&top(b).0).then(top(a).1.total_cmp(&top(b).1)));
                find.matches.extend(found);
            }
            find.current = find.current.min(find.matches.len().saturating_sub(1));
            find.epoch = Some(self.epoch);
            find.stale = false;
        }
        self.find = Some(find);
    }

    pub(super) fn paint_matches(&self, painter: &Painter, page: usize, origin: Pos2, scale: f32) {
        let Some(find) = &self.find else { return };
        for (i, m) in find.matches.iter().enumerate().filter(|(_, m)| m.uid == self.pages[page].uid) {
            let current = i == find.current;
            let ink = if current { Color32::from_rgb(0xff, 0x8a, 0x1f) } else { Color32::from_rgb(0xff, 0xd8, 0x3d) };
            for area in &m.rects {
                let r = area;
                let r = Rect::from_min_size(origin + vec2(r[0], r[1]) * scale, vec2(r[2], r[3]) * scale);
                self.mark(painter, *area, r, ink, 0.7);
                if current {
                    painter.rect_stroke(r, CornerRadius::same(2), line(ink, 1.6), egui::StrokeKind::Outside);
                }
            }
        }
    }

    fn show_match(&mut self) {
        let Some(find) = &self.find else { return };
        let Some(found) = find.matches.get(find.current) else { return };
        let (Some(page), Some(r)) = (self.pages.iter().position(|p| p.uid == found.uid), found.rects.first()) else { return };
        let seen = self.view.visible(page).is_some_and(|v| r[1] >= v[1] + 30.0 && r[1] + r[3] <= v[1] + v[3] - 10.0);
        if !seen || page != self.viewed {
            self.view.scroll_to = Some((page, Some(r[1])));
        }
    }

    fn replace(&mut self, all: bool) -> usize {
        let Some(find) = &self.find else { return 0 };
        let chosen: Vec<Match> = if all { find.matches.clone() } else { find.matches.get(find.current).cloned().into_iter().collect() };
        let with = find.with.clone();
        if chosen.is_empty() {
            return 0;
        }
        let before = self.snapshot();
        // Back to front, so earlier positions in the same text stay valid.
        for m in chosen.iter().rev() {
            let Some(page) = self.pages.iter_mut().find(|p| p.uid == m.uid) else { continue };
            let swap = |text: &str| -> String {
                let chars: Vec<char> = text.chars().collect();
                chars[..m.range.start].iter().copied().chain(with.chars()).chain(chars[m.range.end..].iter().copied()).collect()
            };
            match m.target {
                Target::Item(id) => {
                    if let Some(item) = page.items.iter_mut().find(|i| i.id == id) {
                        item.text = swap(&item.text);
                        item.fit_text();
                    }
                }
                Target::Object(index) => {
                    let Some(TextChange { mut rich, align, leading, width }) = page.text_of(index) else { continue };
                    let style = rich.style_at(m.range.start);
                    rich.retype(&swap(&rich.text), style);
                    let edit = page.edit_mut(index);
                    if rich.plain().trim().is_empty() {
                        edit.deleted = true;
                    } else {
                        edit.text = Some(TextChange { rich, align, leading, width });
                    }
                }
            }
        }
        self.commit(before);
        chosen.len()
    }

    pub(super) fn find_bar(&mut self, ui: &mut Ui, app: &mut App) {
        // The whole document is read once the search is open.
        for page in 0..self.pages.len() {
            self.want_objects(page);
        }
        self.search();
        if let Some(find) = self.find.as_mut().filter(|f| f.jump && !f.matches.is_empty()) {
            find.jump = false;
            let ahead: Vec<u64> = self.pages[self.viewed.min(self.pages.len() - 1)..].iter().map(|p| p.uid).collect();
            find.current = find.matches.iter().position(|m| ahead.contains(&m.uid)).unwrap_or(0);
            self.show_match();
        }
        let read = self.pages.iter().all(|p| p.objects.is_some());
        let Some(find) = &mut self.find else { return };
        let (mut step, mut close, mut swap) = (0i32, false, None);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if widgets::icon_button_sized(ui, if find.replacing { Icon::ChevronDown } else { Icon::ChevronRight }, "Replace", true, false, 24.0).clicked() {
                    find.replacing = !find.replacing;
                }
                let field = widgets::text_input(ui, &mut find.query, "Find in document", 190.0);
                if std::mem::take(&mut find.focus) {
                    field.request_focus();
                }
                if field.changed() {
                    find.epoch = None;
                    find.jump = true;
                    ui.ctx().request_repaint();
                }
                if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    step = if ui.input(|i| i.modifiers.shift) { -1 } else { 1 };
                    find.focus = true;
                }
                let count = match (find.query.is_empty(), find.matches.len()) {
                    (true, _) => String::new(),
                    (_, 0) if !read => "Searching".into(),
                    (_, 0) => "No results".into(),
                    (_, n) => format!("{} of {n}", find.current + 1),
                };
                ui.add_sized([66.0, 20.0], egui::Label::new(RichText::new(count).size(11.5).color(pal().weak)));
                let some = !find.matches.is_empty();
                if widgets::icon_button_sized(ui, Icon::ChevronLeft, "Previous (Shift+Enter)", some, false, 26.0).clicked() {
                    step = -1;
                }
                if widgets::icon_button_sized(ui, Icon::ChevronRight, "Next (Enter)", some, false, 26.0).clicked() {
                    step = 1;
                }
                if ui.toggle_value(&mut find.case, RichText::new("Aa").font(theme::bold(12.0))).on_hover_text("Match upper and lower case").changed() {
                    find.epoch = None;
                }
                if widgets::icon_button_sized(ui, Icon::Close, "Close (Esc)", true, false, 26.0).clicked() {
                    close = true;
                }
            });
            if find.replacing {
                ui.horizontal(|ui| {
                    ui.add_space(32.0);
                    widgets::text_input(ui, &mut find.with, "Replace with", 190.0);
                    let some = !find.matches.is_empty();
                    if widgets::button_ex(ui, None, "Replace", Kind::Secondary, some).clicked() {
                        swap = Some(false);
                    }
                    if widgets::button_ex(ui, None, "All", Kind::Secondary, some && read).clicked() {
                        swap = Some(true);
                    }
                });
            }
        });
        let n = find.matches.len() as i32;
        if step != 0 && n > 0 {
            find.current = (find.current as i32 + step).rem_euclid(n) as usize;
            self.show_match();
        }
        if close {
            self.find = None;
        } else if let Some(all) = swap {
            let done = self.replace(all);
            if all {
                app.notify(format!("Replaced {done} time{}.", if done == 1 { "" } else { "s" }), ToastKind::Success);
            } else {
                self.search();
                self.show_match();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::occurrences;

    #[test]
    fn finds_across_lines_and_case() {
        assert_eq!(occurrences("Store report\nreport", "REPORT", false), vec![6..12, 13..19]);
        assert_eq!(occurrences("Store report", "store Report", true), vec![]);
        assert_eq!(occurrences("one\ntwo", "one two", false), vec![0..7]);
        assert!(occurrences("text", "", false).is_empty());
    }
}
