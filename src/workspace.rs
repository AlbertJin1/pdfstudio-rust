//! Page workspace model: imported sources, the ordered page list, selection and undo/redo.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Result, anyhow};
use pdfium_render::prelude::*;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq)]
pub enum SourceKind {
    Pdf,
    Image { width: u32, height: u32, jpeg: bool },
}

#[derive(Clone, Debug)]
pub struct Source {
    pub id: u64,
    pub name: String,
    pub path: Option<PathBuf>,
    pub bytes: Arc<Vec<u8>>,
    pub password: Option<String>,
    pub kind: SourceKind,
    pub page_count: usize,
    /// Page sizes in points, after the source page's own /Rotate.
    pub sizes: Vec<(f32, f32)>,
    /// Original /Rotate of each page in degrees.
    pub rotations: Vec<i32>,
    pub added_at: i64,
    /// Set when the PDF was produced from a Word document on import.
    pub converted_from: Option<String>,
}

impl Source {
    pub fn size_bytes(&self) -> u64 {
        self.bytes.len() as u64
    }
    pub fn type_label(&self) -> &'static str {
        match (&self.kind, &self.converted_from) {
            (SourceKind::Pdf, Some(_)) => "Word → PDF",
            (SourceKind::Pdf, None) => "PDF",
            (SourceKind::Image { .. }, _) => "Image",
        }
    }
}

/// An overlay added from the page workspace (positions are percentages of the page from the top-left).
#[derive(Clone, Debug, PartialEq)]
pub enum PageOverlay {
    Text { text: String, x: f32, y: f32, size: f32, color: [u8; 3] },
    Rect { x: f32, y: f32, w: f32, h: f32, color: [u8; 3] },
}

#[derive(Clone, Debug, PartialEq)]
pub enum PageContent {
    Source { source_id: u64, index: usize },
    Blank { width: f32, height: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: u64,
    pub content: PageContent,
    /// Extra clockwise rotation applied in the workspace (0, 90, 180, 270).
    pub rotation: i32,
    pub overlays: Vec<PageOverlay>,
    pub label: String,
}

impl Page {
    pub fn source_id(&self) -> Option<u64> {
        match self.content {
            PageContent::Source { source_id, .. } => Some(source_id),
            PageContent::Blank { .. } => None,
        }
    }
}

/// Probes a file and returns the source and its pages.
pub fn import_bytes(name: &str, path: Option<PathBuf>, bytes: Vec<u8>, password: Option<String>) -> Result<(Source, Vec<Page>)> {
    let ext = crate::util::extension(name);
    let is_pdf = ext == "pdf" || bytes.starts_with(b"%PDF");
    let id = next_id();
    let stem = crate::util::file_stem(name);
    if is_pdf {
        let doc = crate::engine::load(&bytes, password.as_deref())?;
        let count = doc.pages().len() as usize;
        if count == 0 {
            return Err(anyhow!("{name} has no pages."));
        }
        let mut sizes = Vec::with_capacity(count);
        let mut rotations = Vec::with_capacity(count);
        for page in doc.pages().iter() {
            let rotation = match page.rotation() {
                Ok(PdfPageRenderRotation::Degrees90) => 90,
                Ok(PdfPageRenderRotation::Degrees180) => 180,
                Ok(PdfPageRenderRotation::Degrees270) => 270,
                _ => 0,
            };
            // pdfium reports the displayed (rotation-aware) width/height.
            sizes.push((page.width().value, page.height().value));
            rotations.push(rotation);
        }
        drop(doc);
        let source = Source {
            id,
            name: name.to_string(),
            path,
            bytes: Arc::new(bytes),
            password,
            kind: SourceKind::Pdf,
            page_count: count,
            sizes,
            rotations,
            added_at: crate::util::now_millis(),
            converted_from: None,
        };
        let pages = (0..count)
            .map(|index| Page {
                id: next_id(),
                content: PageContent::Source { source_id: id, index },
                rotation: 0,
                overlays: Vec::new(),
                label: if count == 1 { stem.clone() } else { format!("{stem} · p{}", index + 1) },
            })
            .collect();
        Ok((source, pages))
    } else {
        let format = image::guess_format(&bytes).map_err(|_| anyhow!("{name} is not a supported image or PDF."))?;
        let decoded = image::load_from_memory(&bytes).map_err(|e| anyhow!("{name} could not be decoded: {e}"))?;
        let (w, h) = (decoded.width(), decoded.height());
        let (pw, ph) = image_page_size(w, h);
        let source = Source {
            id,
            name: name.to_string(),
            path,
            bytes: Arc::new(bytes),
            password: None,
            kind: SourceKind::Image { width: w, height: h, jpeg: format == image::ImageFormat::Jpeg },
            page_count: 1,
            sizes: vec![(pw, ph)],
            rotations: vec![0],
            added_at: crate::util::now_millis(),
            converted_from: None,
        };
        let page = Page { id: next_id(), content: PageContent::Source { source_id: id, index: 0 }, rotation: 0, overlays: Vec::new(), label: stem };
        Ok((source, vec![page]))
    }
}

/// Image pages are laid out at 96 DPI, scaled down so the longest side never exceeds 22 inches.
pub fn image_page_size(w: u32, h: u32) -> (f32, f32) {
    let mut pw = w as f32 * 0.75;
    let mut ph = h as f32 * 0.75;
    let max_side = 1584.0;
    let longest = pw.max(ph);
    if longest > max_side {
        let k = max_side / longest;
        pw *= k;
        ph *= k;
    }
    (pw.max(36.0), ph.max(36.0))
}

pub struct Workspace {
    pub sources: Vec<Source>,
    pub pages: Vec<Page>,
    pub selected: Vec<u64>,
    pub active: Option<u64>,
    pub search: String,
    undo: Vec<Vec<Page>>,
    redo: Vec<Vec<Page>>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self { sources: Vec::new(), pages: Vec::new(), selected: Vec::new(), active: None, search: String::new(), undo: Vec::new(), redo: Vec::new() }
    }
}

