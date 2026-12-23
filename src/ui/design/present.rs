//! Showing the slides on the whole screen.

use egui::{Align2, Color32, CornerRadius, CursorIcon, Key, PointerButton, Pos2, Rect, Sense, Ui, ViewportCommand, vec2};

use super::Designer;
use super::paint::Pose;
use crate::design::{Entrance, Item, Slide, Transition, pdf};
use crate::ui::icons::Icon;
use crate::ui::{anim, widgets};

const CHANGE: f64 = 0.45;

pub struct Present {
    /// Slides that are shown, as indexes into the design.
    order: Vec<usize>,
    at: usize,
    from: Option<usize>,
    /// Going back is not animated.
    since: f64,
    began: f64,
    black: bool,
    notes: bool,
    moved: f64,
    was_max: bool,
    was_full: bool,
}

/// Where a layer is, `t` seconds after its slide came in.
fn pose(item: &Item, order: usize, t: f64) -> Pose {
    if item.entrance == Entrance::None || !anim::enabled() {
        return Pose::default();
    }
    let t = ((t - 0.12 - order as f64 * 0.09) / 0.5).clamp(0.0, 1.0) as f32;
    let e = anim::ease_out(t);
    let away = (1.0 - e) * 60.0;
    match item.entrance {
        Entrance::Rise => Pose { alpha: e, shift: vec2(0.0, away), ..Default::default() },
        Entrance::Pan => Pose { alpha: e, shift: vec2(-away * 1.4, 0.0), ..Default::default() },
        Entrance::Pop => Pose { alpha: e, grow: 0.6 + 0.4 * e, ..Default::default() },
        _ => Pose { alpha: e, ..Default::default() },
    }
}

fn last_entrance(slide: &Slide) -> f64 {
    slide.items.iter().filter(|i| i.entrance != Entrance::None).count() as f64 * 0.09 + 0.7
}

