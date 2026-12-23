//! The row of slides below the canvas.

use egui::{Align2, Color32, CornerRadius, Frame, Margin, Rect, Sense, Stroke, Ui, Vec2, vec2};

use super::Designer;
use super::panels::{picture, ring};
use crate::design::templates::{Layout, slide_for};
use crate::ui::app::App;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, pal};
use crate::ui::{anim, widgets};

const HIGH: f32 = 74.0;

impl Designer {
    pub(super) fn slide_strip(&mut self, ui: &mut Ui, _app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        let size = self.d().size;
        let wide = (HIGH * size[0] / size[1]).clamp(40.0, 190.0);
        let high = wide * size[1] / size[0];
        let step = wide + 12.0;
        egui::Panel::bottom("design-strip").exact_size(124.0).show_separator_line(false).frame(Frame::new().fill(p.panel).inner_margin(Margin { left: 14, right: 14, top: 12, bottom: 0 })).show(ui, |ui| {
            let line = ui.max_rect();
            ui.painter().hline(line.x_range().expand(14.0), line.top() - 11.5, Stroke::new(1.0, p.border));
            let count = self.d().slides.len();
            let busy = self.drag.is_some() || self.typing.is_some() || ctx.input(|i| i.pointer.any_down());
            let mut open = None;
            let mut command: Option<(usize, &'static str)> = None;
            egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt("design-strip").show(ui, |ui| {
                let (row, _) = ui.allocate_exact_size(vec2(count as f32 * step + wide.min(120.0) + 20.0, HIGH + 26.0), Sense::hover());
                let pointer = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
                // Where the dragged slide would land.
                let target = self.strip_drag.map(|(_, grip)| (((pointer.x - grip - row.left()) / step).round().max(0.0) as usize).min(count - 1));
                for i in 0..count {
                    let id = self.d().slides[i].id;
                    let place = match (self.strip_drag, target) {
                        (Some((from, _)), Some(to)) if i != from => {
                            if from < i && i <= to { i - 1 } else if to <= i && i < from { i + 1 } else { i }
                        }
                        _ => i,
                    };
                    let x = anim::value(&ctx, egui::Id::unique(("strip", id)), place as f32, 0.14) * step;
                    let held = self.strip_drag.is_some_and(|d| d.0 == i);
                    let left = if held { pointer.x - self.strip_drag.map(|d| d.1).unwrap_or(0.0) } else { row.left() + 3.0 + x };
                    let rect = Rect::from_min_size(egui::pos2(left, row.top() + 3.0 + (HIGH - high) / 2.0), vec2(wide, high));
                    let response = ui.interact(rect.expand2(vec2(3.0, 0.0)), egui::Id::unique(("strip-slide", id)), Sense::click_and_drag());
                    if held {
                        continue;
                    }
                    self.strip_tile(ui, i, rect, &response, busy, wide);
                    if response.clicked() {
                        open = Some(i);
                    }
                    if response.drag_started() && count > 1 {
                        let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(pointer);
                        self.finish_typing();
                        self.strip_drag = Some((i, from.x - rect.left()));
                    }
                    response.context_menu(|ui| {
                        widgets::menu_setup(ui, 220.0);
                        let skip = self.d().slides[i].skip;
                        for (icon, label, what, on) in [
                            (Icon::Plus, "Add a slide after this", "add", true),
                            (Icon::Copy, "Duplicate", "copy", true),
                            (Icon::ArrowUp, "Move to the start", "first", i > 0),
                            (Icon::ArrowDown, "Move to the end", "last", i + 1 < count),
                            (if skip { Icon::Eye } else { Icon::EyeOff }, if skip { "Show while presenting" } else { "Hide while presenting" }, "skip", true),
                            (Icon::Trash, "Delete", "delete", true),
                        ] {
                            if widgets::command(ui, icon, label, "", on) {
                                command = Some((i, what));
                            }
                        }
                    });
                }
                if let (Some((from, _)), Some(to)) = (self.strip_drag, target) {
                    // The slide in the hand is drawn last, above the others.
                    let rect = Rect::from_min_size(egui::pos2(pointer.x - self.strip_drag.map(|d| d.1).unwrap_or(0.0), row.top() + (HIGH - high) / 2.0 - 2.0), vec2(wide, high));
                    ui.painter().rect_filled(rect.expand(3.0).translate(vec2(0.0, 4.0)), CornerRadius::same(9), Color32::from_black_alpha(60));
                    let response = ui.interact(rect, egui::Id::unique("strip-held"), Sense::hover());
                    self.strip_tile(ui, from, rect, &response, true, wide);
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    ctx.request_repaint();
                    if ctx.input(|i| !i.pointer.primary_down()) {
                        self.strip_drag = None;
                        let current = self.slide().id;
                        let slide = self.d_mut().slides.remove(from);
                        self.d_mut().slides.insert(to, slide);
                        self.page = self.d().slides.iter().position(|s| s.id == current).unwrap_or(0);
                    }
                }
                let plus = Rect::from_min_size(egui::pos2(row.left() + 3.0 + count as f32 * step, row.top() + 3.0 + (HIGH - high.min(HIGH)) / 2.0), vec2(wide.min(110.0), high));
                let response = ui.interact(plus, egui::Id::unique("strip-add"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Add a slide (Ctrl+M). Layouts are under Templates.");
                let t = anim::toggle(&ctx, response.id, response.hovered());
                ui.painter().rect(plus, CornerRadius::same(8), theme::mix(p.surface2, p.accent_soft, t), Stroke::new(1.0, theme::mix(p.border, p.accent, t)), egui::StrokeKind::Inside);
                icons::paint(ui.painter(), Rect::from_center_size(plus.center(), Vec2::splat(20.0)), Icon::Plus, theme::mix(p.soft, p.accent_text, t));
                if response.clicked() {
                    command = Some((count - 1, "add"));
                }
            });
            if let Some(i) = open {
                self.go_to(i);
            }
            let Some((i, what)) = command else { return };
            self.finish_typing();
            match what {
                "add" => {
                    self.go_to(i);
                    let slide = slide_for(Layout::Blank, self.d());
                    self.add_slide(slide);
                    self.section = super::Section::Templates;
                    self.layouts = true;
                }
                "copy" => {
                    self.go_to(i);
                    let copy = self.slide().duplicate();
                    self.add_slide(copy);
                }
                "first" | "last" => {
                    let slide = self.d_mut().slides.remove(i);
                    let to = if what == "first" { 0 } else { count - 1 };
                    self.d_mut().slides.insert(to, slide);
                    self.selection.clear();
                    self.page = to;
                }
                "skip" => {
                    let s = &mut self.d_mut().slides[i];
                    s.skip = !s.skip;
                }
                _ => self.delete_slide(i),
            }
        });
    }

    fn strip_tile(&mut self, ui: &mut Ui, i: usize, rect: Rect, response: &egui::Response, busy: bool, wide: f32) {
        let p = pal();
        let on = i == self.page;
        let t = anim::toggle(ui.ctx(), response.id, response.hovered());
        let design = self.design.as_ref().expect("open");
        let slide = &design.slides[i];
        ui.painter().rect_filled(rect, CornerRadius::same(6), p.surface2);
        if let Some(texture) = self.paint.thumb(ui.ctx(), slide, design, wide, busy && !on || self.drag.is_some()) {
            picture(ui, &texture, rect, 6);
        }
        ring(ui, rect, 6, if on { 1.0 } else { t * 0.6 });
        if slide.skip {
            ui.painter().rect_filled(rect, CornerRadius::same(6), Color32::from_black_alpha(130));
            icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(20.0)), Icon::EyeOff, Color32::WHITE);
        }
        ui.painter().text(egui::pos2(rect.center().x, ui.max_rect().top() + HIGH + 16.0), Align2::CENTER_CENTER, format!("{}", i + 1), if on { theme::bold(11.5) } else { egui::FontId::proportional(11.5) }, if on { p.accent_text } else { p.weak });
    }
}
