//! The scrolling pages: drawing, selecting, moving, resizing and creating things.

use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use egui::emath::GuiRounding as _;

use super::{Clip, Drag, Editor, Fit, Ghost, MAX_ZOOM, MIN_ZOOM, PT_TO_PX, PageData, Target, Tool, anim, line, rgb, splat, text, union};
use crate::pdf::edit::{EmbeddedImage, ExistingKind, Item, ItemKind, PageObjects, Placement, TextBlock, TextChange};
use crate::ui::app::App;
use crate::ui::icons::Icon;
use crate::ui::theme::{self, pal};
use crate::ui::widgets::{self, Kind};

const GAP: f32 = 26.0;
const SIDE: f32 = 48.0;

/// Edited text that stays on screen until the page has been drawn with it.
pub struct Trail {
    pub uid: u64,
    pub until: u64,
    pub block: TextBlock,
    pub change: TextChange,
    pub objects: Arc<PageObjects>,
    pub moved: [f32; 2],
}

struct Anchor {
    page: usize,
    point: [f32; 2],
    screen: Vec2,
}

#[derive(Default)]
pub struct View {
    /// Page to go to, and the height on it to bring to the middle (the top of the page otherwise).
    pub scroll_to: Option<(usize, Option<f32>)>,
    pub trail: Option<Trail>,
    offset: Vec2,
    /// Scroll position to go to in the next frame.
    jump: Option<Vec2>,
    /// Vertical position the view is gliding to.
    glide: Option<f32>,
    /// Page point that stays put while the zoom changes.
    anchor: Option<Anchor>,
    window: Option<Rect>,
    /// Screen position of every page in the last frame, and the scale they had.
    origins: Vec<Pos2>,
    scale: f32,
    menu_at: [f32; 2],
}

impl View {
    /// Visible part of a page in page points.
    pub fn visible(&self, page: usize) -> Option<[f32; 4]> {
        let (origin, window) = (self.origins.get(page)?, self.window?);
        let min = (window.min - *origin) / self.scale;
        Some([min.x.max(0.0), min.y.max(0.0), window.width() / self.scale, window.height() / self.scale])
    }

    pub fn zoom_from(&mut self, _old: f32, _new: f32, around: Option<Pos2>) {
        let Some(window) = self.window.filter(|_| self.scale > 0.0 && !self.origins.is_empty()) else { return };
        let at = around.unwrap_or(window.center());
        let page = self.origins.iter().rposition(|o| o.y <= at.y).unwrap_or(0);
        let point = (at - self.origins[page]) / self.scale;
        self.anchor = Some(Anchor { page, point: [point.x, point.y], screen: at - window.min });
        self.glide = None;
    }

    pub fn trail_until(&mut self, uid: u64, version: u64) {
        if let Some(trail) = self.trail.as_mut().filter(|t| t.uid == uid) {
            trail.until = version;
        }
    }
}

fn to_screen(origin: Pos2, scale: f32, r: [f32; 4]) -> Rect {
    Rect::from_min_size(origin + vec2(r[0], r[1]) * scale, vec2(r[2], r[3]) * scale)
}

fn inside(r: [f32; 4], pt: [f32; 2], slack: f32) -> bool {
    pt[0] >= r[0] - slack && pt[0] <= r[0] + r[2] + slack && pt[1] >= r[1] - slack && pt[1] <= r[1] + r[3] + slack
}

impl PageData {
    fn hit_item(&self, pt: [f32; 2], slack: f32) -> Option<&Item> {
        self.items.iter().rev().find(|i| inside(i.rect(), pt, slack))
    }

    /// Existing content under a point: text first, then the smallest thing.
    fn hit_object(&self, pt: [f32; 2], slack: f32) -> Option<usize> {
        let objects = &self.objects.as_ref()?.objects;
        let mut best: Option<((bool, f32), usize)> = None;
        for object in objects {
            if self.edit(object.index).is_some_and(|e| e.deleted) {
                continue;
            }
            let Some(r) = self.rect(Target::Object(object.index)).filter(|r| inside(*r, pt, slack)) else { continue };
            let key = (object.text().is_none(), r[2] * r[3]);
            if best.is_none_or(|(b, _)| key < b) {
                best = Some((key, object.index));
            }
        }
        best.map(|b| b.1)
    }

    fn hit(&self, pt: [f32; 2], slack: f32) -> Option<Target> {
        self.hit_item(pt, slack).map(|i| Target::Item(i.id)).or_else(|| self.hit_object(pt, slack).map(Target::Object))
    }

    /// Text between two points in reading order, as one rectangle per line.
    fn marked(&self, start: [f32; 2], end: [f32; 2]) -> Vec<[f32; 4]> {
        let Some(objects) = &self.objects else { return Vec::new() };
        let nearest = |p: [f32; 2]| {
            let distance = |r: [f32; 4]| {
                let dx = (r[0] - p[0]).max(p[0] - r[0] - r[2]).max(0.0);
                let dy = (r[1] - p[1]).max(p[1] - r[1] - r[3]).max(0.0);
                dx + dy * 4.0
            };
            (0..objects.words.len()).min_by(|a, b| distance(objects.words[*a].rect).total_cmp(&distance(objects.words[*b].rect)))
        };
        let (Some(a), Some(b)) = (nearest(start), nearest(end)) else { return Vec::new() };
        let mut rows: Vec<(u32, [f32; 4])> = Vec::new();
        for word in &objects.words[a.min(b)..=a.max(b)] {
            match rows.last_mut() {
                Some((row, r)) if *row == word.line && (r[1] - word.rect[1]).abs() < r[3] * 0.5 && word.rect[0] >= r[0] => *r = union([*r, word.rect].into_iter()),
                _ => rows.push((word.line, word.rect)),
            }
        }
        rows.into_iter().map(|r| r.1).collect()
    }
}