impl Designer {
    pub(super) fn start_presenting(&mut self, ctx: &egui::Context) {
        self.finish_typing();
        self.cropping = None;
        self.drag = None;
        let mut order: Vec<usize> = self.d().slides.iter().enumerate().filter(|(_, s)| !s.skip).map(|(i, _)| i).collect();
        if order.is_empty() {
            order.push(self.page);
        }
        let at = order.iter().position(|i| *i >= self.page).unwrap_or(0);
        let (now, was_max, was_full) = ctx.input(|i| (i.time, i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
        self.present = Some(Present { order, at, from: None, since: now, began: now, black: false, notes: false, moved: now, was_max, was_full });
        // Scripted test runs stay off screen.
        if !cfg!(feature = "uidriver") {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
        }
        ctx.request_repaint();
    }

    fn stop_presenting(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.present.take() {
            self.go_to(p.order[p.at.min(p.order.len() - 1)]);
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(p.was_full));
            if p.was_max {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
        }
    }

    pub(super) fn present_screen(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        let response = ui.allocate_rect(screen, Sense::click());
        ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::BLACK);
        let (now, pointer, still) = ctx.input(|i| (i.time, i.pointer.latest_pos(), i.pointer.delta() == egui::Vec2::ZERO));
        let (Some(design), Some(show)) = (&self.design, &mut self.present) else { return };

        let pressed = |keys: &[Key]| ctx.input_mut(|i| keys.iter().any(|k| i.consume_key(egui::Modifiers::NONE, *k)));
        let mut step = 0i32;
        if pressed(&[Key::ArrowRight, Key::ArrowDown, Key::Space, Key::PageDown, Key::Enter, Key::N]) {
            step = 1;
        }
        if pressed(&[Key::ArrowLeft, Key::ArrowUp, Key::PageUp, Key::Backspace, Key::P]) {
            step = -1;
        }
        if pressed(&[Key::Home]) {
            step = -(show.at as i32);
        }
        if pressed(&[Key::End]) {
            step = show.order.len() as i32 - 1 - show.at as i32;
        }
        if pressed(&[Key::B, Key::Period]) {
            show.black = !show.black;
        }
        if pressed(&[Key::S]) {
            show.notes = !show.notes;
        }
        let mut stop = pressed(&[Key::Escape, Key::F5]);
        if !still {
            show.moved = now;
        }

        // The slide fills the screen as far as its proportions allow.
        let size = design.size;
        let scale = (screen.width() / size[0]).min(screen.height() / size[1]);
        let area = Rect::from_center_size(screen.center(), vec2(size[0], size[1]) * scale);
        let slide = &design.slides[show.order[show.at.min(show.order.len() - 1)]];
        let link = pointer.and_then(|p| {
            let q = [(p.x - area.left()) / scale, (p.y - area.top()) / scale];
            slide.items.iter().rev().filter(|i| !i.hidden && !i.link.trim().is_empty()).find(|i| super::canvas::contains(i, q, 0.0)).map(|i| pdf::web_address(&i.link))
        });
        let link = link.filter(|l| ["http://", "https://", "mailto:", "tel:"].iter().any(|s| l.to_lowercase().starts_with(s)));

        // Buttons at the bottom while the mouse moves.
        let bar = anim::value(&ctx, egui::Id::unique("present-bar"), if now - show.moved < 2.2 { 1.0 } else { 0.0 }, 0.25);
        let mut over_bar = false;
        if bar > 0.01 {
            let total = show.order.len();
            let shown = egui::Area::new(egui::Id::unique("present-bar-area")).order(egui::Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -22.0)).show(&ctx, |ui| {
                ui.multiply_opacity(bar);
                egui::Frame::new().fill(crate::ui::theme::pal().surface).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if widgets::icon_button(ui, Icon::ChevronLeft, "Back", show.at > 0).clicked() {
                            step = -1;
                        }
                        ui.label(egui::RichText::new(format!("{} / {total}", show.at + 1)).size(13.0));
                        if widgets::icon_button(ui, Icon::ChevronRight, "Next (Space)", show.at + 1 < total).clicked() {
                            step = 1;
                        }
                        if widgets::icon_toggle(ui, Icon::Note, "Your notes (S)", show.notes).clicked() {
                            show.notes = !show.notes;
                        }
                        if widgets::icon_toggle(ui, Icon::Moon, "Black screen (B)", show.black).clicked() {
                            show.black = !show.black;
                        }
                        let seconds = (now - show.began) as u64;
                        ui.label(egui::RichText::new(format!("{}:{:02}", seconds / 60, seconds % 60)).size(12.5).color(crate::ui::theme::pal().weak));
                        if widgets::icon_button(ui, Icon::Close, "End (Esc)", true).clicked() {
                            stop = true;
                        }
                    });
                });
            });
            over_bar = pointer.is_some_and(|p| shown.response.rect.contains(p));
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if response.clicked() && !over_bar {
            match &link {
                Some(address) => _ = open::that_detached(address),
                None => step = 1,
            }
        }
        if response.clicked_by(PointerButton::Secondary) {
            step = -1;
        }
        if step != 0 {
            let to = show.at as i32 + step;
            if show.black {
                show.black = false;
            } else if to >= show.order.len() as i32 {
                stop = true;
            } else if to >= 0 {
                // Forwards slides come in with their transition, backwards they are just there.
                show.from = (step > 0).then_some(show.at);
                show.at = to as usize;
                show.since = if step > 0 { now } else { now - 100.0 };
            }
        }
        if stop {
            return self.stop_presenting(&ctx);
        }
        ctx.set_cursor_icon(if bar < 0.01 { CursorIcon::None } else if link.is_some() { CursorIcon::PointingHand } else { CursorIcon::Default });
        if show.black {
            return;
        }

        let slide = &design.slides[show.order[show.at]];
        let age = now - show.since;
        let transition = if anim::enabled() { slide.transition } else { Transition::None };
        let t = if show.from.is_none() || transition == Transition::None { 1.0 } else { anim::ease_in_out((age / CHANGE).min(1.0) as f32) };
        let painter = ui.painter().with_clip_rect(area);
        let origin = |shift: egui::Vec2| -> Pos2 { area.min + shift };
        let done = Color32::WHITE;
        let entrance = |entered: f64| {
            let order: std::collections::HashMap<u64, usize> = slide.items.iter().filter(|i| i.entrance != Entrance::None).enumerate().map(|(n, i)| (i.id, n)).collect();
            move |i: &Item| pose(i, order.get(&i.id).copied().unwrap_or(0), entered)
        };
        let old = show.from.filter(|_| t < 1.0).map(|i| &design.slides[show.order[i]]);
        let entered = if transition == Transition::None { age } else { age - CHANGE * 0.6 };
        let still = |_: &Item| Pose::default();
        if let Some(old) = old {
            let shift = if transition == Transition::Push { vec2(-area.width() * t, 0.0) } else { egui::Vec2::ZERO };
            self.paint.slide(&painter, old, design, origin(shift), scale, done, still);
        }
        let (shift, tint) = match transition {
            _ if t >= 1.0 => (egui::Vec2::ZERO, done),
            Transition::Fade => (egui::Vec2::ZERO, done.gamma_multiply(t)),
            Transition::Slide | Transition::Push => (vec2(area.width() * (1.0 - t), 0.0), done),
            _ => (egui::Vec2::ZERO, done.gamma_multiply(t)),
        };
        if transition == Transition::Zoom && t < 1.0 {
            let k = 0.85 + 0.15 * t;
            let rect = Rect::from_center_size(area.center(), area.size() * k);
            self.paint.hold = true;
            self.paint.slide(&painter, slide, design, rect.min, scale * k, tint, entrance(entered));
            self.paint.hold = false;
        } else {
            self.paint.slide(&painter, slide, design, origin(shift), scale, tint, entrance(entered));
        }
        // The next slide is made ready, so that it appears at once.
        if t >= 1.0 && age > last_entrance(slide) {
            if let Some(next) = show.order.get(show.at + 1) {
                self.paint.slide(&painter.with_clip_rect(Rect::NOTHING), &design.slides[*next], design, area.min, scale, done, still);
            }
        } else {
            ctx.request_repaint();
        }
        if show.notes {
            let text = if slide.notes.trim().is_empty() { "No notes for this slide." } else { slide.notes.trim() };
            egui::Area::new(egui::Id::unique("present-notes")).order(egui::Order::Foreground).anchor(Align2::LEFT_BOTTOM, vec2(22.0, -22.0)).show(&ctx, |ui| {
                egui::Frame::new().fill(Color32::from_rgba_unmultiplied(38, 38, 46, 245)).stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(60))).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    ui.set_max_width((screen.width() * 0.32).max(260.0));
                    ui.label(egui::RichText::new(text).size(16.0).color(Color32::WHITE));
                });
            });
        }
    }
}
