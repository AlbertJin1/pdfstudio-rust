//! Reusable UI building blocks in PDF Studio's visual language.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetText, pos2, vec2};

use super::anim;
use super::icons::{self, Icon};
use super::theme::{self, pal};

pub fn card_frame() -> Frame {
    let p = pal();
    Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(16))
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame().show(ui, add).inner
}

pub fn subtle_frame() -> Frame {
    let p = pal();
    Frame::new().fill(p.surface2).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(12))
}

pub fn eyebrow(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).font(theme::heavy(11.0)).extra_letter_spacing(1.2).color(pal().accent_text));
}

pub fn section_label(ui: &mut Ui, text: &str) {
    // In a row the space would push the caption sideways.
    let stacked = ui.layout().is_vertical();
    ui.add_space(if stacked { 4.0 } else { 0.0 });
    ui.label(RichText::new(text.to_uppercase()).font(theme::heavy(10.5)).extra_letter_spacing(1.0).color(pal().weak));
    ui.add_space(if stacked { 2.0 } else { 0.0 });
}

pub fn title(ui: &mut Ui, text: &str, size: f32) {
    ui.label(RichText::new(text).font(theme::bold(size)).color(pal().text));
}

pub fn weak(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(RichText::new(text.into()).color(pal().weak))
}

pub fn small(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(RichText::new(text.into()).size(11.5).color(pal().weak))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// Buttons, fields, lists and switches on one line all have this height.
pub fn control_height(ui: &Ui) -> f32 {
    ui.spacing().interact_size.y
}

/// A button with an optional leading icon.
pub fn button_ex(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool) -> Response {
    let height = control_height(ui);
    button_sized(ui, icon, text, kind, enabled, height, None)
}

/// Large call-to-action, with an optional keyboard hint chip.
pub fn button_large(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool, hint: Option<&str>) -> Response {
    let height = control_height(ui) + 10.0;
    button_sized(ui, icon, text, kind, enabled, height, hint)
}

/// A button that fills the given width, with its content in the middle.
pub fn button_wide(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool, width: f32) -> Response {
    let height = control_height(ui);
    button_of(ui, icon, text, kind, enabled, height, None, Some(width))
}

/// Buttons sharing a row in equal parts. Returns the one that was clicked.
pub fn button_row(ui: &mut Ui, buttons: &[(Option<Icon>, &str, Kind, bool)]) -> Option<usize> {
    let gap = 8.0;
    let width = ((ui.available_width() - gap * (buttons.len() - 1) as f32) / buttons.len() as f32).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let clicked: Vec<bool> = buttons.iter().map(|(icon, text, kind, enabled)| button_wide(ui, *icon, text, *kind, *enabled, width).clicked()).collect();
        clicked.iter().position(|c| *c)
    })
    .inner
}

fn button_sized(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool, height: f32, hint: Option<&str>) -> Response {
    button_of(ui, icon, text, kind, enabled, height, hint, None)
}

#[allow(clippy::too_many_arguments)]
fn button_of(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool, height: f32, hint: Option<&str>, fill_width: Option<f32>) -> Response {
    let p = pal();
    let font = theme::bold(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    let icon_w = if icon.is_some() { 16.0 + if text.is_empty() { 0.0 } else { 8.0 } } else { 0.0 };
    let pad = ui.spacing().button_padding.x + 3.0;
    let hint_galley = hint.map(|h| ui.painter().layout_no_wrap(h.to_string(), theme::bold(11.0), Color32::WHITE));
    let hint_w = hint_galley.as_ref().map(|g| g.size().x + 20.0).unwrap_or(0.0);
    let content = galley.size().x + icon_w + hint_w;
    let width = fill_width.unwrap_or(content + pad * 2.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), if enabled { Sense::click() } else { Sense::hover() });
    let t = anim::toggle(ui.ctx(), response.id, enabled && response.hovered());
    let press = anim::toggle(ui.ctx(), response.id.with("press"), enabled && response.is_pointer_button_down_on());
    let (mut fill, mut stroke, mut fg) = match kind {
        Kind::Primary => (anim::blend(p.accent, p.accent_hover, t), Stroke::NONE, p.on_accent),
        Kind::Secondary => (anim::blend(p.btn, p.btn_hover, t), Stroke::new(1.0, theme::mix(p.btn_border, p.accent_text, 0.35 * t)), p.text),
        Kind::Ghost => (p.surface2.gamma_multiply(t), Stroke::NONE, anim::blend(p.soft, p.text, t)),
        Kind::Danger => (anim::blend(p.danger, theme::mix(p.danger, Color32::BLACK, 0.12), t), Stroke::NONE, theme::ink_on(p.danger)),
    };
    if !enabled {
        fill = if kind == Kind::Ghost { Color32::TRANSPARENT } else { p.surface2 };
        stroke = if kind == Kind::Ghost { Stroke::NONE } else { Stroke::new(1.0, p.border) };
        fg = p.weak.gamma_multiply(0.7);
    }
    // Buttons give a little under the pointer.
    let rect = rect.shrink(1.2 * press);
    let radius = CornerRadius::same(10);
    if enabled && matches!(kind, Kind::Primary | Kind::Danger) {
        let glow = egui::Shadow { offset: [0, 4], blur: 12, spread: 0, color: fill.gamma_multiply((0.36 + 0.16 * t) * (1.0 - press)) };
        ui.painter().add(glow.as_shape(rect, radius));
    }
    ui.painter().rect(rect, radius, fill, stroke, StrokeKind::Inside);
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), CornerRadius::same(12), Stroke::new(2.0, p.accent_text), StrokeKind::Outside);
    }
    let mut x = (rect.center().x - content / 2.0).max(rect.left() + 4.0);
    if let Some(icon) = icon {
        let r = Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0));
        icons::paint(ui.painter(), r, icon, fg);
        x += icon_w;
    }
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let text_width = galley.size().x;
    ui.painter().galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    if let Some(hint) = hint {
        let g = ui.painter().layout_no_wrap(hint.to_string(), theme::bold(11.0), fg);
        let chip = Rect::from_min_size(pos2(x + text_width + 10.0, rect.center().y - 10.0), vec2(g.size().x + 10.0, 20.0));
        ui.painter().rect_filled(chip, CornerRadius::same(6), fg.gamma_multiply(if kind == Kind::Primary { 0.2 } else { 0.1 }));
        ui.painter().galley(chip.center() - g.size() / 2.0, g, fg);
    }
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

