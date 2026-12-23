//! All slides at once: to put them in order and to change several together.

use egui::{Align2, Color32, CornerRadius, Frame, Key, Margin, Modifiers, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use super::Designer;
use super::panels::{picture, ring};
use crate::design::{Slide, Transition};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, pal};
use crate::ui::{anim, widgets};

pub struct Sorter {
    chosen: Vec<u64>,
    /// Where a row of slides chosen with Shift starts.
    anchor: usize,
    /// Slides in the hand: where they would land.
    drag: Option<usize>,
    size: f32,
}

impl Designer {
    pub(super) fn sort_slides(&mut self, on: bool) {
        self.finish_typing();
        self.cropping = None;
        self.preview = None;
        self.selection.clear();
        self.sorter = on.then(|| Sorter { chosen: vec![self.slide().id], anchor: self.page, drag: None, size: 250.0 });
    }

    fn keep_page(&mut self, id: u64) {
        let last = self.d().slides.len() - 1;
        self.page = self.d().slides.iter().position(|s| s.id == id).unwrap_or(self.page).min(last);
    }

    /// Takes the chosen slides out and puts them in front of another one.
    fn move_slides(&mut self, chosen: &[u64], to: usize) {
        let current = self.slide().id;
        let slides = std::mem::take(&mut self.d_mut().slides);
        let before = slides.iter().take(to).filter(|s| !chosen.contains(&s.id)).count();
        let (taken, mut rest): (Vec<Slide>, Vec<Slide>) = slides.into_iter().partition(|s| chosen.contains(&s.id));
        rest.splice(before..before, taken);
        self.d_mut().slides = rest;
        self.keep_page(current);
    }

    fn copy_slides(&mut self, chosen: &[u64]) -> Vec<u64> {
        let copies: Vec<Slide> = self.d().slides.iter().filter(|s| chosen.contains(&s.id)).map(Slide::duplicate).collect();
        let ids = copies.iter().map(|s| s.id).collect();
        let at = self.d().slides.iter().rposition(|s| chosen.contains(&s.id)).map(|i| i + 1).unwrap_or(0);
        self.d_mut().slides.splice(at..at, copies);
        ids
    }

    fn remove_slides(&mut self, chosen: &[u64]) {
        let first = self.d().slides.iter().position(|s| chosen.contains(&s.id)).unwrap_or(0);
        self.d_mut().slides.retain(|s| !chosen.contains(&s.id));
        if self.d().slides.is_empty() {
            self.d_mut().slides.push(Slide::default());
        }
        self.page = first.min(self.d().slides.len() - 1);
    }

