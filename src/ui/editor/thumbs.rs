//! Page thumbnails: jump to a page, select pages, and drag them into a new order.

use std::collections::HashMap;

use egui::{Align2, Color32, CornerRadius, CursorIcon, Pos2, Rect, ScrollArea, Sense, StrokeKind, Ui, pos2, vec2};

use super::{Editor, anim, line, splat};
use crate::ui::app::App;
use crate::ui::dock::{Dock, Part, Side};
use crate::ui::icons::Icon;
use crate::ui::theme::{self, pal};
use crate::ui::widgets;

#[derive(Default)]
pub struct Thumbs {
    /// Selected pages by their lasting ids.
    picked: Vec<u64>,
    /// Where each thumbnail is on its way to its place.
    at: HashMap<u64, Pos2>,
    drag: Option<Held>,
    followed: usize,
}

struct Held {
    uids: Vec<u64>,
    grab: egui::Vec2,
    gap: usize,
}

const LABEL: f32 = 24.0;

impl Editor {
    pub(super) fn thumb_panel(&mut self, ui: &mut Ui, app: &mut App) {
        let dock = Dock { id: "editor-thumbs", side: Side::Left, title: "Pages".into(), icon: Icon::Grid, default: 184.0, min: 146.0, max: 420.0 };
        let was = dock.state(&app.prefs);
        let state = dock.show(ui, was, |ui, part| {
            if part == Part::Actions {
                return;
            }
            let ctx = ui.ctx().clone();
            let uids = self.pages.iter().map(|p| p.uid).collect::<Vec<_>>();
            self.thumbs.picked.retain(|u| uids.contains(u));
            let chosen = if self.thumbs.picked.is_empty() { vec![uids[self.viewed.min(uids.len() - 1)]] } else { self.thumbs.picked.clone() };
            let after = uids.iter().rposition(|u| chosen.contains(u)).map(|i| i + 1).unwrap_or(uids.len());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                // Spread over the width of the panel.
                ui.spacing_mut().item_spacing.x = ((ui.available_width() - 6.0 - 4.0 * 28.0) / 3.0).clamp(1.0, 10.0);
                if widgets::icon_button_sized(ui, Icon::RotateCcw, "Rotate left", true, false, 28.0).clicked() {
                    self.rotate_pages(&ctx, &chosen, -90, app);
                }
                if widgets::icon_button_sized(ui, Icon::RotateCw, "Rotate right", true, false, 28.0).clicked() {
                    self.rotate_pages(&ctx, &chosen, 90, app);
                }
                if widgets::icon_button_sized(ui, Icon::FilePlus, "Insert pages from a PDF after the selected page", true, false, 28.0).clicked() {
                    self.insert_file(&ctx, after, app);
                }
                if widgets::icon_button_sized(ui, Icon::Trash, "Delete selected pages", uids.len() > 1, false, 28.0).clicked() {
                    self.delete_pages(&chosen, app);
                }
            });
            ui.add_space(4.0);
            self.thumb_list(ui, app);
        });
        dock.keep(state, app);
    }

    fn thumb_list(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        let mut drop_at = None;
        ui.spacing_mut().scroll.fade.strength = 0.0;
        theme::bar_in_margin(ui, -5.0);
        ScrollArea::vertical().auto_shrink([false, false]).id_salt("editor-thumb-list").show_viewport(ui, |ui, viewport| {
            let width = ui.available_width() - 20.0;
            let height = |page: &super::PageData| (width * page.h / page.w.max(1.0)).min(width * 1.6) + LABEL;
            let held: Vec<u64> = self.thumbs.drag.as_ref().map(|d| d.uids.clone()).unwrap_or_default();
            // Resting places, with a gap opened where held pages would land.
            let free: Vec<usize> = (0..self.pages.len()).filter(|i| !held.contains(&self.pages[*i].uid)).collect();
            let opening = self.thumbs.drag.as_ref().map(|d| d.gap);
            let lead = held.first().and_then(|u| self.pages.iter().find(|p| p.uid == *u)).map(&height).unwrap_or(0.0);
            let mut y = 2.0;
            let mut slots: Vec<(usize, f32)> = Vec::new();
            let mut hole = None;
            for (n, i) in free.iter().enumerate() {
                if opening == Some(n) {
                    hole = Some(y);
                    y += lead;
                }
                slots.push((*i, y));
                y += height(&self.pages[*i]);
            }
            if opening.is_some_and(|g| g >= free.len()) {
                hole = Some(y);
                y += lead;
            }
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), y + 4.0), Sense::hover());
            let origin = area.min + vec2(5.0, 0.0);
            let painter = ui.painter().clone();
            if let Some(y) = hole {
                let r = Rect::from_min_size(origin + vec2(0.0, y), vec2(width, lead - LABEL));
                painter.rect_filled(r, CornerRadius::same(4), p.accent_soft);
                widgets::dashed_rect(ui, r, p.accent);
            }
            // Keep the page in view visible in the list as well.
            if self.thumbs.followed != self.viewed && self.thumbs.drag.is_none() {
                self.thumbs.followed = self.viewed;
                if let Some((i, y)) = slots.iter().find(|s| s.0 == self.viewed) {
                    ui.scroll_to_rect(Rect::from_min_size(origin + vec2(0.0, *y), vec2(width, height(&self.pages[*i]))), None);
                }
            }
            let dt = anim::dt(&ctx);
            for (i, y) in &slots {
                let (uid, h) = (self.pages[*i].uid, height(&self.pages[*i]));
                let rest = pos2(0.0, *y);
                let at = self.thumbs.at.entry(uid).or_insert(rest);
                if anim::follow(at, rest, dt, 17.0) {
                    ctx.request_repaint();
                }
                let rect = Rect::from_min_size(origin + at.to_vec2(), vec2(width, h));
                if rest.y + h < viewport.min.y - 200.0 || rest.y > viewport.max.y + 200.0 {
                    continue;
                }
                let response = ui.interact(rect, egui::Id::unique(("editor-thumb", uid)), Sense::click_and_drag());
                self.paint_thumb(&painter, *i, rect, response.hovered(), 0.0);
                if response.clicked() {
                    let mods = ctx.input(|i| i.modifiers);
                    let picked = &mut self.thumbs.picked;
                    if mods.command {
                        match picked.iter().position(|u| *u == uid) {
                            Some(at) => drop(picked.remove(at)),
                            None => picked.push(uid),
                        }
                    } else if mods.shift {
                        let from = picked.first().and_then(|u| self.pages.iter().position(|p| p.uid == *u)).unwrap_or(self.viewed);
                        *picked = self.pages[from.min(*i)..=from.max(*i)].iter().map(|p| p.uid).collect();
                    } else {
                        *picked = vec![uid];
                        self.go_to(*i);
                    }
                }
                if response.drag_started()
                    && let Some(press) = ctx.input(|i| i.pointer.press_origin())
                {
                    if !self.thumbs.picked.contains(&uid) {
                        self.thumbs.picked = vec![uid];
                    }
                    let uids: Vec<u64> = self.pages.iter().map(|p| p.uid).filter(|u| self.thumbs.picked.contains(u)).collect();
                    let gap = self.pages[..*i].iter().filter(|p| !uids.contains(&p.uid)).count();
                    // The page under the pointer leads the stack.
                    let mut uids = uids;
                    uids.sort_by_key(|u| *u != uid);
                    self.thumbs.drag = Some(Held { uids, grab: press - rect.min, gap });
                }
                response.context_menu(|ui| {
                    let picked = if self.thumbs.picked.contains(&uid) { self.thumbs.picked.clone() } else { vec![uid] };
                    self.thumb_menu(ui, *i, &picked, app);
                });
            }
            let uids: Vec<u64> = self.pages.iter().map(|p| p.uid).collect();
            self.thumbs.at.retain(|u, _| uids.contains(u));

            let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) else { return };
            if let Some(mut drag) = self.thumbs.drag.take() {
                ctx.set_cursor_icon(CursorIcon::Grabbing);
                let corner = pointer - drag.grab;
                let middle = corner.y - origin.y + lead / 2.0;
                // Compare with places as if there were no gap, so that the gap itself does not flicker.
                let mut y = 2.0;
                drag.gap = free
                    .iter()
                    .take_while(|i| {
                        let h = height(&self.pages[**i]);
                        y += h;
                        middle > y - h / 2.0
                    })
                    .count();
                let window = ui.clip_rect();
                let push = if pointer.y < window.top() + 36.0 { 1.0 } else if pointer.y > window.bottom() - 36.0 { -1.0 } else { 0.0 };
                if push != 0.0 {
                    ui.scroll_with_delta(vec2(0.0, push * 620.0 * dt));
                    ctx.request_repaint();
                }
                let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("held-thumbs"));
                let top = ctx.layer_painter(layer);
                let lift = anim::appear(&ctx, egui::Id::unique("held-thumbs-lift"), 0.14);
                for (n, uid) in drag.uids.iter().enumerate().rev() {
                    let Some(i) = self.pages.iter().position(|p| p.uid == *uid) else { continue };
                    let target = corner + splat(6.0 * n.min(2) as f32);
                    let at = self.thumbs.at.entry(*uid).or_insert(Pos2::ZERO);
                    let mut screen = origin + at.to_vec2();
                    if n == 0 {
                        screen = target;
                    } else if anim::follow(&mut screen, target, dt, 22.0) {
                        ctx.request_repaint();
                    }
                    *at = (screen - origin).to_pos2();
                    if n < 3 {
                        let h = height(&self.pages[i]);
                        self.paint_thumb(&top, i, Rect::from_min_size(screen, vec2(width, h)).expand(2.0 * lift), false, lift);
                    }
                }
                if drag.uids.len() > 1 {
                    let c = corner + vec2(width, 0.0);
                    top.circle_filled(c, 11.0, p.accent);
                    top.text(c, Align2::CENTER_CENTER, drag.uids.len(), theme::bold(12.0), p.on_accent);
                }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    return;
                }
                if ctx.input(|i| i.pointer.any_down()) {
                    self.thumbs.drag = Some(drag);
                } else {
                    // Gap among the pages that stayed, as a position in the whole list.
                    let gap = free.get(drag.gap).copied().unwrap_or(self.pages.len());
                    drop_at = Some((drag.uids, gap));
                }
            }
        });
        if let Some((uids, gap)) = drop_at {
            self.move_pages(&uids, gap);
        }
    }

    fn paint_thumb(&mut self, painter: &egui::Painter, i: usize, rect: Rect, hovered: bool, lift: f32) {
        let p = pal();
        let ctx = painter.ctx().clone();
        let page = self.pages[i].clone();
        let box_ = Rect::from_min_max(rect.min, rect.max - vec2(0.0, LABEL));
        let k = (box_.width() / page.w).min(box_.height() / page.h);
        let paper = Rect::from_center_size(box_.center(), vec2(page.w, page.h) * k);
        self.want_picture(i, 170.0 * ctx.pixels_per_point() / page.w.max(page.h), true);
        if lift > 0.0 {
            painter.add(egui::Shadow { offset: [0, 8], blur: 18, spread: 0, color: Color32::from_black_alpha((110.0 * lift) as u8) }.as_shape(paper, CornerRadius::same(3)));
        }
        painter.rect_filled(paper, CornerRadius::same(3), Color32::WHITE);
        if let Some(picture) = self.render.picture(page.uid, true) {
            painter.image(picture.texture.id(), paper, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let clipped = painter.with_clip_rect(paper.intersect(painter.clip_rect()));
        self.below = self.render.picture(page.uid, true).map(|p| (p.texture.id(), vec2(page.w, page.h)));
        for item in &page.items {
            self.paint_item(&clipped, item, paper.min, k, false);
        }
        let (picked, viewed) = (self.thumbs.picked.contains(&page.uid), i == self.viewed);
        let on = anim::toggle(&ctx, egui::Id::unique(("thumb-on", page.uid)), picked || viewed);
        let edge = if picked || viewed { theme::mix(p.border, p.accent, on) } else if hovered { p.accent.gamma_multiply(0.5) } else { p.border };
        painter.rect_stroke(paper, CornerRadius::same(3), line(edge, 1.0 + 1.5 * on), StrokeKind::Outside);
        let label = format!("{}{}", i + 1, if page.touched() { " •" } else { "" });
        let centre = pos2(rect.center().x, rect.bottom() - LABEL / 2.0);
        if picked {
            painter.rect_filled(Rect::from_center_size(centre, vec2(30.0, 17.0)), CornerRadius::same(8), p.accent_soft);
        }
        painter.text(centre, Align2::CENTER_CENTER, label, theme::bold(11.5), if picked || viewed { p.accent_text } else { p.weak });
    }

    fn thumb_menu(&mut self, ui: &mut Ui, i: usize, picked: &[u64], app: &mut App) {
        widgets::menu_setup(ui, 220.0);
        let ctx = ui.ctx().clone();
        let entry = |ui: &mut Ui, icon: Icon, label: &str| widgets::command(ui, icon, label, "", true);
        if entry(ui, Icon::FilePlus, "Insert blank page before") {
            self.insert_blank(i);
        } else if entry(ui, Icon::FilePlus, "Insert blank page after") {
            self.insert_blank(i + 1);
        } else if entry(ui, Icon::FileText, "Insert pages from a PDF…") {
            self.insert_file(&ctx, i + 1, app);
        } else if entry(ui, Icon::Copy, "Duplicate") {
            self.duplicate_pages(picked);
        } else if entry(ui, Icon::RotateCcw, "Rotate left") {
            self.rotate_pages(&ctx, picked, -90, app);
        } else if entry(ui, Icon::RotateCw, "Rotate right") {
            self.rotate_pages(&ctx, picked, 90, app);
        } else if entry(ui, Icon::Download, "Extract to a new PDF…") {
            self.extract_pages(&ctx, picked, app);
        } else if entry(ui, Icon::Trash, "Delete") {
            self.delete_pages(picked, app);
        }
    }
}