pub fn primary(ui: &mut Ui, icon: Icon, text: &str) -> Response {
    button_ex(ui, Some(icon), text, Kind::Primary, true)
}

pub fn secondary(ui: &mut Ui, icon: Icon, text: &str) -> Response {
    button_ex(ui, Some(icon), text, Kind::Secondary, true)
}

pub fn plain(ui: &mut Ui, text: &str) -> Response {
    button_ex(ui, None, text, Kind::Secondary, true)
}

/// Square icon button with a tooltip (shortcut shown in the tooltip when given).
pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, enabled: bool) -> Response {
    icon_button_sized(ui, icon, tooltip, enabled, false, control_height(ui))
}

pub fn icon_toggle(ui: &mut Ui, icon: Icon, tooltip: &str, active: bool) -> Response {
    icon_button_sized(ui, icon, tooltip, true, active, control_height(ui))
}

pub fn icon_button_sized(ui: &mut Ui, icon: Icon, tooltip: &str, enabled: bool, active: bool, size: f32) -> Response {
    let p = pal();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), if enabled { Sense::click() } else { Sense::hover() });
    let t = anim::toggle(ui.ctx(), response.id, enabled && response.hovered());
    let on = anim::toggle(ui.ctx(), response.id.with("on"), active);
    let press = anim::toggle(ui.ctx(), response.id.with("press"), enabled && response.is_pointer_button_down_on());
    let rect = rect.shrink(1.5 * press);
    let fill = anim::blend(p.surface2.gamma_multiply(t), p.accent_soft, on);
    ui.painter().rect(rect, CornerRadius::same(8), fill, Stroke::new(on, p.accent.gamma_multiply(0.6 * on)), StrokeKind::Inside);
    let color = if !enabled {
        p.weak.gamma_multiply(0.45)
    } else {
        theme::mix(theme::mix(p.soft, p.text, t), p.accent_text, on)
    };
    // 16 or 17 points in every size of button, so that neighbouring icons match.
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat((size * 0.53).clamp(11.0, 17.0))), icon, color);
    if response.has_focus() {
        ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.5, p.accent_text), StrokeKind::Inside);
    }
    let response = if tooltip.is_empty() { response } else { response.on_hover_text(tooltip) };
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A clickable feature card used on Home: tinted icon tile, title, description and an arrow.
pub fn tool_card(ui: &mut Ui, icon: Icon, tone: Color32, ink: Color32, title: &str, description: &str, width: f32) -> Response {
    let p = pal();
    let text_width = width - 16.0 - 42.0 - 14.0 - 40.0;
    let desc = ui.painter().layout(description.to_string(), egui::FontId::proportional(12.5), p.weak, text_width);
    let height = (desc.size().y + 58.0).max(96.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hovered = response.hovered();
    let t = anim::toggle(ui.ctx(), response.id, hovered);
    let rect = rect.translate(vec2(0.0, -2.0 * t));
    if t > 0.0 {
        let shadow = egui::Shadow { offset: [0, 8], blur: 22, spread: 0, color: p.accent.gamma_multiply(0.14 * t) };
        ui.painter().add(shadow.as_shape(rect, CornerRadius::same(13)));
    }
    ui.painter().rect(rect, CornerRadius::same(13), p.surface, Stroke::new(1.0, theme::mix(p.border, p.accent_text, 0.45 * t)), StrokeKind::Inside);
    let badge = Rect::from_min_size(rect.min + vec2(16.0, 18.0), Vec2::splat(42.0));
    ui.painter().rect_filled(badge, CornerRadius::same(12), tone);
    icons::paint(ui.painter(), badge.shrink(11.0), icon, ink);
    let x = badge.right() + 14.0;
    let heading = ui.painter().layout_no_wrap(title.to_string(), theme::bold(14.0), p.text);
    ui.painter().galley(pos2(x, rect.top() + 18.0), heading, p.text);
    ui.painter().galley(pos2(x, rect.top() + 41.0), desc, p.weak);
    let arrow = Rect::from_center_size(pos2(rect.right() - 24.0, rect.top() + 27.0), Vec2::splat(24.0));
    ui.painter().rect_filled(arrow, CornerRadius::same(7), p.accent_soft.gamma_multiply(t));
    icons::paint(ui.painter(), arrow.shrink(5.0).translate(vec2(1.0, -1.0) * t), Icon::ArrowUpRight, theme::mix(p.weak, p.accent_text, t));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Setting with its explanation on the left and a switch on the right. The whole row can be clicked.
pub fn toggle_row(ui: &mut Ui, value: &mut bool, title: &str, hint: &str) -> Response {
    const SWITCH: Vec2 = vec2(40.0, 22.0);
    const PAD: f32 = 12.0;
    let p = pal();
    let width = ui.available_width();
    let text_width = (width - SWITCH.x - PAD * 2.0).max(60.0);
    let heading = ui.painter().layout(title.to_string(), theme::bold(13.0), p.text, text_width);
    let detail = (!hint.is_empty()).then(|| ui.painter().layout(hint.to_string(), egui::FontId::proportional(12.0), p.weak, text_width));
    let text_height = heading.size().y + detail.as_ref().map(|g| g.size().y + 1.0).unwrap_or(0.0);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, text_height + 18.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let hover = anim::toggle(ui.ctx(), response.id, response.hovered());
    let on = anim::toggle(ui.ctx(), response.id.with("on"), *value);
    // Lined up with everything else on the page; only the highlight reaches further out.
    ui.painter().rect_filled(rect.expand2(vec2(10.0, 0.0)), CornerRadius::same(10), p.surface2.gamma_multiply(hover));
    let top = rect.center().y - text_height / 2.0;
    let below = top + heading.size().y + 1.0;
    ui.painter().galley(pos2(rect.left(), top), heading, p.text);
    if let Some(detail) = detail {
        ui.painter().galley(pos2(rect.left(), below), detail, p.weak);
    }
    let track = Rect::from_center_size(pos2(rect.right() - SWITCH.x / 2.0, rect.center().y), SWITCH);
    paint_switch(ui, track, on, hover);
    if response.has_focus() {
        ui.painter().rect_stroke(track.expand(2.5), CornerRadius::same(14), Stroke::new(1.5, p.accent_text), StrokeKind::Outside);
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *value, title));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn paint_switch(ui: &Ui, track: Rect, on: f32, hover: f32) {
    let p = pal();
    let off = theme::mix(p.btn_border, p.weak, 0.35 + 0.3 * hover);
    let radius = track.height() / 2.0;
    ui.painter().rect_filled(track, radius, theme::mix(off, theme::mix(p.accent, p.accent_hover, hover), on));
    let x = egui::lerp((track.left() + radius)..=(track.right() - radius), on);
    let knob = pos2(x, track.center().y);
    ui.painter().circle_filled(knob + vec2(0.0, 0.8), radius - 2.6, Color32::from_black_alpha(40));
    ui.painter().circle_filled(knob, radius - 3.0, theme::mix(Color32::WHITE, p.on_accent, on));
}

/// Check box with its label on the same line.
pub fn check(ui: &mut Ui, value: &mut bool, label: &str) -> bool {
    let p = pal();
    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(13.0), p.text);
    let gap = if label.is_empty() { 0.0 } else { 9.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(18.0 + gap + galley.size().x, galley.size().y.max(24.0)), Sense::click());
    if response.clicked() {
        *value = !*value;
    }
    paint_check(ui, &response, Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), Vec2::splat(18.0)), *value);
    ui.painter().galley(pos2(rect.left() + 18.0 + gap, rect.center().y - galley.size().y / 2.0), galley, p.text);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *value, label));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn paint_check(ui: &Ui, response: &Response, tile: Rect, on: bool) {
    let p = pal();
    let t = anim::toggle(ui.ctx(), response.id.with("on"), on);
    let hover = anim::toggle(ui.ctx(), response.id, response.hovered());
    let edge = theme::mix(theme::mix(p.btn_border, p.accent_text, 0.6 * hover), p.accent, t);
    ui.painter().rect(tile, CornerRadius::same(5), theme::mix(p.btn, p.accent, t), Stroke::new(1.2, edge), StrokeKind::Inside);
    if t > 0.0 {
        icons::paint(ui.painter(), Rect::from_center_size(tile.center(), Vec2::splat(12.0 * t)), Icon::Check, p.on_accent);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(tile.expand(2.0), CornerRadius::same(7), Stroke::new(1.5, p.accent_text), StrokeKind::Outside);
    }
}