impl Editor {
    pub(super) fn canvas(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        let avail = ui.available_size();
        let ruler = if app.prefs.editor_rulers { 20.0 } else { 0.0 };
        // Fit the largest page, so that the zoom does not jump while scrolling, but let no single oversized
        // page make all others tiny.
        let largest = |size: fn(&PageData) -> f32| {
            let mut all: Vec<f32> = self.pages.iter().map(size).collect();
            all.sort_by(f32::total_cmp);
            all[all.len() - 1].min(all[all.len() / 2] * 1.5)
        };
        let (fit_w, fit_h) = (largest(|p| p.w), largest(|p| p.h));
        let by_width = (avail.x - 2.0 * SIDE - ruler) / (fit_w * PT_TO_PX);
        match self.fit {
            Fit::None => {}
            Fit::Width => self.zoom = by_width.clamp(MIN_ZOOM, 3.0),
            Fit::Page => self.zoom = by_width.min((avail.y - 2.0 * GAP - ruler) / (fit_h * PT_TO_PX)).clamp(MIN_ZOOM, MAX_ZOOM),
        }
        let pinch = ctx.input(|i| i.zoom_delta());
        if (pinch - 1.0).abs() > 0.001 && ui.rect_contains_pointer(ui.max_rect()) {
            let at = ctx.input(|i| i.pointer.hover_pos());
            self.set_zoom(self.zoom * pinch, at);
        }
        let zoom = anim::value(&ctx, egui::Id::unique("editor-zoom"), self.zoom, 0.14);
        let settled = (zoom - self.zoom).abs() < 0.0005;
        let scale = zoom * PT_TO_PX;
        let sharp = self.zoom * PT_TO_PX * ctx.pixels_per_point();

        // Positions of the pages inside the scrolled content.
        let widest = self.pages.iter().map(|p| p.w).fold(0.0, f32::max);
        let total_w = (widest * scale + 2.0 * SIDE + ruler).max(avail.x);
        let mut y = GAP + ruler;
        let mut places = Vec::with_capacity(self.pages.len());
        for page in &self.pages {
            places.push(vec2((total_w - page.w * scale + ruler) / 2.0, y));
            y += page.h * scale + GAP;
        }
        let total = vec2(total_w, y.max(avail.y));
        if let Some((page, height)) = self.view.scroll_to.take().filter(|p| p.0 < places.len()) {
            let top = match height {
                Some(y) => places[page].y + y * scale - avail.y / 2.0,
                None => places[page].y - GAP * 0.7 - ruler,
            };
            self.view.glide = Some(top.clamp(0.0, (total.y - avail.y).max(0.0)));
        }
        if let Some(anchor) = &self.view.anchor {
            let place = places[anchor.page.min(places.len() - 1)];
            self.view.jump = Some(place + vec2(anchor.point[0], anchor.point[1]) * scale - anchor.screen);
            if settled {
                self.view.anchor = None;
            }
        }
        if let Some(target) = self.view.glide {
            let mut at = pos2(0.0, self.view.offset.y);
            // Far away pages: skip most of the way, then land softly.
            if (target - at.y).abs() > avail.y * 2.5 {
                at.y = target - (target - at.y).signum() * avail.y * 1.2;
            }
            let moving = anim::follow(&mut at, pos2(0.0, target), anim::dt(&ctx), 14.0);
            self.view.jump = Some(vec2(self.view.offset.x, at.y));
            if moving {
                ctx.request_repaint();
            } else {
                self.view.glide = None;
            }
            if ctx.input(|i| i.smooth_scroll_delta() != Vec2::ZERO) {
                self.view.glide = None;
            }
        }
        let middle = ((total.x - avail.x) / 2.0).max(0.0);
        if self.fit != Fit::None && (self.view.offset.x - middle).abs() > 0.5 {
            self.view.jump = Some(vec2(middle, self.view.jump.unwrap_or(self.view.offset).y));
        }
        let mut area = ScrollArea::both().auto_shrink([false, false]).id_salt("editor-canvas").scroll_source(egui::scroll_area::ScrollSource { drag: Default::default(), ..egui::scroll_area::ScrollSource::ALL });
        if let Some(offset) = self.view.jump.take() {
            area = area.scroll_offset(offset.max(Vec2::ZERO).min((total - avail).max(Vec2::ZERO)));
        }
        ui.spacing_mut().scroll.fade.strength = 0.0;
        theme::bar_in_margin(ui, -3.0);
        // The bars lie over pages of any colour, so they are a grey that shows on all of them.
        let style = ui.style().clone();
        let widgets = &mut ui.visuals_mut().widgets;
        for part in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
            part.fg_stroke.color = Color32::from_gray(125);
        }
        let scroll = &mut ui.spacing_mut().scroll;
        (scroll.dormant_handle_opacity, scroll.active_handle_opacity, scroll.interact_handle_opacity) = (0.6, 0.75, 1.0);
        let output = area.show_viewport(ui, |ui, viewport| {
            ui.set_style(style);
            let (content, _) = ui.allocate_exact_size(total, Sense::hover());
            let origins: Vec<Pos2> = places.iter().map(|p| (content.min + *p).round_to_pixels(ctx.pixels_per_point())).collect();
            let window = ui.clip_rect();
            self.view.origins = origins.clone();
            self.view.scale = scale;
            self.view.window = Some(window);

            // The page that fills most of the view counts as the current one.
            let shown = |i: usize| {
                let (top, bottom) = (places[i].y, places[i].y + self.pages[i].h * scale);
                (bottom.min(viewport.max.y) - top.max(viewport.min.y)).max(0.0)
            };
            self.viewed = (0..places.len()).fold(0, |best, i| if shown(i) > shown(best) + 1.0 { i } else { best });
            let near: Vec<usize> = (0..places.len()).filter(|i| places[*i].y < viewport.max.y + avail.y * 0.6 && places[*i].y + self.pages[*i].h * scale > viewport.min.y - avail.y * 0.6).collect();
            let on_screen: Vec<usize> = near.iter().copied().filter(|i| shown(*i) > 0.0).collect();
            for i in on_screen.iter().chain(&near) {
                self.want_objects(*i);
                if let Some(objects) = &self.pages[*i].objects {
                    text::prepare_fonts(&ctx, objects);
                }
                self.want_picture(*i, if settled { sharp } else { scale * ctx.pixels_per_point() * 0.94 }, false);
            }
            let keep: Vec<u64> = near.iter().map(|i| self.pages[*i].uid).collect();
            self.render.keep_pages(&keep);

            let surface = ui.interact(window, egui::Id::unique("editor-surface"), Sense::click_and_drag());
            let pointer = ctx.input(|i| i.pointer.hover_pos()).filter(|p| window.contains(*p) && surface.contains_pointer());
            let over = pointer.and_then(|p| on_screen.iter().copied().find(|i| Rect::from_min_size(origins[*i], vec2(self.pages[*i].w, self.pages[*i].h) * scale).expand(4.0).contains(p)));
            let painter = ui.painter().clone();
            for i in &on_screen {
                self.paint_page(&painter, *i, origins[*i], scale, over == Some(*i), pointer);
            }
            if ruler > 0.0 {
                let i = self.viewed;
                draw_rulers(&painter, Rect::from_min_size(origins[i], vec2(self.pages[i].w, self.pages[i].h) * scale), window, scale, ruler);
            }
            let handles = self.paint_selection(&painter, origins[self.page], scale);
            self.interact(&surface, &ctx, app, &handles, &origins, scale, over);
            if self.editing.is_some() {
                self.inline_editor(ui, origins[self.page], scale);
            }
            surface.context_menu(|ui| self.context_menu(ui, app));
        });
        self.view.offset = output.state.clamped_offset();
        self.overlays(ui, output.inner_rect, app);
    }

    fn paint_page(&mut self, painter: &Painter, i: usize, origin: Pos2, scale: f32, hovered: bool, pointer: Option<Pos2>) {
        let p = pal();
        let ctx = painter.ctx().clone();
        let page = self.pages[i].clone();
        let rect = Rect::from_min_size(origin, vec2(page.w, page.h) * scale);
        painter.add(egui::Shadow { offset: [0, 4], blur: 18, spread: 0, color: Color32::from_black_alpha(if p.dark { 110 } else { 46 }) }.as_shape(rect, CornerRadius::ZERO));
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let version = self.still(page.uid).or_else(|| self.render.picture(page.uid, false)).map(|picture| {
            painter.image(picture.texture.id(), rect, whole, Color32::WHITE);
            picture.version
        });
        if version.is_none() && page.objects.as_ref().is_none_or(|o| !o.objects.is_empty()) {
            // A low resolution picture is often at hand already.
            match self.render.picture(page.uid, true) {
                Some(thumb) => {
                    painter.image(thumb.texture.id(), rect, whole, Color32::WHITE);
                }
                None => {
                    painter.text(rect.center_top() + vec2(0.0, 60.0), Align2::CENTER_CENTER, format!("Loading page {}", i + 1), FontId::proportional(14.0), Color32::from_gray(150));
                }
            }
        }
        // Moved content, until the page has been drawn again.
        if self.ghost.as_ref().is_some_and(|g| g.uid == page.uid && g.until.is_some() && g.until == version) {
            self.ghost = None;
        }
        if let Some(ghost) = self.ghost.as_ref().filter(|g| g.uid == page.uid) {
            for (index, from) in &ghost.pieces {
                let Some(now) = page.rect(Target::Object(*index)) else { continue };
                let grow = |r: [f32; 4]| [r[0] - 1.5, r[1] - 1.5, r[2] + 3.0, r[3] + 3.0];
                let (src, dst) = (grow(*from), grow(now));
                let uv = Rect::from_min_max(pos2(src[0] / ghost.page_size[0], src[1] / ghost.page_size[1]), pos2((src[0] + src[2]) / ghost.page_size[0], (src[1] + src[3]) / ghost.page_size[1]));
                painter.image(ghost.texture.id(), to_screen(origin, scale, dst), uv, Color32::from_white_alpha(if ghost.until.is_some() { 255 } else { 225 }));
            }
        }
        let editing = self.editing.as_ref().filter(|_| i == self.page).map(|e| e.target);
        self.below = self.render.picture(page.uid, false).map(|p| (p.texture.id(), vec2(page.w, page.h)));
        let clipped = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        for item in &page.items {
            self.paint_item(&clipped, item, origin, scale, editing == Some(Target::Item(item.id)));
        }
        if self.view.trail.as_ref().is_some_and(|t| t.uid == page.uid && Some(t.until) == version) {
            self.view.trail = None;
        }
        if let Some(trail) = self.view.trail.as_ref().filter(|t| t.uid == page.uid) {
            let laid = text::lay_out(&ctx, &trail.objects, &trail.block, &trail.change, scale, |c| c);
            let base = origin + vec2(trail.block.origin[0] + trail.moved[0], trail.block.origin[1] + trail.moved[1]) * scale;
            clipped.galley(base + laid.offset, laid.galley, Color32::BLACK);
        }
        self.paint_matches(&clipped, i, origin, scale);

        // Boxes around everything that can be edited.
        let shown = anim::toggle(&ctx, egui::Id::unique(("outlines", page.uid)), hovered && self.tool == Tool::Select && self.drag.is_none() && self.crop.is_none());
        if shown > 0.0
            && let Some(objects) = &page.objects
        {
            let under = pointer.filter(|_| hovered).map(|q| (q - origin) / scale).and_then(|q| page.hit([q.x, q.y], 2.0 / scale));
            for object in &objects.objects {
                let target = Target::Object(object.index);
                if matches!(object.kind, ExistingKind::Shape) && under != Some(target) || page.edit(object.index).is_some_and(|e| e.deleted) || editing == Some(target) {
                    continue;
                }
                let r = to_screen(origin, scale, page.rect(target).unwrap_or(object.rect)).expand(2.0);
                let hot = under == Some(target);
                let ink = p.accent.gamma_multiply(shown * if hot { 0.95 } else { 0.28 });
                painter.rect(r, CornerRadius::same(2), if hot { p.accent.gamma_multiply(0.07 * shown) } else { Color32::TRANSPARENT }, line(ink, 1.0), StrokeKind::Outside);
            }
        }
        if i != self.page {
            return;
        }
        match &self.drag {
            Some(Drag::Create { item, .. }) => {
                let item = item.clone();
                self.paint_item(&clipped, &item, origin, scale, false);
            }
            Some(Drag::Markup { start, end }) => {
                for item in self.markup_items(&page, *start, *end) {
                    self.paint_item(&clipped, &item, origin, scale, false);
                }
            }
            Some(Drag::Marquee { start, current, .. }) => {
                let r = Rect::from_two_pos(origin + vec2(start[0], start[1]) * scale, origin + vec2(current[0], current[1]) * scale);
                painter.rect(r, CornerRadius::same(2), p.accent.gamma_multiply(0.1), line(p.accent, 1.0), StrokeKind::Inside);
            }
            _ => {}
        }
        for (vertical, at) in &self.guides {
            let (a, b) = if *vertical { (vec2(*at, 0.0), vec2(*at, page.h)) } else { (vec2(0.0, *at), vec2(page.w, *at)) };
            painter.line_segment([origin + a * scale, origin + b * scale], line(Color32::from_rgb(0xe0, 0x3e, 0x8c), 1.0));
        }
    }

    /// Frame and handles around the selection. Returns the handles for hit testing.
    fn paint_selection(&self, painter: &Painter, origin: Pos2, scale: f32) -> Vec<(usize, Rect)> {
        let p = pal();
        let knob = |r: Rect| {
            painter.rect(r, CornerRadius::same(3), Color32::WHITE, line(p.accent, 1.4), StrokeKind::Inside);
        };
        if let Some(crop) = &self.crop {
            let (whole, rect) = (to_screen(origin, scale, crop.whole), to_screen(origin, scale, crop.rect));
            for part in [
                Rect::from_min_max(whole.min, pos2(whole.max.x, rect.min.y)),
                Rect::from_min_max(pos2(whole.min.x, rect.max.y), whole.max),
                Rect::from_min_max(pos2(whole.min.x, rect.min.y), pos2(rect.min.x, rect.max.y)),
                Rect::from_min_max(pos2(rect.max.x, rect.min.y), pos2(whole.max.x, rect.max.y)),
            ] {
                painter.rect_filled(part, CornerRadius::ZERO, Color32::from_black_alpha(130));
            }
            painter.rect_stroke(rect, CornerRadius::ZERO, line(p.accent, 2.0), StrokeKind::Middle);
            for k in 1..3 {
                let f = k as f32 / 3.0;
                painter.line_segment([pos2(rect.lerp_inside(vec2(f, 0.0)).x, rect.top()), pos2(rect.lerp_inside(vec2(f, 0.0)).x, rect.bottom())], line(Color32::from_white_alpha(120), 1.0));
                painter.line_segment([pos2(rect.left(), rect.lerp_inside(vec2(0.0, f)).y), pos2(rect.right(), rect.lerp_inside(vec2(0.0, f)).y)], line(Color32::from_white_alpha(120), 1.0));
            }
            let handles = handle_rects(rect);
            handles.iter().for_each(|h| knob(h.1));
            return handles;
        }
        let page = self.cur();
        let editing = self.editing.is_some();
        for target in &self.selection {
            let Some(r) = self.live_rect(*target) else { continue };
            let r = to_screen(origin, scale, r).expand(4.0);
            painter.rect_stroke(r, CornerRadius::same(3), line(p.accent, if editing { 1.6 } else { 1.3 }), StrokeKind::Middle);
        }
        let [target] = self.selection[..] else { return Vec::new() };
        let Some(r) = self.live_rect(target) else { return Vec::new() };
        let mut handles = handle_rects(to_screen(origin, scale, r).expand(4.0));
        let words = match target {
            Target::Item(id) => self.item(id).is_some_and(|i| i.kind == ItemKind::Text),
            Target::Object(index) => match page.object(index).and_then(|o| o.text()) {
                Some(block) if block.angle != 0.0 => return Vec::new(),
                block => block.is_some(),
            },
        };
        if words {
            // Text is as tall as it needs to be: only its width can be set.
            handles.retain(|h| h.0 == 3 || h.0 == 7);
        }
        handles.iter().for_each(|h| knob(h.1));
        handles
    }

    pub(super) fn paint_item(&mut self, painter: &Painter, item: &Item, origin: Pos2, scale: f32, editing: bool) {
        let ctx = painter.ctx().clone();
        let at = |x: f32, y: f32| origin + vec2(x, y) * scale;
        let rect = to_screen(origin, scale, item.rect());
        let alpha = item.opacity.clamp(0.0, 1.0);
        let ink = rgb(item.color).gamma_multiply(alpha);
        let stroke = Stroke::new((item.stroke_width * scale).max(0.5), ink);
        let words = |painter: &Painter| {
            if !editing && !item.text.is_empty() {
                let (laid, base) = text::lay_out_item(&ctx, item, scale, alpha);
                painter.galley(at(base.x, base.y) + laid.offset, laid.galley, ink);
            }
        };
        match item.kind {
            ItemKind::Text => words(painter),
            ItemKind::Image | ItemKind::Signature => {
                if let Some(image) = &item.image {
                    let texture = self.item_texture(&ctx, item.id, image);
                    painter.image(texture, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(alpha));
                }
            }
            ItemKind::Highlight => {
                self.mark(painter, item.rect(), rect, rgb(item.color), alpha);
            }
            ItemKind::Whiteout => {
                painter.rect_filled(rect, CornerRadius::ZERO, rgb(item.fill.unwrap_or([255, 255, 255])));
            }
            ItemKind::Underline => {
                painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
            }
            ItemKind::Strike => {
                painter.line_segment([rect.left_center(), rect.right_center()], stroke);
            }
            ItemKind::Line => {
                if let [a, b, ..] = item.points[..] {
                    painter.line_segment([at(a[0], a[1]), at(b[0], b[1])], stroke);
                }
            }
            ItemKind::Draw => {
                painter.add(Shape::line(item.points.iter().map(|p| at(p[0], p[1])).collect(), stroke));
            }
            ItemKind::Rect => {
                let fill = item.fill.map(|f| rgb(f).gamma_multiply(alpha)).unwrap_or(Color32::TRANSPARENT);
                painter.rect(rect, CornerRadius::ZERO, fill, stroke, StrokeKind::Middle);
            }
            ItemKind::Ellipse => {
                let fill = item.fill.map(|f| rgb(f).gamma_multiply(alpha)).unwrap_or(Color32::TRANSPARENT);
                painter.add(Shape::ellipse_filled(rect.center(), rect.size() / 2.0, fill));
                painter.add(Shape::ellipse_stroke(rect.center(), rect.size() / 2.0, stroke));
            }
            ItemKind::Note => {
                painter.rect(rect, CornerRadius::ZERO, Color32::from_rgb(0xff, 0xf3, 0xb0), line(Color32::from_rgb(0xd9, 0xb8, 0x3b), (0.8 * scale).max(0.5)), StrokeKind::Middle);
                words(painter);
            }
            ItemKind::Stamp => {
                painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new((item.stroke_width.max(1.5) * scale).max(0.5), ink), StrokeKind::Middle);
                words(painter);
            }
        }
    }

    /// Marker ink: it darkens what is below it, so text stays as readable as on paper.
    pub(super) fn mark(&self, painter: &Painter, r: [f32; 4], on_screen: Rect, ink: Color32, strength: f32) {
        match self.below {
            Some((texture, page)) => {
                let uv = Rect::from_min_size(pos2(r[0] / page.x, r[1] / page.y), vec2(r[2] / page.x, r[3] / page.y));
                painter.image(texture, on_screen, uv, theme::mix(Color32::WHITE, ink, strength));
            }
            None => {
                painter.rect_filled(on_screen, CornerRadius::ZERO, ink.gamma_multiply(strength));
            }
        }
    }

    fn item_texture(&mut self, ctx: &egui::Context, id: u64, image: &EmbeddedImage) -> egui::TextureId {
        self.item_textures
            .entry(id)
            .or_insert_with(|| {
                let decoded = image::load_from_memory(&image.bytes).map(|i| if i.width().max(i.height()) > 1800 { i.thumbnail(1800, 1800) } else { i }.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
                ctx.load_texture(format!("item-{id}"), super::color_image(&decoded), egui::TextureOptions::LINEAR)
            })
            .id()
    }

    fn markup_items(&self, page: &PageData, start: [f32; 2], end: [f32; 2]) -> Vec<Item> {
        let kind = match self.tool {
            Tool::Highlight => ItemKind::Highlight,
            Tool::Underline => ItemKind::Underline,
            _ => ItemKind::Strike,
        };
        let build = |r: [f32; 4]| {
            let height = if kind == ItemKind::Underline { r[3] * 0.93 } else { r[3] };
            let mut item = Item::new(kind, r[0], r[1], r[2], height);
            item.color = if kind == ItemKind::Highlight { self.defaults.highlight } else { self.defaults.color };
            item.opacity = if kind == ItemKind::Highlight { 0.7 } else { 1.0 };
            item.stroke_width = (r[3] * 0.07).clamp(0.6, 3.0);
            item
        };
        page.marked(start, end).into_iter().map(build).collect()
    }

    // ---------------------------------------------------------------------------------------------------
    // Pointer

    #[allow(clippy::too_many_arguments)]
    fn interact(&mut self, surface: &egui::Response, ctx: &egui::Context, app: &mut App, handles: &[(usize, Rect)], origins: &[Pos2], scale: f32, over: Option<usize>) {
        let (pointer, press, mods, space) = ctx.input(|i| (i.pointer.interact_pos(), i.pointer.press_origin(), i.modifiers, i.key_down(egui::Key::Space)));
        let typing = self.editing.is_some() || ctx.memory(|m| m.focused().is_some());
        let slack = 3.0 / scale;
        let local = |page: usize, pos: Pos2| {
            let v = (pos - origins[page]) / scale;
            [v.x, v.y]
        };
        let middle = ctx.input(|i| i.pointer.middle_down());
        let panning = self.tool == Tool::Hand || space && !typing || middle;
        self.cursor(surface, ctx, handles, origins, scale, over, panning);

        if surface.secondary_clicked()
            && let (Some(page), Some(pos)) = (over, pointer)
        {
            self.select_page(page);
            let pt = local(page, pos);
            self.view.menu_at = pt;
            match self.cur().hit(pt, slack) {
                Some(target) if !self.selection.contains(&target) => {
                    self.finish_editing();
                    self.selection = vec![target];
                }
                Some(_) => {}
                None => {
                    self.finish_editing();
                    self.selection.clear();
                }
            }
            self.tool = Tool::Select;
        }

        // Clicks.
        let doubled = surface.double_clicked();
        if (surface.clicked() || doubled) && !panning {
            self.view.glide = None;
            let Some(pos) = pointer else { return };
            if self.crop.is_some() {
                if !handles.iter().any(|h| h.1.expand(4.0).contains(pos)) && self.crop.as_ref().is_some_and(|c| !to_screen(origins[self.page], scale, c.whole).expand(6.0).contains(pos)) {
                    self.crop = None;
                }
                return;
            }
            ctx.memory_mut(|m| m.stop_text_input());
            let Some(page) = over else {
                self.finish_editing();
                self.selection.clear();
                return;
            };
            self.select_page(page);
            self.finish_editing();
            let pt = local(page, pos);
            if self.tool == Tool::Select {
                let item = self.cur().hit_item(pt, slack).map(|i| (i.id, i.kind));
                // Double-clicking marked text edits the text below the mark.
                let below = doubled && item.is_some_and(|i| matches!(i.1, ItemKind::Highlight | ItemKind::Underline | ItemKind::Strike));
                let target = match item {
                    Some((id, _)) if !below => Some(Target::Item(id)),
                    _ => self.cur().hit_object(pt, slack).map(Target::Object),
                };
                if mods.shift || mods.command {
                    if let Some(target) = target {
                        match self.selection.iter().position(|t| *t == target) {
                            Some(at) => {
                                self.selection.remove(at);
                            }
                            None => self.selection.push(target),
                        }
                    }
                    return;
                }
                let words = match target {
                    Some(Target::Item(id)) => self.item(id).is_some_and(|i| i.kind == ItemKind::Text || i.kind.has_text() && doubled),
                    Some(Target::Object(index)) => self.cur().object(index).is_some_and(|o| o.text().is_some()),
                    None => false,
                };
                match target {
                    Some(target) if words => self.begin_editing(target, Some(pos)),
                    other => self.selection = other.into_iter().collect(),
                }
            } else if let Some(mut item) = self.new_item(pt) {
                let (w, h) = (self.cur().w, self.cur().h);
                item.x = item.x.clamp(0.0, (w - item.w).max(0.0));
                item.y = item.y.clamp(0.0, (h - item.h).max(0.0));
                self.insert_new(item);
            }
            return;
        }

        if surface.drag_started() {
            self.view.glide = None;
            let Some(pos) = press.or(pointer) else { return };
            if panning {
                self.drag = Some(Drag::Pan { offset: self.view.offset, start: pos });
                return;
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                return;
            }
            if let Some(crop) = &self.crop {
                let start = local(self.page, pos);
                let handle = handles.iter().find(|h| h.1.expand(4.0).contains(pos)).map(|h| h.0).unwrap_or(8);
                self.drag = Some(Drag::Crop { handle, start, rect0: crop.rect });
                return;
            }
            let handle = handles.iter().find(|h| h.1.expand(4.0).contains(pos)).map(|h| h.0);
            if let (Some(handle), Tool::Select, [target]) = (handle, self.tool, &self.selection[..]) {
                let target = *target;
                self.start_resize(target, handle);
                return;
            }
            let Some(page) = over.or_else(|| (0..origins.len()).find(|i| Rect::from_min_size(origins[*i], vec2(self.pages[*i].w, self.pages[*i].h) * scale).expand(4.0).contains(pos))) else {
                self.finish_editing();
                self.selection.clear();
                return;
            };
            self.select_page(page);
            self.finish_editing();
            ctx.memory_mut(|m| m.stop_text_input());
            let pt = local(page, pos);
            if self.tool == Tool::Select {
                match self.cur().hit(pt, slack) {
                    Some(target) => {
                        if !self.selection.contains(&target) {
                            if !mods.shift {
                                self.selection.clear();
                            }
                            self.selection.push(target);
                        }
                        self.start_move(pt);
                    }
                    None => {
                        let keep = if mods.shift { self.selection.clone() } else { Vec::new() };
                        self.selection = keep.clone();
                        self.drag = Some(Drag::Marquee { start: pt, current: pt, keep });
                    }
                }
                return;
            }
            let has_words = self.cur().objects.as_ref().is_some_and(|o| !o.words.is_empty());
            let kind = match self.tool {
                Tool::Highlight | Tool::Underline | Tool::Strike if has_words => {
                    self.drag = Some(Drag::Markup { start: pt, end: pt });
                    return;
                }
                Tool::Highlight => ItemKind::Highlight,
                Tool::Underline => ItemKind::Underline,
                Tool::Strike => ItemKind::Strike,
                Tool::Draw => ItemKind::Draw,
                Tool::Rect => ItemKind::Rect,
                Tool::Ellipse => ItemKind::Ellipse,
                Tool::Line => ItemKind::Line,
                Tool::Whiteout => ItemKind::Whiteout,
                Tool::Text => ItemKind::Text,
                _ => return,
            };
            let mut item = Item::new(kind, pt[0], pt[1], 0.2, 0.2);
            item.color = if kind == ItemKind::Highlight { self.defaults.highlight } else { self.defaults.color };
            item.opacity = if kind == ItemKind::Highlight { 0.7 } else { 1.0 };
            item.stroke_width = self.defaults.stroke_width;
            item.fill = if matches!(kind, ItemKind::Rect | ItemKind::Ellipse) { self.defaults.fill } else { None };
            match kind {
                ItemKind::Draw => item.points = vec![pt],
                ItemKind::Line => item.points = vec![pt, pt],
                ItemKind::Text => self.apply_text_defaults(&mut item),
                _ => {}
            }
            self.drag = Some(Drag::Create { start: pt, item });
        }

        if surface.dragged()
            && let Some(pos) = pointer
        {
            // Dragging against the edge scrolls.
            if let Some(window) = self.view.window
                && !matches!(self.drag, None | Some(Drag::Pan { .. }))
            {
                let push = |at: f32, lo: f32, hi: f32| if at < lo + 24.0 { (at - lo - 24.0).max(-60.0) } else if at > hi - 24.0 { (at - hi + 24.0).min(60.0) } else { 0.0 };
                let speed = vec2(push(pos.x, window.left(), window.right()), push(pos.y, window.top(), window.bottom()));
                if speed != Vec2::ZERO {
                    self.view.jump = Some(self.view.offset + speed * anim::dt(ctx) * 9.0);
                    ctx.request_repaint();
                }
            }
            self.drag_to(pos, local(self.page, pos), mods, app.prefs.editor_snap && !mods.alt, scale);
        }

        if surface.drag_stopped() {
            self.guides.clear();
            self.drop_drag();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cursor(&self, surface: &egui::Response, ctx: &egui::Context, handles: &[(usize, Rect)], origins: &[Pos2], scale: f32, over: Option<usize>, panning: bool) {
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()).filter(|_| surface.hovered() || surface.dragged()) else { return };
        let grip = |h: usize| match h {
            0 | 4 => CursorIcon::ResizeNwSe,
            2 | 6 => CursorIcon::ResizeNeSw,
            1 | 5 => CursorIcon::ResizeVertical,
            8 => CursorIcon::Move,
            _ => CursorIcon::ResizeHorizontal,
        };
        let icon = match &self.drag {
            Some(Drag::Move { .. }) => CursorIcon::Grabbing,
            Some(Drag::Pan { .. }) => CursorIcon::Grabbing,
            Some(Drag::Resize { handle, .. } | Drag::Crop { handle, .. }) => grip(*handle),
            _ if panning => CursorIcon::Grab,
            _ => match (handles.iter().find(|h| h.1.expand(4.0).contains(pos)), over) {
                (Some(h), _) if self.tool == Tool::Select => grip(h.0),
                (_, Some(page)) if self.tool == Tool::Select => {
                    let v = (pos - origins[page]) / scale;
                    match self.pages[page].hit([v.x, v.y], 3.0 / scale) {
                        Some(Target::Object(i)) if self.pages[page].object(i).is_some_and(|o| o.text().is_some()) => CursorIcon::Text,
                        Some(Target::Item(id)) if self.pages[page].items.iter().any(|i| i.id == id && i.kind == ItemKind::Text) => CursorIcon::Text,
                        Some(_) => CursorIcon::Move,
                        None => CursorIcon::Default,
                    }
                }
                (_, Some(_)) => match self.tool {
                    Tool::Highlight | Tool::Underline | Tool::Strike | Tool::Text => CursorIcon::Text,
                    _ => CursorIcon::Crosshair,
                },
                _ => CursorIcon::Default,
            },
        };
        ctx.set_cursor_icon(icon);
    }

    fn start_move(&mut self, start: [f32; 2]) {
        let from: Vec<(Target, [f32; 4])> = self.selection.iter().filter_map(|t| Some((*t, self.cur().rect(*t)?))).collect();
        let before = self.snapshot();
        self.lift(from.iter().filter_map(|(t, r)| if let Target::Object(i) = t { Some((*i, *r)) } else { None }).collect());
        self.drag = Some(Drag::Move { start, from, moved: [0.0, 0.0], before });
    }

    /// Takes existing content off the page picture and shows it as loose pieces that follow the pointer.
    fn lift(&mut self, pieces: Vec<(usize, [f32; 4])>) {
        let page = self.cur();
        let Some(picture) = self.render.picture(page.uid, false).filter(|p| p.version == page.version && !pieces.is_empty()) else { return };
        let ghost = Ghost { uid: page.uid, texture: picture.texture.clone(), page_size: [page.w, page.h], until: None, pieces: pieces.clone() };
        self.hide(pieces.iter().map(|p| p.0).collect());
        self.ghost = Some(ghost);
    }

    fn start_resize(&mut self, target: Target, handle: usize) {
        let Some(rect0) = self.cur().rect(target) else { return };
        let before = self.snapshot();
        let (item0, edit0, picture) = match target {
            Target::Item(id) => {
                let item = self.item(id).cloned();
                let picture = item.as_ref().is_some_and(|i| matches!(i.kind, ItemKind::Image | ItemKind::Signature));
                (item, None, picture)
            }
            Target::Object(index) => {
                let image = matches!(self.cur().object(index).map(|o| &o.kind), Some(ExistingKind::Image { .. }));
                if self.cur().object(index).is_some_and(|o| o.text().is_none()) {
                    self.lift(vec![(index, rect0)]);
                } else {
                    self.finish_editing();
                }
                (None, self.cur().edit(index).cloned(), image)
            }
        };
        self.drag = Some(Drag::Resize { handle, target, rect0, item0, edit0, aspect: picture.then(|| rect0[2] / rect0[3].max(0.01)), before });
    }

    fn drag_to(&mut self, pos: Pos2, pt: [f32; 2], mods: egui::Modifiers, snap_on: bool, scale: f32) {
        self.guides.clear();
        let Some(mut drag) = self.drag.take() else { return };
        let (page_w, page_h) = (self.cur().w, self.cur().h);
        match &mut drag {
            Drag::Pan { offset, start } => self.view.jump = Some(*offset - (pos - *start)),
            Drag::Move { start, from, moved, .. } => {
                let mut d = [pt[0] - start[0], pt[1] - start[1]];
                if mods.shift {
                    // Keep to one direction.
                    d[usize::from(d[0].abs() > d[1].abs())] = 0.0;
                }
                if snap_on && !mods.shift {
                    let frame = union(from.iter().map(|f| f.1));
                    let page = self.cur();
                    let taken: Vec<Target> = from.iter().map(|f| f.0).collect();
                    let objects = page.objects.iter().flat_map(|o| &o.objects).filter(|o| o.kind != ExistingKind::Shape && !page.edit(o.index).is_some_and(|e| e.deleted)).map(|o| Target::Object(o.index));
                    let others: Vec<[f32; 4]> = page.items.iter().map(|i| Target::Item(i.id)).chain(objects).filter(|t| !taken.contains(t)).filter_map(|t| page.rect(t)).collect();
                    let (sx, sy, guides) = snap([frame[0] + d[0], frame[1] + d[1], frame[2], frame[3]], &others, page_w, page_h, 5.0 / scale.max(0.1));
                    d = [d[0] + sx, d[1] + sy];
                    self.guides = guides;
                }
                let step = [d[0] - moved[0], d[1] - moved[1]];
                *moved = d;
                for (target, _) in from.iter() {
                    self.move_target(*target, step[0], step[1]);
                }
            }
            Drag::Resize { handle, target, rect0, item0, edit0, aspect, .. } => {
                let corner = handle.is_multiple_of(2);
                let ratio = match (*aspect, mods.shift) {
                    (Some(a), false) => Some(a),
                    (None, true) => Some(rect0[2] / rect0[3].max(0.01)),
                    _ => None,
                };
                let mut r = resize_rect(*rect0, *handle, pt, ratio.filter(|_| corner));
                r[2] = r[2].max(3.0);
                r[3] = r[3].max(3.0);
                match *target {
                    Target::Item(id) => {
                        if let (Some(slot), Some(item0)) = (self.item_mut(id), item0) {
                            *slot = item0.clone();
                            slot.set_rect(r);
                            if slot.kind == ItemKind::Text {
                                slot.wrap = true;
                                slot.w = slot.w.max(slot.size);
                                slot.fit_text();
                            }
                        }
                    }
                    Target::Object(index) => {
                        let page = self.cur_mut();
                        let Some(object) = page.object(index).cloned() else { return };
                        let was = edit0.clone();
                        let edit = page.edit_mut(index);
                        *edit = was.unwrap_or_else(|| super::ObjEdit::new(index));
                        if let Some(block) = object.text() {
                            let mut change = edit.text.clone().unwrap_or_else(|| block.change());
                            change.width = Some(r[2].max(20.0));
                            edit.text = Some(change);
                            edit.dx += r[0] - rect0[0];
                            page.version = super::next_id();
                        } else {
                            let place = edit.place.unwrap_or(Placement { rect: object.rect, turns: 0, flip_h: false, flip_v: false });
                            edit.place = Some(Placement { rect: r, ..place });
                            (edit.dx, edit.dy) = (0.0, 0.0);
                        }
                    }
                }
            }
            Drag::Create { start, item, .. } => {
                let start = *start;
                match item.kind {
                    ItemKind::Draw => {
                        if item.points.last().is_none_or(|l| (l[0] - pt[0]).abs() + (l[1] - pt[1]).abs() > 1.6 / scale.max(0.1)) {
                            item.points.push(pt);
                        }
                        item.update_bounds_from_points();
                    }
                    ItemKind::Line => {
                        let mut end = pt;
                        if mods.shift {
                            let flat = (end[0] - start[0]).abs() > (end[1] - start[1]).abs();
                            end[usize::from(flat)] = start[usize::from(flat)];
                        }
                        item.points = vec![start, end];
                        item.update_bounds_from_points();
                    }
                    _ => {
                        let (mut w, mut h) = (pt[0] - start[0], pt[1] - start[1]);
                        if mods.shift && matches!(item.kind, ItemKind::Rect | ItemKind::Ellipse) {
                            let side = w.abs().max(h.abs());
                            (w, h) = (side.copysign(w), side.copysign(h));
                        }
                        (item.x, item.y) = (start[0].min(start[0] + w), start[1].min(start[1] + h));
                        (item.w, item.h) = (w.abs().max(0.2), h.abs().max(0.2));
                    }
                }
            }
            Drag::Markup { end, .. } => *end = pt,
            Drag::Marquee { start, current, keep } => {
                *current = pt;
                let (x0, x1) = (start[0].min(pt[0]), start[0].max(pt[0]));
                let (y0, y1) = (start[1].min(pt[1]), start[1].max(pt[1]));
                let mut found = keep.clone();
                for target in self.all_targets() {
                    let Some(r) = self.cur().rect(target) else { continue };
                    if r[0] >= x0 && r[1] >= y0 && r[0] + r[2] <= x1 && r[1] + r[3] <= y1 && !found.contains(&target) {
                        found.push(target);
                    }
                }
                self.selection = found;
            }
            Drag::Crop { handle, start, rect0 } => {
                if let Some(crop) = &mut self.crop {
                    let w = crop.whole;
                    crop.rect = if *handle == 8 {
                        let x = (rect0[0] + pt[0] - start[0]).clamp(w[0], w[0] + w[2] - rect0[2]);
                        let y = (rect0[1] + pt[1] - start[1]).clamp(w[1], w[1] + w[3] - rect0[3]);
                        [x, y, rect0[2], rect0[3]]
                    } else {
                        let inside = [pt[0].clamp(w[0], w[0] + w[2]), pt[1].clamp(w[1], w[1] + w[3])];
                        let r = resize_rect(*rect0, *handle, inside, None);
                        [r[0], r[1], r[2].max(4.0), r[3].max(4.0)]
                    };
                }
            }
        }
        self.drag = Some(drag);
    }

    fn drop_drag(&mut self) {
        match self.drag.take() {
            Some(Drag::Move { before, .. } | Drag::Resize { before, .. }) => {
                self.hidden = None;
                let changed = before.pages[self.page].items != self.cur().items || before.pages[self.page].edits != self.cur().edits;
                if changed {
                    self.commit(before);
                }
                let version = self.cur().version;
                if let Some(ghost) = &mut self.ghost {
                    ghost.until = Some(version);
                }
            }
            Some(Drag::Create { mut item, .. }) => {
                let real = match item.kind {
                    ItemKind::Draw => item.points.len() > 1,
                    ItemKind::Line => item.w + item.h > 4.0,
                    _ => item.w > 2.0 || item.h > 2.0,
                };
                if !real {
                    return;
                }
                match item.kind {
                    ItemKind::Highlight => item.h = item.h.max(8.0),
                    ItemKind::Underline | ItemKind::Strike => item.h = item.h.max(2.0),
                    ItemKind::Text => {
                        item.wrap = item.w > 24.0;
                        item.fit_text();
                    }
                    _ => {}
                }
                self.insert_new(item);
            }
            Some(Drag::Markup { start, end }) => {
                let items = self.markup_items(self.cur(), start, end);
                if !items.is_empty() {
                    let before = self.snapshot();
                    self.cur_mut().items.extend(items);
                    self.commit(before);
                }
            }
            _ => {}
        }
    }

    fn insert_new(&mut self, item: Item) {
        let before = self.snapshot();
        let (id, kind) = (item.id, item.kind);
        self.cur_mut().items.push(item);
        self.commit(before);
        match kind {
            ItemKind::Text | ItemKind::Note => {
                self.tool = Tool::Select;
                self.begin_editing(Target::Item(id), Some(pos2(0.0, 0.0)));
            }
            // Drawing tools stay on for the next stroke.
            ItemKind::Draw | ItemKind::Highlight | ItemKind::Underline | ItemKind::Strike | ItemKind::Whiteout => {}
            _ => {
                self.tool = Tool::Select;
                self.selection = vec![Target::Item(id)];
            }
        }
    }

    fn new_item(&mut self, pt: [f32; 2]) -> Option<Item> {
        match self.tool {
            Tool::Text => {
                let mut item = Item::new(ItemKind::Text, pt[0], pt[1] - self.defaults.size * 0.6, 0.0, 0.0);
                self.apply_text_defaults(&mut item);
                item.fit_text();
                Some(item)
            }
            Tool::Note => {
                let mut item = Item::new(ItemKind::Note, pt[0], pt[1], 160.0, 100.0);
                item.size = 11.0;
                Some(item)
            }
            Tool::Stamp => {
                let mut item = Item::new(ItemKind::Stamp, 0.0, pt[1] - 20.0, 0.0, 40.0);
                item.text = self.defaults.stamp.clone();
                item.size = 18.0;
                item.color = if self.defaults.color == super::Defaults::default().color { [0xb4, 0x23, 0x2a] } else { self.defaults.color };
                item.stroke_width = 2.0;
                item.w = (crate::pdf::edit::measure(&item.text, Default::default(), true, false, item.size) + 30.0).max(110.0);
                item.x = pt[0] - item.w / 2.0;
                Some(item)
            }
            Tool::Image => Some(self.image_item(ItemKind::Image, self.pending_image.clone()?, pt)),
            Tool::Signature => Some(self.image_item(ItemKind::Signature, self.signature.clone()?, pt)),
            _ => None,
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Menu and overlays

    fn context_menu(&mut self, ui: &mut Ui, app: &mut App) {
        widgets::menu_setup(ui, 220.0);
        let ctx = ui.ctx().clone();
        let any = !self.selection.is_empty();
        let single = if let [target] = self.selection[..] { Some(target) } else { None };
        let words = single.is_some_and(|t| match t {
            Target::Item(id) => self.item(id).is_some_and(|i| i.kind.has_text()),
            Target::Object(i) => self.cur().object(i).is_some_and(|o| o.text().is_some()),
        });
        let picture = single.is_some_and(|t| self.is_image(t));
        let entry = |ui: &mut Ui, enabled: bool, icon: Icon, label: &str, keys: &str| widgets::command(ui, icon, label, keys, enabled);
        if let Some(target) = single.filter(|_| words)
            && entry(ui, true, Icon::Pencil, "Edit text", "Enter")
        {
            self.begin_editing(target, None);
        }
        if entry(ui, any, Icon::Scissors, "Cut", "Ctrl+X") {
            self.copy(&ctx, app);
            self.delete_selection();
        }
        if entry(ui, any, Icon::Copy, "Copy", "Ctrl+C") {
            self.copy(&ctx, app);
        }
        if entry(ui, !self.clip.is_empty(), Icon::Clipboard, "Paste here", "") {
            let items: Vec<Item> = self.clip.iter().map(|Clip::Item(i)| i.clone()).collect();
            let frame = union(items.iter().map(|i| i.rect()));
            let at = self.view.menu_at;
            let moved = items.into_iter().map(|mut i| {
                i.translate(at[0] - frame[0], at[1] - frame[1]);
                i
            });
            let moved = moved.collect();
            self.add_items(moved, 0.0);
        }
        if entry(ui, any, Icon::Layers, "Duplicate", "Ctrl+D") {
            self.duplicate(app);
        }
        if entry(ui, any, Icon::Trash, "Delete", "Del") {
            self.delete_selection();
        }
        if let Some(target) = single.filter(|_| picture) {
            widgets::menu_line(ui);
            if entry(ui, true, Icon::Image, "Replace image…", "") {
                self.replace_image(target, app);
            }
            if entry(ui, self.can_crop(target), Icon::Crop, "Crop image", "") {
                self.start_crop(target);
            }
            if entry(ui, true, Icon::Download, "Save image as…", "") {
                self.save_image(target, app);
            }
        }
        widgets::menu_line(ui);
        if entry(ui, any, Icon::BringFront, "Bring to front", "") {
            self.reorder(true);
        }
        if entry(ui, any, Icon::SendBack, "Send to back", "") {
            self.reorder(false);
        }
        widgets::menu_line(ui);
        if entry(ui, true, Icon::Grid, "Select all", "Ctrl+A") {
            self.selection = self.all_targets();
        }
    }

    pub(super) fn is_image(&self, target: Target) -> bool {
        match target {
            Target::Item(id) => self.item(id).is_some_and(|i| i.image.is_some()),
            Target::Object(i) => matches!(self.cur().object(i).map(|o| &o.kind), Some(ExistingKind::Image { .. })),
        }
    }

    fn overlays(&mut self, ui: &mut Ui, area: Rect, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        let bar = |ui: &mut Ui, id: &str, at: Pos2, align: Align2, add: &mut dyn FnMut(&mut Ui)| {
            let t = anim::appear(ui.ctx(), egui::Id::unique((id.to_string(), "appear")), 0.2);
            egui::Area::new(egui::Id::unique(id.to_string())).order(egui::Order::Middle).pivot(align).fixed_pos(at + vec2(0.0, (1.0 - t) * if align == Align2::CENTER_BOTTOM { 14.0 } else { -14.0 })).show(ui.ctx(), |ui| {
                ui.multiply_opacity(t);
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .shadow(egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(if p.dark { 110 } else { 40 }) })
                    .show(ui, |ui| ui.horizontal(|ui| add(ui)));
            });
        };
        if self.crop.is_some() {
            bar(ui, "crop-bar", pos2(area.center().x, area.bottom() - 18.0), Align2::CENTER_BOTTOM, &mut |ui| {
                widgets::small(ui, "Drag the edges to crop.");
                if widgets::button_ex(ui, Some(Icon::Check), "Apply crop", Kind::Primary, true).clicked() {
                    self.apply_crop(app);
                }
                if widgets::button_ex(ui, None, "Cancel", Kind::Ghost, true).clicked() {
                    self.crop = None;
                }
            });
        } else if let Some(objects) = self.pages[self.viewed.min(self.pages.len() - 1)].objects.clone()
            && (objects.scanned || objects.grouped)
            && self.tool == Tool::Select
        {
            let text = if objects.scanned { "This page is a scan: its text is part of a picture. You can cover it and add new text on top." } else { "The content of this page is locked into one group, so it can't be edited piece by piece." };
            bar(ui, "page-banner", pos2(area.center().x, area.bottom() - 18.0), Align2::CENTER_BOTTOM, &mut |ui| {
                crate::ui::icons::icon(ui, Icon::Info, 16.0, p.accent_text);
                widgets::small(ui, text);
            });
        }
        if self.find.is_some() {
            bar(ui, "find-bar", pos2(area.right() - 24.0, area.top() + 14.0), Align2::RIGHT_TOP, &mut |ui| self.find_bar(ui, app));
        }
        // Page number while scrolling through a longer document.
        let moving = ctx.input(|i| i.smooth_scroll_delta().y != 0.0) || self.view.glide.is_some();
        let shown = ctx.animate_bool_with_time(egui::Id::unique("page-pill"), moving && self.pages.len() > 1, if anim::enabled() { 0.35 } else { 0.0 });
        if shown > 0.01 {
            let painter = ui.painter().clone();
            let galley = painter.layout_no_wrap(format!("{} / {}", self.viewed + 1, self.pages.len()), theme::bold(12.5), Color32::WHITE.gamma_multiply(shown));
            let r = Rect::from_center_size(pos2(area.right() - 52.0, area.bottom() - 34.0), galley.size() + vec2(22.0, 10.0));
            painter.rect_filled(r, CornerRadius::same(13), Color32::from_black_alpha((170.0 * shown) as u8));
            painter.galley(r.center() - galley.size() / 2.0, galley, Color32::WHITE);
        }
    }
}

fn handle_rects(r: Rect) -> Vec<(usize, Rect)> {
    let points = [r.left_top(), r.center_top(), r.right_top(), r.right_center(), r.right_bottom(), r.center_bottom(), r.left_bottom(), r.left_center()];
    let small = r.width().min(r.height()) < 26.0;
    points.into_iter().enumerate().filter(|(i, _)| !small || i % 2 == 0 || *i == 3 || *i == 7).map(|(i, p)| (i, Rect::from_center_size(p, splat(9.0)))).collect()
}

/// New rectangle when dragging handle `h` (0 = top-left, clockwise) to `pt`.
fn resize_rect(r: [f32; 4], h: usize, pt: [f32; 2], aspect: Option<f32>) -> [f32; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (r[0], r[1], r[0] + r[2], r[1] + r[3]);
    if matches!(h, 0 | 6 | 7) {
        x0 = pt[0];
    }
    if matches!(h, 2..=4) {
        x1 = pt[0];
    }
    if matches!(h, 0..=2) {
        y0 = pt[1];
    }
    if matches!(h, 4..=6) {
        y1 = pt[1];
    }
    let mut out = [x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()];
    if let Some(a) = aspect {
        // The larger of the two movements decides.
        if out[2] / a.max(0.01) < out[3] {
            out[2] = out[3] * a;
        } else {
            out[3] = out[2] / a.max(0.01);
        }
        if matches!(h, 0 | 2) {
            out[1] = r[1] + r[3] - out[3];
        }
        if matches!(h, 0 | 6) {
            out[0] = r[0] + r[2] - out[2];
        }
    }
    out
}

/// Snaps a moving rectangle to page edges, centre and other content. Returns (dx, dy, guides).
fn snap(r: [f32; 4], others: &[[f32; 4]], page_w: f32, page_h: f32, threshold: f32) -> (f32, f32, Vec<(bool, f32)>) {
    let best = |k: usize, size: f32| -> Option<(f32, f32)> {
        let edges = |o: &[f32; 4]| [o[k], o[k] + o[k + 2] / 2.0, o[k] + o[k + 2]];
        let targets = [0.0, size / 2.0, size].into_iter().chain(others.iter().flat_map(edges));
        let moving = edges(&r);
        targets.flat_map(|t| moving.map(|v| (t - v, t))).filter(|d| d.0.abs() <= threshold).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    };
    let (x, y) = (best(0, page_w), best(1, page_h));
    let guides = x.iter().map(|d| (true, d.1)).chain(y.iter().map(|d| (false, d.1))).collect();
    (x.map(|d| d.0).unwrap_or(0.0), y.map(|d| d.0).unwrap_or(0.0), guides)
}

/// Rulers in millimetres along the top and left edge of the view, measured from the page corner.
fn draw_rulers(painter: &Painter, page: Rect, window: Rect, scale: f32, size: f32) {
    let p = pal();
    let top = Rect::from_min_size(window.min, vec2(window.width(), size));
    let left = Rect::from_min_size(window.min, vec2(size, window.height()));
    painter.rect_filled(top, CornerRadius::ZERO, p.panel);
    painter.rect_filled(left, CornerRadius::ZERO, p.panel);
    let mm = 72.0 / 25.4 * scale;
    let step = [1, 5, 10, 50].into_iter().find(|s| *s as f32 * mm >= 5.0).unwrap_or(100);
    let label = [10, 20, 50, 100].into_iter().find(|s| *s as f32 * mm >= 34.0).unwrap_or(200);
    let ink = line(p.weak.gamma_multiply(0.7), 1.0);
    for vertical in [false, true] {
        let (from, length, lo, hi) = if vertical { (page.top(), page.height(), window.top() + size, window.bottom()) } else { (page.left(), page.width(), window.left() + size, window.right()) };
        let mut i = 0;
        while i as f32 * mm <= length {
            let at = from + i as f32 * mm;
            let long = i % label == 0;
            let tick = if long { size * 0.55 } else { size * 0.25 };
            if at >= lo && at <= hi {
                if vertical {
                    painter.line_segment([pos2(left.right() - tick, at), pos2(left.right(), at)], ink);
                } else {
                    painter.line_segment([pos2(at, top.bottom() - tick), pos2(at, top.bottom())], ink);
                }
                if long && i > 0 {
                    let place = if vertical { pos2(left.left() + 2.0, at + 1.0) } else { pos2(at + 2.0, top.top() + 1.0) };
                    painter.text(place, Align2::LEFT_TOP, i, FontId::proportional(8.5), p.weak);
                }
            }
            i += step;
        }
    }
    painter.rect_filled(Rect::from_min_size(window.min, splat(size)), CornerRadius::ZERO, p.panel);
    painter.line_segment([top.left_bottom(), top.right_bottom()], line(p.border, 1.0));
    painter.line_segment([left.right_top(), left.right_bottom()], line(p.border, 1.0));
}