impl Workspace {
    pub fn source(&self, id: u64) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }

    pub fn undo_steps(&self) -> usize {
        self.undo.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Records the current page list on the undo stack before a change.
    pub fn checkpoint(&mut self) {
        self.undo.push(self.pages.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.pages, previous));
            self.fix_selection();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.pages, next));
            self.fix_selection();
            true
        } else {
            false
        }
    }

    fn fix_selection(&mut self) {
        let ids: std::collections::HashSet<u64> = self.pages.iter().map(|p| p.id).collect();
        self.selected.retain(|id| ids.contains(id));
        if self.active.map(|a| !ids.contains(&a)).unwrap_or(true) {
            self.active = self.selected.first().copied().or_else(|| self.pages.first().map(|p| p.id));
        }
    }

    pub fn add(&mut self, source: Source, pages: Vec<Page>) {
        self.checkpoint();
        let first = pages.first().map(|p| p.id);
        self.sources.push(source);
        self.pages.extend(pages);
        if self.active.is_none() {
            self.active = first;
            self.selected = first.into_iter().collect();
        }
    }

    pub fn page_size(&self, page: &Page) -> (f32, f32) {
        let (w, h) = match &page.content {
            PageContent::Source { source_id, index } => self.source(*source_id).and_then(|s| s.sizes.get(*index).copied()).unwrap_or((612.0, 792.0)),
            PageContent::Blank { width, height } => (*width, *height),
        };
        if page.rotation % 180 != 0 { (h, w) } else { (w, h) }
    }

    pub fn active_page(&self) -> Option<&Page> {
        self.active.and_then(|id| self.pages.iter().find(|p| p.id == id))
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.pages.iter().position(|p| p.id == id)
    }

    pub fn selected_pages(&self) -> Vec<Page> {
        self.pages.iter().filter(|p| self.selected.contains(&p.id)).cloned().collect()
    }

    pub fn select_click(&mut self, id: u64, ctrl: bool, shift: bool) {
        if shift {
            if let (Some(anchor), Some(target)) = (self.active.and_then(|a| self.index_of(a)), self.index_of(id)) {
                let (a, b) = if anchor <= target { (anchor, target) } else { (target, anchor) };
                let range: Vec<u64> = self.pages[a..=b].iter().map(|p| p.id).collect();
                if ctrl {
                    for r in range {
                        if !self.selected.contains(&r) {
                            self.selected.push(r);
                        }
                    }
                } else {
                    self.selected = range;
                }
                return;
            }
        }
        if ctrl {
            if let Some(pos) = self.selected.iter().position(|s| *s == id) {
                self.selected.remove(pos);
            } else {
                self.selected.push(id);
            }
        } else {
            self.selected = vec![id];
        }
        self.active = Some(id);
    }

    pub fn select_all(&mut self) {
        self.selected = self.pages.iter().map(|p| p.id).collect();
    }

    fn target_ids(&self) -> Vec<u64> {
        if self.selected.is_empty() { self.active.into_iter().collect() } else { self.selected.clone() }
    }

    pub fn rotate_selected(&mut self, degrees: i32) -> usize {
        let ids = self.target_ids();
        if ids.is_empty() {
            return 0;
        }
        self.checkpoint();
        for page in self.pages.iter_mut().filter(|p| ids.contains(&p.id)) {
            page.rotation = (page.rotation + degrees).rem_euclid(360);
        }
        ids.len()
    }

    pub fn delete_selected(&mut self) -> usize {
        let ids = self.target_ids();
        if ids.is_empty() {
            return 0;
        }
        self.checkpoint();
        let first_index = ids.iter().filter_map(|id| self.index_of(*id)).min().unwrap_or(0);
        self.pages.retain(|p| !ids.contains(&p.id));
        self.selected.clear();
        let next = self.pages.get(first_index.min(self.pages.len().saturating_sub(1))).map(|p| p.id);
        self.active = next;
        self.selected = next.into_iter().collect();
        ids.len()
    }

    pub fn duplicate_selected(&mut self) -> usize {
        let ids = self.target_ids();
        if ids.is_empty() {
            return 0;
        }
        self.checkpoint();
        let mut out = Vec::with_capacity(self.pages.len() + ids.len());
        let mut new_ids = Vec::new();
        for page in &self.pages {
            out.push(page.clone());
            if ids.contains(&page.id) {
                let mut copy = page.clone();
                copy.id = next_id();
                copy.label = format!("{} (copy)", page.label);
                new_ids.push(copy.id);
                out.push(copy);
            }
        }
        self.pages = out;
        self.selected = new_ids;
        self.active = self.selected.first().copied();
        ids.len()
    }

    pub fn add_blank_page(&mut self) {
        let (w, h) = self.active_page().map(|p| self.page_size(p)).unwrap_or((595.28, 841.89));
        self.checkpoint();
        let page = Page { id: next_id(), content: PageContent::Blank { width: w, height: h }, rotation: 0, overlays: Vec::new(), label: "Blank page".into() };
        let at = self.active.and_then(|a| self.index_of(a)).map(|i| i + 1).unwrap_or(self.pages.len());
        let id = page.id;
        self.pages.insert(at, page);
        self.active = Some(id);
        self.selected = vec![id];
    }

    /// Moves the selected pages one step towards the start (`-1`) or the end (`1`), keeping their order.
    pub fn nudge_selected(&mut self, delta: i32) -> bool {
        let ids = self.target_ids();
        let mut next: Vec<u64> = self.pages.iter().map(|p| p.id).collect();
        let before = next.clone();
        if delta < 0 {
            for i in 1..next.len() {
                if ids.contains(&next[i]) && !ids.contains(&next[i - 1]) {
                    next.swap(i - 1, i);
                }
            }
        } else {
            for i in (0..next.len().saturating_sub(1)).rev() {
                if ids.contains(&next[i]) && !ids.contains(&next[i + 1]) {
                    next.swap(i, i + 1);
                }
            }
        }
        if next == before {
            return false;
        }
        self.checkpoint();
        self.pages.sort_by_key(|p| next.iter().position(|id| *id == p.id));
        true
    }

    pub fn reverse(&mut self) {
        if self.pages.len() < 2 {
            return;
        }
        self.checkpoint();
        self.pages.reverse();
    }

    /// Moves the given pages so they sit before the page at `to_index` (in the original list).
    pub fn move_pages(&mut self, ids: &[u64], to_index: usize) {
        if ids.is_empty() {
            return;
        }
        let mut pages = self.pages.clone();
        let insert_before = pages.get(to_index).map(|p| p.id);
        let moving: Vec<Page> = pages.iter().filter(|p| ids.contains(&p.id)).cloned().collect();
        pages.retain(|p| !ids.contains(&p.id));
        let mut at = match insert_before {
            Some(target) if ids.contains(&target) => {
                // Dropped onto one of the moving pages: keep the block where its first page was.
                let first = self.pages.iter().position(|p| ids.contains(&p.id)).unwrap_or(0);
                first.min(pages.len())
            }
            Some(target) => pages.iter().position(|p| p.id == target).unwrap_or(pages.len()),
            None => pages.len(),
        };
        for page in moving {
            pages.insert(at.min(pages.len()), page);
            at += 1;
        }
        if pages.iter().map(|p| p.id).eq(self.pages.iter().map(|p| p.id)) {
            return;
        }
        self.checkpoint();
        self.pages = pages;
    }

    pub fn add_overlay_to_selected(&mut self, overlay: PageOverlay) -> usize {
        let ids = self.target_ids();
        if ids.is_empty() {
            return 0;
        }
        self.checkpoint();
        for page in self.pages.iter_mut().filter(|p| ids.contains(&p.id)) {
            page.overlays.push(overlay.clone());
        }
        ids.len()
    }

    pub fn remove_source(&mut self, source_id: u64) {
        self.checkpoint();
        self.pages.retain(|p| p.source_id() != Some(source_id));
        self.sources.retain(|s| s.id != source_id);
        self.fix_selection();
    }

    pub fn clear(&mut self) {
        *self = Workspace::default();
    }

    pub fn filtered_ids(&self) -> Vec<u64> {
        let q = self.search.trim().to_lowercase();
        self.pages
            .iter()
            .enumerate()
            .filter(|(i, p)| q.is_empty() || p.label.to_lowercase().contains(&q) || (i + 1).to_string() == q || self.source_name(p).to_lowercase().contains(&q))
            .map(|(_, p)| p.id)
            .collect()
    }

    pub fn source_name(&self, page: &Page) -> String {
        page.source_id().and_then(|id| self.source(id)).map(|s| s.name.clone()).unwrap_or_else(|| "Blank page".into())
    }

    pub fn document_title(&self) -> String {
        if self.sources.len() == 1 { crate::util::file_stem(&self.sources[0].name) } else { String::new() }
    }

    pub fn single_source_path(&self) -> Option<PathBuf> {
        if self.sources.len() == 1 { self.sources[0].path.clone() } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: u64) -> Page {
        Page { id, content: PageContent::Blank { width: 100.0, height: 200.0 }, rotation: 0, overlays: vec![], label: id.to_string() }
    }

    #[test]
    fn undo_redo_and_moves() {
        let mut ws = Workspace::default();
        ws.pages = vec![page(1), page(2), page(3), page(4)];
        ws.move_pages(&[4], 0);
        assert_eq!(ws.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![4, 1, 2, 3]);
        ws.undo();
        assert_eq!(ws.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
        ws.redo();
        assert_eq!(ws.pages[0].id, 4);
        ws.selected = vec![1];
        ws.rotate_selected(90);
        assert_eq!(ws.pages[1].rotation, 90);
        assert_eq!(ws.page_size(&ws.pages[1]), (200.0, 100.0));
        ws.move_pages(&[1, 2], 4);
        assert_eq!(ws.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![4, 3, 1, 2]);
    }

    #[test]
    fn nudging_moves_selection_and_stops_at_the_edges() {
        let mut ws = Workspace::default();
        for _ in 0..4 {
            ws.add_blank_page();
        }
        let ids: Vec<u64> = ws.pages.iter().map(|p| p.id).collect();
        ws.selected = vec![ids[1], ids[2]];
        assert!(ws.nudge_selected(-1));
        assert_eq!(ws.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![ids[1], ids[2], ids[0], ids[3]]);
        assert!(!ws.nudge_selected(-1), "already at the start");
        assert!(ws.nudge_selected(1));
        assert_eq!(ws.pages.iter().map(|p| p.id).collect::<Vec<_>>(), ids);
    }

}