/// Check box with a title and an optional explanation underneath.
pub fn check_row(ui: &mut Ui, value: &mut bool, title: &str, hint: &str) -> bool {
    let p = pal();
    let width = (ui.available_width() - 28.0).max(60.0);
    let heading = ui.painter().layout(title.to_string(), theme::bold(13.0), p.text, width);
    let detail = (!hint.is_empty()).then(|| ui.painter().layout(hint.to_string(), egui::FontId::proportional(11.5), p.weak, width));
    let first = heading.rows.first().map(|r| r.height()).unwrap_or(18.0);
    let height = heading.size().y + detail.as_ref().map(|g| g.size().y + 2.0).unwrap_or(0.0);
    let text_width = heading.size().x.max(detail.as_ref().map(|g| g.size().x).unwrap_or(0.0));
    let (rect, response) = ui.allocate_exact_size(vec2(28.0 + text_width, height + 4.0), Sense::click());
    if response.clicked() {
        *value = !*value;
    }
    // The box is centred on the first line of the title.
    let top = rect.top() + 2.0;
    paint_check(ui, &response, Rect::from_min_size(pos2(rect.left(), top + first / 2.0 - 9.0), Vec2::splat(18.0)), *value);
    let below = top + heading.size().y + 2.0;
    ui.painter().galley(pos2(rect.left() + 28.0, top), heading, p.text);
    if let Some(detail) = detail {
        ui.painter().galley(pos2(rect.left() + 28.0, below), detail, p.weak);
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *value, title));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// One of several alternatives, as a card with a radio button. `extra` goes to the right.
pub fn choice_row(ui: &mut Ui, selected: bool, title: &str, hint: &str, extra: impl FnOnce(&mut Ui)) -> bool {
    let p = pal();
    let id = ui.next_auto_id().with("choice");
    let on = anim::toggle(ui.ctx(), id.with("on"), selected);
    // Where the card was drawn in the last frame; dialogs move while they open and when they grow.
    let frame_nr = ui.ctx().cumulative_frame_nr();
    let was = ui.data(|d| d.get_temp::<(u64, Rect)>(id.with("place"))).filter(|(n, _)| n + 2 >= frame_nr).map(|(_, r)| r);
    let row = was.map(|r| ui.interact(r, id.with("row"), Sense::click()));
    let hover = anim::toggle(ui.ctx(), id.with("hover"), row.as_ref().is_some_and(|r| r.hovered()));
    let frame = Frame::new()
        .fill(theme::mix(theme::mix(p.surface, p.surface2, 0.5 + 0.5 * hover), p.accent_soft, on))
        .stroke(Stroke::new(1.0 + 0.5 * on, theme::mix(theme::mix(p.border, p.accent_text, 0.4 * hover), p.accent, on)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 9));
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            ui.painter().circle(dot.center(), 8.0, theme::mix(p.btn, p.accent, on), Stroke::new(1.4, theme::mix(p.btn_border, p.accent, on)));
            ui.painter().circle_filled(dot.center(), 3.4 * on, p.on_accent);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(egui::Label::new(RichText::new(title).font(theme::bold(13.0))).selectable(false));
                ui.add(egui::Label::new(RichText::new(hint).size(11.5).color(p.weak)).selectable(false).wrap());
            });
            right_row(ui, extra);
        });
    });
    ui.data_mut(|d| d.insert_temp(id.with("place"), (frame_nr, shown.response.rect)));
    // Registered at last frame's place first, so that controls inside the card stay on top.
    if row.is_none() {
        ui.interact(shown.response.rect, id.with("row"), Sense::click());
        ui.ctx().request_repaint();
    } else if was.is_some_and(|w| w.min.distance(shown.response.rect.min) > 0.5 || (w.size() - shown.response.rect.size()).length() > 0.5) {
        ui.ctx().request_repaint();
    }
    row.is_some_and(|r| r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked())
}