    pub(super) fn sorter_screen(&mut self, ui: &mut Ui) {
        let Some(mut s) = self.sorter.take() else { return };
        let ctx = ui.ctx().clone();
        let p = pal();
        s.chosen.retain(|id| self.d().slides.iter().any(|x| x.id == *id));
        let mut leave = None;
        let focused = ctx.egui_wants_keyboard_input();
        let key = |mods, k| !focused && ctx.input_mut(|i| i.consume_key(mods, k));
        let mut copy = key(Modifiers::COMMAND, Key::D);
        let mut remove = key(Modifiers::NONE, Key::Delete) || key(Modifiers::NONE, Key::Backspace);
        if key(Modifiers::COMMAND, Key::A) {
            s.chosen = self.d().slides.iter().map(|x| x.id).collect();
        }
        if key(Modifiers::NONE, Key::Enter) {
            leave = Some(self.d().slides.iter().position(|x| s.chosen.contains(&x.id)).unwrap_or(self.page));
        }
        if key(Modifiers::NONE, Key::Escape) {
            leave = Some(self.page);
        }
        egui::Panel::top("sorter-bar").exact_size(56.0).show_separator_line(false).frame(Frame::new().fill(p.canvas).inner_margin(Margin::symmetric(20, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if widgets::button_ex(ui, Some(Icon::ChevronLeft), "Back to the slide", widgets::Kind::Primary, true).clicked() {
                    leave = Some(self.page);
                }
                let n = s.chosen.len();
                ui.label(egui::RichText::new(format!("{n} of {} slides chosen", self.d().slides.len())).size(12.5).color(p.weak));
                copy |= widgets::button_ex(ui, Some(Icon::Copy), "Duplicate", widgets::Kind::Secondary, n > 0).clicked();
                let hidden = self.d().slides.iter().filter(|x| s.chosen.contains(&x.id)).all(|x| x.skip) && n > 0;
                if widgets::button_ex(ui, Some(if hidden { Icon::Eye } else { Icon::EyeOff }), if hidden { "Show" } else { "Hide" }, widgets::Kind::Secondary, n > 0).on_hover_text("Hidden slides are left out while presenting").clicked() {
                    self.d_mut().slides.iter_mut().filter(|x| s.chosen.contains(&x.id)).for_each(|x| x.skip = !hidden);
                }
                remove |= widgets::button_ex(ui, Some(Icon::Trash), "Delete", widgets::Kind::Secondary, n > 0).clicked();
                ui.separator();
                let first = self.d().slides.iter().find(|x| s.chosen.contains(&x.id)).map(|x| x.transition).unwrap_or_default();
                let mut way = first;
                let options: Vec<(Transition, String)> = Transition::ALL.iter().map(|t| (t.0, if t.0 == Transition::None { "No transition".into() } else { t.1.to_string() })).collect();
                ui.add_enabled_ui(n > 0, |ui| {
                    if widgets::select(ui, "sorter-transition", &mut way, &options, 180.0) {
                        self.d_mut().slides.iter_mut().filter(|x| s.chosen.contains(&x.id)).for_each(|x| x.transition = way);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::ZoomIn, "Larger", s.size < 460.0).clicked() {
                        s.size *= 1.25;
                    }
                    if widgets::icon_button(ui, Icon::ZoomOut, "Smaller", s.size > 130.0).clicked() {
                        s.size /= 1.25;
                    }
                });
            });
        });
        if copy && !s.chosen.is_empty() {
            s.chosen = self.copy_slides(&s.chosen);
        }
        if remove && !s.chosen.is_empty() {
            self.remove_slides(&s.chosen);
            s.chosen = vec![self.slide().id];
        }
        egui::CentralPanel::default().frame(Frame::new().fill(p.canvas).inner_margin(Margin { left: 24, right: 14, top: 4, bottom: 0 })).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("sorter").auto_shrink([false, false]).show(ui, |ui| {
                const GAP: f32 = 22.0;
                let room = ui.available_width() - 14.0;
                let columns = ((room + GAP) / (s.size + GAP)).floor().max(1.0) as usize;
                let wide = ((room + GAP) / columns as f32 - GAP).min(s.size * 1.4);
                let ratio = self.d().size[1] / self.d().size[0];
                let high = (wide * ratio).min(520.0);
                let count = self.d().slides.len();
                let (whole, _) = ui.allocate_exact_size(vec2(room, count.div_ceil(columns) as f32 * (high + 44.0) + 20.0), Sense::hover());
                let place = |i: usize| Rect::from_min_size(whole.min + vec2((i % columns) as f32 * (wide + GAP) + 3.0, (i / columns) as f32 * (high + 44.0) + 4.0), vec2(wide - 6.0, high));
                let pointer = ctx.input(|i| i.pointer.latest_pos());
                let mods = ctx.input(|i| i.modifiers);
                for i in 0..count {
                    let rect = place(i);
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let id = self.d().slides[i].id;
                    let response = ui.interact(rect, egui::Id::unique(("sorter", id)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    let on = s.chosen.contains(&id);
                    if response.double_clicked() {
                        leave = Some(i);
                    } else if response.clicked() {
                        if mods.shift {
                            let (a, b) = (s.anchor.min(i), s.anchor.max(i).min(count - 1));
                            s.chosen = self.d().slides[a..=b].iter().map(|x| x.id).collect();
                        } else if mods.command {
                            if on { s.chosen.retain(|x| *x != id) } else { s.chosen.push(id) }
                            s.anchor = i;
                        } else {
                            s.chosen = vec![id];
                            s.anchor = i;
                        }
                        self.page = i;
                    }
                    if response.drag_started() {
                        if !on {
                            s.chosen = vec![id];
                        }
                        s.drag = Some(i);
                    }
                    let faint = on && s.drag.is_some();
                    let t = anim::toggle(&ctx, response.id, response.hovered());
                    let design = self.design.as_ref().expect("open");
                    let slide = &design.slides[i];
                    ui.painter().rect_filled(rect, CornerRadius::same(8), p.surface2);
                    // Tall pages keep their proportions.
                    let inner = Rect::from_center_size(rect.center(), vec2(rect.width().min(rect.height() / ratio), rect.height().min(rect.width() * ratio)));
                    if let Some(texture) = self.paint.thumb(&ctx, slide, design, inner.width().round(), false) {
                        picture(ui, &texture, inner, 8);
                    }
                    if faint || slide.skip {
                        ui.painter().rect_filled(rect, CornerRadius::same(8), Color32::from_black_alpha(120));
                    }
                    ring(ui, rect, 8, if on { 1.6 } else { t * 0.6 });
                    if slide.skip {
                        icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(24.0)), Icon::EyeOff, Color32::WHITE);
                    }
                    let line = pos2(rect.left() + 4.0, rect.bottom() + 16.0);
                    ui.painter().text(line, Align2::LEFT_CENTER, format!("{}", i + 1), theme::bold(12.5), if on { p.accent_text } else { p.text });
                    let mut about = Vec::new();
                    if slide.transition != Transition::None {
                        about.push(Transition::ALL.iter().find(|x| x.0 == slide.transition).map(|x| x.1.to_string()).unwrap_or_default());
                    }
                    if slide.seconds > 0.0 {
                        about.push(format!("{:.0} s", slide.seconds));
                    }
                    ui.painter().text(pos2(rect.right() - 4.0, line.y), Align2::RIGHT_CENTER, about.join(" · "), egui::FontId::proportional(11.5), p.weak);
                }
                if s.drag.is_some()
                    && let Some(at) = pointer
                {
                    // The gap between two slides that is nearest to the pointer.
                    let row = (((at.y - whole.top()) / (high + 44.0)).floor().max(0.0) as usize).min(count.div_ceil(columns) - 1);
                    let column = (((at.x - whole.left()) / (wide + GAP)).round().max(0.0) as usize).min(columns);
                    let to = (row * columns + column).min(count);
                    s.drag = Some(to);
                    let near = place(row * columns);
                    let x = whole.left() + (to - row * columns) as f32 * (wide + GAP) - GAP / 2.0;
                    ui.painter().vline(x.max(whole.left() - 6.0), near.y_range(), Stroke::new(3.0, p.accent));
                    let text = if s.chosen.len() == 1 { "1 slide".to_string() } else { format!("{} slides", s.chosen.len()) };
                    let hand = Rect::from_min_size(at + vec2(14.0, 14.0), vec2(84.0, 28.0));
                    ui.painter().rect_filled(hand, CornerRadius::same(8), p.accent);
                    ui.painter().text(hand.center(), Align2::CENTER_CENTER, text, theme::bold(12.0), p.on_accent);
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    // Long designs scroll along.
                    let edge = ui.clip_rect();
                    let pull = if at.y < edge.top() + 40.0 { 10.0 } else if at.y > edge.bottom() - 40.0 { -10.0 } else { 0.0 };
                    if pull != 0.0 {
                        ui.scroll_with_delta(vec2(0.0, pull));
                    }
                    ctx.request_repaint();
                    if ctx.input(|i| !i.pointer.primary_down()) {
                        self.move_slides(&s.chosen, to);
                        s.drag = None;
                    }
                }
            });
        });
        match leave {
            Some(i) => {
                self.sorter = None;
                self.go_to(i);
                ctx.request_repaint();
            }
            None => self.sorter = Some(s),
        }
    }
}