/// Small rounded choice.
pub fn chip(ui: &mut Ui, label: &str, active: bool) -> Response {
    let p = pal();
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::bold(12.0), p.text);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 22.0, control_height(ui).min(28.0)), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    let on = anim::toggle(ui.ctx(), response.id.with("on"), active);
    let fill = theme::mix(theme::mix(p.btn, p.btn_hover, t), p.accent_soft, on);
    ui.painter().rect(rect, CornerRadius::same(8), fill, Stroke::new(1.0, theme::mix(theme::mix(p.btn_border, p.accent_text, 0.4 * t), p.accent, on)), StrokeKind::Inside);
    let ink = theme::mix(p.text, p.accent_text, on);
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::bold(12.0), ink);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row of chips that wraps to the available width. Returns the one that was clicked.
pub fn chips(ui: &mut Ui, options: impl IntoIterator<Item = (String, bool)>) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (i, (label, active)) in options.into_iter().enumerate() {
            if chip(ui, &label, active).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// Name of a setting in a panel, taking the same room in every row so that the controls line up.
pub fn row_label(ui: &mut Ui, text: &str) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(ROW_LABEL, control_height(ui)), Sense::hover());
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(12.5), pal().soft);
    ui.painter().galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, pal().soft);
    rect
}

const ROW_LABEL: f32 = 86.0;

/// Slider with a round thumb. Arrow keys work once it has the focus.
pub fn slider(ui: &mut Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, width: f32) -> bool {
    let p = pal();
    let (low, high) = (*range.start(), *range.end());
    let (rect, response) = ui.allocate_exact_size(vec2(width, control_height(ui)), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), vec2(width - 14.0, 4.0));
    let before = *value;
    if let Some(at) = response.interact_pointer_pos() {
        if response.is_pointer_button_down_on() || response.clicked() {
            *value = low + ((at.x - track.left()) / track.width()).clamp(0.0, 1.0) * (high - low);
            response.request_focus();
        }
    } else if response.has_focus() {
        let step = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as f32 - i.num_presses(egui::Key::ArrowLeft) as f32);
        *value = (*value + step * (high - low) / 100.0).clamp(low, high);
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
    }
    let part = ((*value - low) / (high - low)).clamp(0.0, 1.0);
    let x = egui::lerp(track.x_range(), part);
    let held = response.is_pointer_button_down_on();
    let t = anim::toggle(ui.ctx(), response.id, response.hovered() || held || response.has_focus());
    ui.painter().rect_filled(track, CornerRadius::same(2), theme::mix(p.surface2, p.btn_border, 0.6));
    ui.painter().rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())), CornerRadius::same(2), p.accent);
    let c = pos2(x, track.center().y);
    if t > 0.0 {
        ui.painter().circle_filled(c, 7.0 + 4.0 * t, p.accent.gamma_multiply(0.18 * t));
    }
    ui.painter().circle(c, 6.5, Color32::WHITE, Stroke::new(2.0, p.accent));
    response.widget_info(|| egui::WidgetInfo::slider(true, *value as f64, ""));
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
    *value != before
}

/// Slider with its value next to it, over the available width up to a limit.
pub fn slider_value(ui: &mut Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str, decimals: usize) -> bool {
    const VALUE: f32 = 62.0;
    let before = *value;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let width = (ui.available_width() - VALUE - 6.0).clamp(40.0, 420.0);
        if slider(ui, value, range.clone(), width) {
            let k = 10f32.powi(decimals as i32);
            *value = (*value * k).round() / k;
        }
        ui.add_sized([VALUE, control_height(ui)], egui::DragValue::new(value).range(range).speed(0.5 / 10f32.powi(decimals as i32)).max_decimals(decimals).suffix(suffix));
    });
    *value != before
}

/// Quality in percent.
pub fn quality(ui: &mut Ui, value: &mut u8, range: std::ops::RangeInclusive<u8>) -> bool {
    let mut percent = *value as f32;
    let changed = slider_value(ui, &mut percent, *range.start() as f32..=*range.end() as f32, "%", 0);
    *value = percent.round() as u8;
    changed
}

/// Panel row with a label, a slider that fills the width, the value, and a way back to the normal value.
pub fn slider_row(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, normal: Option<f32>, suffix: &str, decimals: usize) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let tag = row_label(ui, label);
        if let Some(normal) = normal.filter(|n| (*value - n).abs() > 0.004) {
            let spot = Rect::from_center_size(pos2(tag.right() - 9.0, tag.center().y), Vec2::splat(20.0));
            let mut spot = ui.new_child(egui::UiBuilder::new().max_rect(spot));
            if icon_button_sized(&mut spot, Icon::Undo, "Back to normal", true, false, 20.0).clicked() {
                *value = normal;
            }
        } else {
            // The slider keeps its id when the arrow appears, or the click that moved it would count for the arrow.
            ui.skip_ahead_auto_ids(1);
        }
        slider_value(ui, value, range, suffix, decimals);
    });
    *value != before
}

/// Section of a panel with a heading that folds it away.
pub fn fold<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let p = pal();
    let id = ui.make_persistent_id(("fold", title));
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        state.toggle(ui);
    }
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    let ink = theme::mix(p.weak, p.text, t);
    let open = state.openness(ui.ctx());
    let galley = ui.painter().layout_job({
        let mut job = egui::text::LayoutJob::default();
        job.append(&title.to_uppercase(), 0.0, egui::TextFormat { font_id: theme::heavy(10.5), color: ink, extra_letter_spacing: 1.0, ..Default::default() });
        job
    });
    ui.painter().galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, ink);
    // The arrow turns from "closed" to "open".
    let c = pos2(rect.right() - 9.0, rect.center().y);
    let turn = egui::emath::Rot2::from_angle(open * std::f32::consts::FRAC_PI_2);
    let points = [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)].map(|v| c + turn * v);
    ui.painter().add(egui::Shape::line(points.to_vec(), Stroke::new(1.5, ink)));
    let shown = state.show_body_unindented(ui, |ui| {
        let out = add(ui);
        ui.add_space(8.0);
        out
    });
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, p.border));
    shown.map(|r| r.inner)
}

/// Segmented control.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    segments(ui, value, options, None)
}

/// Segmented control that fills the width of its panel.
pub fn segmented_wide<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let width = ui.available_width() - 6.0;
    segments(ui, value, options, Some(width))
}

/// Text cut to a width with an ellipsis.
pub fn elided(ui: &Ui, text: &str, font: egui::FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    ui.painter().layout_job(job)
}

fn segments<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)], fill: Option<f32>) -> bool {
    const EDGE: f32 = 3.0;
    const GAP: f32 = 2.0;
    let p = pal();
    let font = theme::bold(12.5);
    let mut widths: Vec<f32> = options.iter().map(|(_, label)| (ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text).size().x + 24.0).ceil()).collect();
    let gaps = GAP * (options.len() - 1) as f32;
    if let Some(fill) = fill {
        // What is left over is shared out equally; what is missing is taken from every option.
        let spare = (fill - gaps - widths.iter().sum::<f32>()) / options.len() as f32;
        widths.iter_mut().for_each(|w| *w += spare);
    }
    let size = vec2(widths.iter().sum::<f32>() + gaps + 2.0 * EDGE, control_height(ui));
    let (rect, whole) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(9), p.surface2, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let mut left = rect.left() + EDGE;
    let slots: Vec<Rect> = widths
        .iter()
        .map(|w| {
            let slot = Rect::from_min_max(pos2(left, rect.top() + EDGE), pos2(left + w, rect.bottom() - EDGE));
            left += w + GAP;
            slot
        })
        .collect();
    let radius = CornerRadius::same(7);
    if let Some(chosen) = options.iter().position(|(option, _)| *option == *value) {
        // One pill slides between the options. Its place is kept per control and relative to it.
        let pill = whole.id.with("pill");
        let x = anim::value(ui.ctx(), pill, slots[chosen].left() - rect.left(), 0.16);
        let w = anim::value(ui.ctx(), pill.with("width"), slots[chosen].width(), 0.16);
        let spot = Rect::from_min_size(pos2(rect.left() + x, slots[chosen].top()), vec2(w, slots[chosen].height()));
        let fill = if p.dark { theme::mix(p.surface2, p.accent, 0.30) } else { p.surface };
        ui.painter().rect(spot, radius, fill, Stroke::new(1.0, theme::mix(p.btn_border, p.accent, 0.45)), StrokeKind::Inside);
    }
    let mut changed = false;
    for (i, ((option, label), slot)) in options.iter().zip(slots).enumerate() {
        let response = ui.interact(slot, whole.id.with(i), Sense::click());
        let selected = *value == *option;
        let t = anim::toggle(ui.ctx(), response.id, response.hovered() && !selected);
        ui.painter().rect_filled(slot, radius, p.btn_hover.gamma_multiply(t));
        let color = if selected { p.accent_text } else { theme::mix(p.soft, p.text, t) };
        let galley = elided(ui, label, font.clone(), color, slot.width() - 6.0);
        ui.painter().galley(slot.center() - galley.size() / 2.0, galley, color);
        if response.has_focus() {
            ui.painter().rect_stroke(slot, radius, Stroke::new(1.5, p.accent_text), StrokeKind::Inside);
        }
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, *label));
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !selected {
            *value = *option;
            changed = true;
        }
    }
    changed
}

/// Entry of a menu, with an icon.
pub fn menu_item(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    menu_row(ui, Some(icon), label, "", true, false, false)
}

/// Command in a menu, with its shortcut on the right. Closes the menu when it is chosen.
pub fn command(ui: &mut Ui, icon: Icon, label: &str, keys: &str, enabled: bool) -> bool {
    let hit = menu_row(ui, Some(icon), label, keys, enabled, false, matches!(icon, Icon::Trash)).clicked();
    if hit {
        ui.close();
    }
    hit
}

/// One of several values in a list. The current one has a tick.
pub fn option_row(ui: &mut Ui, label: &str, selected: bool) -> bool {
    menu_row(ui, None, label, "", true, selected, false).clicked()
}

fn menu_row(ui: &mut Ui, icon: Option<Icon>, label: &str, keys: &str, enabled: bool, selected: bool, danger: bool) -> Response {
    let p = pal();
    let font = egui::FontId::proportional(13.0);
    let text = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text).size().x;
    let hint = ui.painter().layout_no_wrap(keys.to_string(), egui::FontId::proportional(11.5), p.weak);
    let left = if icon.is_some() { 36.0 } else { 12.0 };
    let right = if !keys.is_empty() { hint.size().x + 28.0 } else if icon.is_none() { 32.0 } else { 14.0 };
    let width = ui.available_width().max(left + text + right);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && (response.hovered() || response.has_focus());
    let strong = if danger { p.danger } else { p.accent_text };
    if hovered || selected {
        let fill = if danger { p.danger.gamma_multiply(0.13) } else if selected { p.accent_soft } else { p.surface2 };
        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
    }
    let fade = if enabled { 1.0 } else { 0.45 };
    let ink = if danger || selected { strong } else { p.text }.gamma_multiply(fade);
    if let Some(icon) = icon {
        let color = if hovered || danger { strong } else { p.soft }.gamma_multiply(fade);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 19.0, rect.center().y), Vec2::splat(16.0)), icon, color);
    }
    let galley = elided(ui, label, font, ink, rect.width() - left - right + 14.0);
    ui.painter().galley(pos2(rect.left() + left, rect.center().y - galley.size().y / 2.0), galley, ink);
    if !keys.is_empty() {
        ui.painter().galley_with_override_text_color(pos2(rect.right() - 12.0 - hint.size().x, rect.center().y - hint.size().y / 2.0), hint, p.weak.gamma_multiply(fade));
    }
    if selected {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(14.0)), Icon::Check, strong);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, enabled, label));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// Sizes a right-click menu. Without a width it would take all the room next to it.
pub fn menu_setup(ui: &mut Ui, width: f32) {
    ui.set_width(width);
    ui.spacing_mut().item_spacing.y = 1.0;
}

/// Row of equally wide icon buttons with a frame, for panels. `true` marks one that is switched on. Returns the clicked one.
pub fn icon_row(ui: &mut Ui, buttons: &[(Icon, &str, bool)]) -> Option<usize> {
    const GAP: f32 = 6.0;
    let p = pal();
    let width = ui.available_width() - 6.0;
    let each = (width - GAP * (buttons.len() - 1) as f32) / buttons.len() as f32;
    let (area, whole) = ui.allocate_exact_size(vec2(width, control_height(ui) + 2.0), Sense::hover());
    let mut clicked = None;
    for (i, (icon, tip, active)) in buttons.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(area.left() + i as f32 * (each + GAP), area.top()), vec2(each, area.height()));
        let response = ui.interact(rect, whole.id.with(i), Sense::click());
        let t = anim::toggle(ui.ctx(), response.id, response.hovered() || response.has_focus());
        let on = anim::toggle(ui.ctx(), response.id.with("on"), *active);
        let edge = theme::mix(theme::mix(p.btn_border, p.accent_text, 0.4 * t), p.accent, on);
        ui.painter().rect(rect, CornerRadius::same(8), theme::mix(theme::mix(p.btn, p.btn_hover, t), p.accent_soft, on), Stroke::new(1.0, edge), StrokeKind::Inside);
        icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(15.0)), *icon, theme::mix(theme::mix(p.soft, p.text, t), p.accent_text, on));
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *active, *tip));
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(*tip).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Thin line between groups of a menu.
pub fn menu_line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    ui.painter().hline(rect.x_range().shrink(6.0), rect.center().y, Stroke::new(1.0, pal().border));
}

/// Button that opens a list: the chosen text and an arrow.
pub fn dropdown(ui: &mut Ui, text: &str, width: f32) -> Response {
    let p = pal();
    let (rect, response) = ui.allocate_exact_size(vec2(width, control_height(ui)), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    ui.painter().rect(rect, CornerRadius::same(9), theme::mix(p.btn, p.btn_hover, t), Stroke::new(1.0, theme::mix(p.btn_border, p.accent_text, 0.5 * t)), StrokeKind::Inside);
    let galley = elided(ui, text, egui::FontId::proportional(13.0), p.text, rect.width() - 36.0);
    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(14.0)), Icon::ChevronDown, p.weak);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// List of (value, label) that opens below its button.
pub fn select<T: PartialEq + Clone>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut T, options: &[(T, String)], width: f32) -> bool {
    let current = options.iter().position(|(v, _)| v == value);
    let button = dropdown(ui, current.map(|i| options[i].1.as_str()).unwrap_or_default(), width);
    let opened = button.clicked();
    let mut changed = false;
    egui::Popup::menu(&button).id(button.id.with(&id)).width(width.max(120.0)).show(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
            for (i, (option, label)) in options.iter().enumerate() {
                let top = ui.cursor().top();
                let chosen = Some(i) == current;
                if option_row(ui, label, chosen) {
                    changed = !chosen;
                    *value = option.clone();
                    ui.close();
                }
                if chosen && opened {
                    ui.scroll_to_rect(Rect::from_min_size(pos2(ui.min_rect().left(), top), vec2(10.0, 30.0)), Some(Align::Center));
                }
            }
        });
    });
    changed
}

/// Labelled form field: label above the control.
pub fn field<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(label).font(theme::bold(12.5)).color(pal().text));
        add(ui)
    })
    .inner
}

/// Text field as high as the buttons next to it.
pub fn edit_line<'t>(ui: &Ui, value: &'t mut String, hint: &str, width: f32) -> egui::TextEdit<'t> {
    let height = control_height(ui);
    let line = ui.text_style_height(&egui::TextStyle::Body);
    let margin = Margin::symmetric(10, ((height - line) / 2.0).floor().max(2.0) as i8);
    egui::TextEdit::singleline(value).hint_text(hint).desired_width(width).margin(margin).min_size(vec2(0.0, height)).align(egui::Align2::LEFT_CENTER)
}

pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let edit = edit_line(ui, value, hint, width);
    ui.add(edit)
}

pub fn password_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let edit = edit_line(ui, value, hint, width).password(true);
    ui.add(edit)
}

/// A soft informational note with an icon.
pub fn note(ui: &mut Ui, icon: Icon, text: &str, tone: Color32) {
    let p = pal();
    Frame::new().fill(tone.gamma_multiply(if p.dark { 0.18 } else { 0.09 })).corner_radius(CornerRadius::same(9)).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.set_min_width(ui.available_width());
            icons::icon(ui, icon, 16.0, tone);
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.text)).wrap());
        });
    });
}

/// Small label of a fixed height, so that it also fits tall toolbar rows.
pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::bold(11.0), color);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(16.0, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(20), color.gamma_multiply(if pal().dark { 0.22 } else { 0.12 }));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, body: &str) {
    let p = pal();
    ui.vertical_centered(|ui| {
        ui.add_space(28.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(18), p.accent_soft);
        icons::paint(ui.painter(), rect.shrink(18.0), icon, p.accent_text);
        ui.add_space(10.0);
        ui.label(RichText::new(title).font(theme::bold(17.0)));
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(body).color(p.weak)).wrap());
        ui.add_space(8.0);
    });
}

/// Dashed drop target. Returns the response so callers can open a picker on click.
pub fn drop_zone(ui: &mut Ui, icon: Icon, title: &str, subtitle: &str, height: f32, active: bool) -> Response {
    let p = pal();
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered() || active);
    ui.painter().rect_filled(rect, CornerRadius::same(12), theme::mix(p.surface2, p.accent_soft, t));
    dashed_rect(ui, rect, theme::mix(p.btn_border, p.accent, t));
    let center = rect.center() - vec2(0.0, 2.0 * t);
    icons::paint(ui.painter(), Rect::from_center_size(center - vec2(0.0, 18.0), Vec2::splat(26.0)), icon, p.accent_text);
    let t = ui.painter().layout_no_wrap(title.to_string(), theme::bold(14.0), p.text);
    ui.painter().galley(pos2(center.x - t.size().x / 2.0, center.y + 4.0), t, p.text);
    let s = ui.painter().layout_no_wrap(subtitle.to_string(), egui::FontId::proportional(12.0), p.weak);
    ui.painter().galley(pos2(center.x - s.size().x / 2.0, center.y + 24.0), s, p.weak);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn dashed_rect(ui: &Ui, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let r = rect.shrink(1.0);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    for w in pts.windows(2) {
        ui.painter().extend(egui::Shape::dashed_line(&[w[0], w[1]], stroke, 7.0, 5.0));
    }
}

/// Header row for dialogs: hero icon + title + description.
pub fn dialog_intro(ui: &mut Ui, icon: Icon, title: &str, body: &str) {
    let p = pal();
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(12), p.accent_soft);
        icons::paint(ui.painter(), rect.shrink(11.0), icon, p.accent_text);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).font(theme::bold(14.0)));
            ui.add(egui::Label::new(RichText::new(body).color(p.weak).size(12.5)).wrap());
        });
    });
}

/// Right-aligned footer row.
/// Dialog action row. When the dialog body is taller than its scroll area the row sticks to the bottom edge,
/// so the primary action never needs scrolling to.
pub fn footer<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal();
    let row = control_height(ui) + 2.0;
    let total = row + 16.0;
    let natural = ui.cursor().top();
    let top = natural.min(ui.clip_rect().bottom() - total - 3.0);
    let (left, width) = (ui.cursor().left(), ui.available_width());
    ui.allocate_space(vec2(width, total));
    let rect = Rect::from_min_size(pos2(left, top), vec2(width, total));
    if top < natural - 0.5 {
        ui.painter().rect_filled(rect.expand2(vec2(3.0, 0.0)).with_max_y(rect.bottom() + 3.0), CornerRadius::ZERO, p.surface);
        // Keeps clicks from reaching the controls scrolled underneath.
        ui.interact(rect, ui.scope_id().with("footer-block"), Sense::click());
    }
    ui.painter().hline(rect.x_range(), rect.top() + 6.0, Stroke::new(1.0, p.border));
    let buttons = Rect::from_min_max(pos2(left, top + 16.0), rect.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(buttons).layout(Layout::right_to_left(Align::Center)));
    add(&mut child)
}

/// A right-aligned row with a bounded height (an unbounded right-to-left layout inside a scroll area would
/// centre its contents in the whole remaining height).
pub fn right_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let height = control_height(ui);
    ui.allocate_ui_with_layout(vec2(ui.available_width(), height), Layout::right_to_left(Align::Center), add).inner
}

pub fn keycap(ui: &mut Ui, keys: &str) {
    let p = pal();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        // " / " separates alternative chords, "+" the keys of one chord.
        for (n, chord) in keys.split(" / ").enumerate() {
            if n > 0 {
                ui.label(RichText::new("/").size(11.0).color(p.weak));
            }
            for key in chord.split('+') {
                Frame::new().fill(p.surface2).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(5)).inner_margin(Margin::symmetric(6, 1)).show(ui, |ui| {
                    ui.label(RichText::new(key.trim()).font(egui::FontId::monospace(11.5)));
                });
            }
        }
    });
}

pub fn progress_bar(ui: &mut Ui, fraction: f32, width: f32) {
    let p = pal();
    let (rect, bar) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), p.surface2);
    let mut fill = rect;
    fill.set_width(rect.width() * anim::value(ui.ctx(), bar.id.with("progress"), fraction.clamp(0.0, 1.0), 0.18));
    ui.painter().rect_filled(fill, CornerRadius::same(3), p.accent);
}

pub fn wt(text: &str) -> WidgetText {
    WidgetText::from(text)
}

/// Shows a colour and opens a picker, with a field for its code (#RRGGBB).
pub fn color_edit(ui: &mut Ui, rgb: &mut [u8; 3]) -> bool {
    let p = pal();
    let height = control_height(ui);
    let (rect, button) = ui.allocate_exact_size(vec2(height + 14.0, height), Sense::click());
    let t = anim::toggle(ui.ctx(), button.id, button.hovered());
    ui.painter().rect(rect, CornerRadius::same(9), theme::mix(p.btn, p.btn_hover, t), Stroke::new(1.0, theme::mix(p.btn_border, p.accent_text, 0.5 * t)), StrokeKind::Inside);
    let before = *rgb;
    let swatch = rect.shrink(5.0);
    ui.painter().rect(swatch, CornerRadius::same(5), theme::rgb(before), Stroke::new(1.0, p.btn_border), StrokeKind::Inside);
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, "Choose a colour"));
    let button = button.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Choose a colour");
    egui::Popup::menu(&button).gap(6.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        Frame::new().inner_margin(Margin::same(6)).show(ui, |ui| color_panel(ui, rgb));
    });
    *rgb != before
}

/// Colour field, hue bar and code.
pub fn color_panel(ui: &mut Ui, rgb: &mut [u8; 3]) {
    use egui::ecolor::{Hsva, HsvaGamma};
    const WIDTH: f32 = 216.0;
    let p = pal();
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing.y = 10.0;
    // Hue and saturation are remembered: grey and black have none of their own.
    let id = ui.scope_id().with("hsv");
    let paint = |h: f32, s: f32, v: f32| Color32::from(HsvaGamma { h, s, v, a: 1.0 });
    let bytes = |c: Color32| [c.r(), c.g(), c.b()];
    let mut hsv = ui.data(|d| d.get_temp::<[f32; 3]>(id)).filter(|c| bytes(paint(c[0], c[1], c[2])) == *rgb).unwrap_or_else(|| {
        let c = HsvaGamma::from(Hsva::from_srgb(*rgb));
        [c.h, c.s, c.v]
    });
    let spot = |ui: &Ui, at: egui::Pos2, fill: Color32| {
        ui.painter().circle(at, 7.0, fill, Stroke::new(2.0, Color32::WHITE));
        ui.painter().circle_stroke(at, 8.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
    };
    let mut changed = false;

    let (field, response) = ui.allocate_exact_size(vec2(WIDTH, 140.0), Sense::click_and_drag());
    if let Some(at) = response.interact_pointer_pos() {
        hsv[1] = ((at.x - field.left()) / field.width()).clamp(0.0, 1.0);
        hsv[2] = 1.0 - ((at.y - field.top()) / field.height()).clamp(0.0, 1.0);
        changed = true;
    }
    let grid = |ui: &Ui, area: Rect, columns: u32, rows: u32, ink: &dyn Fn(f32, f32) -> Color32| {
        let mut mesh = egui::Mesh::default();
        for y in 0..=rows {
            for x in 0..=columns {
                let (u, v) = (x as f32 / columns as f32, y as f32 / rows as f32);
                mesh.colored_vertex(area.lerp_inside(vec2(u, v)), ink(u, v));
                if x < columns && y < rows {
                    let i = y * (columns + 1) + x;
                    mesh.add_triangle(i, i + 1, i + columns + 1);
                    mesh.add_triangle(i + 1, i + columns + 1, i + columns + 2);
                }
            }
        }
        ui.painter().add(egui::Shape::mesh(mesh));
        ui.painter().rect_stroke(area, CornerRadius::ZERO, Stroke::new(1.0, p.btn_border), StrokeKind::Outside);
    };
    grid(ui, field, 12, 12, &|u, v| paint(hsv[0], u, 1.0 - v));
    spot(ui, field.lerp_inside(vec2(hsv[1], 1.0 - hsv[2])), paint(hsv[0], hsv[1], hsv[2]));
    response.on_hover_cursor(egui::CursorIcon::Crosshair);

    let (row, response) = ui.allocate_exact_size(vec2(WIDTH, 18.0), Sense::click_and_drag());
    if let Some(at) = response.interact_pointer_pos() {
        hsv[0] = ((at.x - row.left()) / row.width()).clamp(0.0, 0.999);
        changed = true;
    }
    grid(ui, row.shrink2(vec2(0.0, 4.0)), 36, 1, &|u, _| paint(u, 1.0, 1.0));
    spot(ui, pos2(row.left() + hsv[0] * row.width(), row.center().y), paint(hsv[0], 1.0, 1.0));
    response.on_hover_cursor(egui::CursorIcon::PointingHand);

    if changed {
        *rgb = bytes(paint(hsv[0], hsv[1], hsv[2]));
        ui.data_mut(|d| d.insert_temp(id, hsv));
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("Code").size(12.5).color(p.soft));
        hex_input(ui, rgb);
        let (sample, _) = ui.allocate_exact_size(vec2(ui.available_width(), control_height(ui)), Sense::hover());
        ui.painter().rect(sample, CornerRadius::same(8), theme::rgb(*rgb), Stroke::new(1.0, p.btn_border), StrokeKind::Inside);
    });
}

/// Field for a colour code. What is typed counts as soon as it is a complete code.
pub fn hex_input(ui: &mut Ui, rgb: &mut [u8; 3]) -> bool {
    let id = ui.next_auto_id().with("hex");
    let shown = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or(shown);
    let field = text_input(ui, &mut text, "#RRGGBB", 86.0);
    let parsed = parse_hex(&text);
    if field.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    match parsed {
        Some(c) if field.changed() && c != *rgb => {
            *rgb = c;
            true
        }
        _ => false,
    }
}

/// Reads `#RRGGBB`, `RRGGBB` or `#RGB`.
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits: Vec<u8> = text.trim().trim_start_matches('#').chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    match digits[..] {
        [r, g, b] => Some([r * 17, g * 17, b * 17]),
        [a, b, c, d, e, f] => Some([a * 16 + b, c * 16 + d, e * 16 + f]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn colour_codes() {
        assert_eq!(super::parse_hex("#1F8ac0"), Some([0x1f, 0x8a, 0xc0]));
        assert_eq!(super::parse_hex(" fa0 "), Some([0xff, 0xaa, 0x00]));
        assert_eq!(super::parse_hex("#12345"), None);
        assert_eq!(super::parse_hex("red"), None);
    }
}
