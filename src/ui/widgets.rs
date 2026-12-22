//! Reusable UI building blocks in PDF Studio's visual language.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetText, pos2, vec2};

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
    ui.add_space(4.0);
    ui.label(RichText::new(text.to_uppercase()).font(theme::heavy(10.5)).extra_letter_spacing(1.0).color(pal().weak));
    ui.add_space(2.0);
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

/// A button with an optional leading icon.
pub fn button_ex(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool) -> Response {
    let height = ui.spacing().interact_size.y.max(30.0) + 6.0;
    button_sized(ui, icon, text, kind, enabled, height, None)
}

/// Large call-to-action, with an optional keyboard hint chip.
pub fn button_large(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool, hint: Option<&str>) -> Response {
    let height = ui.spacing().interact_size.y.max(30.0) + 14.0;
    button_sized(ui, icon, text, kind, enabled, height, hint)
}

fn button_sized(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool, height: f32, hint: Option<&str>) -> Response {
    let p = pal();
    let font = theme::bold(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    let icon_w = if icon.is_some() { 17.0 + if text.is_empty() { 0.0 } else { 8.0 } } else { 0.0 };
    let pad = ui.spacing().button_padding.x + 3.0;
    let hint_galley = hint.map(|h| ui.painter().layout_no_wrap(h.to_string(), theme::bold(11.0), Color32::WHITE));
    let hint_w = hint_galley.as_ref().map(|g| g.size().x + 20.0).unwrap_or(0.0);
    let width = galley.size().x + icon_w + pad * 2.0 + hint_w;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let (mut fill, mut stroke, mut fg) = match kind {
        Kind::Primary => (if hovered { p.accent_hover } else { p.accent }, Stroke::NONE, Color32::WHITE),
        Kind::Secondary => (if hovered { p.btn_hover } else { p.btn }, Stroke::new(1.0, p.btn_border), p.text),
        Kind::Ghost => (if hovered { p.surface2 } else { Color32::TRANSPARENT }, Stroke::NONE, if hovered { p.text } else { p.soft }),
        Kind::Danger => (if hovered { p.danger.gamma_multiply(0.88) } else { p.danger }, Stroke::NONE, Color32::WHITE),
    };
    if !enabled {
        fill = if kind == Kind::Ghost { Color32::TRANSPARENT } else { p.surface2 };
        stroke = if kind == Kind::Ghost { Stroke::NONE } else { Stroke::new(1.0, p.border) };
        fg = p.weak.gamma_multiply(0.7);
    }
    let rect = if pressed { rect.translate(vec2(0.0, 0.5)) } else { rect };
    let radius = CornerRadius::same(10);
    if enabled && !pressed && matches!(kind, Kind::Primary | Kind::Danger) {
        let glow = egui::Shadow { offset: [0, 4], blur: 12, spread: 0, color: fill.gamma_multiply(if hovered { 0.5 } else { 0.36 }) };
        ui.painter().add(glow.as_shape(rect, radius));
    }
    ui.painter().rect(rect, radius, fill, stroke, StrokeKind::Inside);
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), CornerRadius::same(12), Stroke::new(2.0, p.accent_text), StrokeKind::Outside);
    }
    let mut x = rect.left() + pad;
    if let Some(icon) = icon {
        let r = Rect::from_center_size(pos2(x + 8.5, rect.center().y), Vec2::splat(16.0));
        icons::paint(ui.painter(), r, icon, fg);
        x += icon_w;
    }
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let text_width = galley.size().x;
    ui.painter().galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    if let Some(hint) = hint {
        let g = ui.painter().layout_no_wrap(hint.to_string(), theme::bold(11.0), fg);
        let chip = Rect::from_min_size(pos2(x + text_width + 10.0, rect.center().y - 10.0), vec2(g.size().x + 10.0, 20.0));
        ui.painter().rect_filled(chip, CornerRadius::same(6), Color32::from_white_alpha(if kind == Kind::Primary { 45 } else { 12 }));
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
    icon_button_sized(ui, icon, tooltip, enabled, false, 32.0)
}

pub fn icon_toggle(ui: &mut Ui, icon: Icon, tooltip: &str, active: bool) -> Response {
    icon_button_sized(ui, icon, tooltip, true, active, 34.0)
}

pub fn icon_button_sized(ui: &mut Ui, icon: Icon, tooltip: &str, enabled: bool, active: bool, size: f32) -> Response {
    let p = pal();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && response.hovered();
    let fill = if active {
        p.accent_soft
    } else if hovered {
        p.surface2
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(rect, CornerRadius::same(8), fill, if active { Stroke::new(1.0, p.accent.gamma_multiply(0.6)) } else { Stroke::NONE }, StrokeKind::Inside);
    let color = if !enabled {
        p.weak.gamma_multiply(0.45)
    } else if active {
        p.accent_text
    } else {
        p.text
    };
    icons::paint(ui.painter(), rect.shrink(size * 0.24), icon, color);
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
    let t = ui.ctx().animate_bool_responsive(response.id, hovered);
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
    if hovered {
        ui.painter().rect_filled(arrow, CornerRadius::same(7), p.accent_soft);
    }
    icons::paint(ui.painter(), arrow.shrink(5.0), Icon::ArrowUpRight, if hovered { p.accent_text } else { p.weak.gamma_multiply(0.7) });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// iOS-style switch with a title and an optional hint underneath.
pub fn toggle_row(ui: &mut Ui, value: &mut bool, title: &str, hint: &str) -> Response {
    let p = pal();
    let mut response = ui
        .horizontal(|ui| {
            let (rect, mut response) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
            if response.clicked() {
                *value = !*value;
                response.mark_changed();
            }
            let t = ui.ctx().animate_bool_responsive(response.id, *value);
            let fill = if *value { p.accent } else { p.surface2 };
            ui.painter().rect(rect, CornerRadius::same(11), fill, Stroke::new(1.0, if *value { p.accent } else { p.border }), StrokeKind::Inside);
            let knob_x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
            ui.painter().circle_filled(pos2(knob_x, rect.center().y), 8.0, Color32::WHITE);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let title_response = ui.add(egui::Label::new(RichText::new(title).font(theme::bold(13.0))).sense(Sense::click()));
                if title_response.clicked() {
                    *value = !*value;
                }
                if !hint.is_empty() {
                    small(ui, hint);
                }
            });
            response
        })
        .inner;
    if response.changed() {
        response.mark_changed();
    }
    response
}

/// Checkbox-like option row.
pub fn check_row(ui: &mut Ui, value: &mut bool, title: &str, hint: &str) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        ui.checkbox(value, "");
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            if ui.add(egui::Label::new(RichText::new(title).font(theme::bold(13.0))).sense(Sense::click())).clicked() {
                *value = !*value;
            }
            if !hint.is_empty() {
                small(ui, hint);
            }
        });
    });
    before != *value
}

/// Segmented control.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let p = pal();
    let mut changed = false;
    Frame::new().fill(p.surface2).corner_radius(CornerRadius::same(9)).inner_margin(Margin::same(3)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (option, label) in options {
                let selected = *value == *option;
                let galley = ui.painter().layout_no_wrap(label.to_string(), theme::bold(12.5), p.text);
                let size = vec2(galley.size().x + 22.0, 26.0);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                if selected {
                    ui.painter().rect(rect, CornerRadius::same(7), p.surface, Stroke::new(1.0, p.border), StrokeKind::Inside);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(7), p.surface.gamma_multiply(0.5));
                }
                let color = if selected { p.accent_text } else { p.weak };
                let galley = ui.painter().layout_no_wrap(label.to_string(), theme::bold(12.5), color);
                ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
                if response.clicked() && !selected {
                    *value = *option;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// ComboBox over a list of (value, label).
pub fn select<T: PartialEq + Clone>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut T, options: &[(T, String)], width: f32) -> bool {
    let current = options.iter().find(|(v, _)| v == value).map(|(_, l)| l.clone()).unwrap_or_default();
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).selected_text(current).width(width).show_ui(ui, |ui| {
        for (option, label) in options {
            if ui.selectable_label(option == value, label).clicked() && option != value {
                *value = option.clone();
                changed = true;
            }
        }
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

pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(width).margin(Margin::symmetric(8, 6)))
}

pub fn password_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).password(true).desired_width(width).margin(Margin::symmetric(8, 6)))
}

/// A soft informational note with an icon.
pub fn note(ui: &mut Ui, icon: Icon, text: &str, tone: Color32) {
    let p = pal();
    Frame::new().fill(tone.gamma_multiply(if p.dark { 0.18 } else { 0.09 })).corner_radius(CornerRadius::same(9)).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            icons::icon(ui, icon, 16.0, tone);
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.text)).wrap());
        });
    });
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let p = pal();
    Frame::new()
        .fill(color.gamma_multiply(if p.dark { 0.25 } else { 0.12 }))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).font(theme::bold(11.0)).color(color));
        })
        .response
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
    let hovered = response.hovered() || active;
    ui.painter().rect_filled(rect, CornerRadius::same(12), if hovered { p.accent_soft } else { p.surface2 });
    dashed_rect(ui, rect, if hovered { p.accent } else { p.border.gamma_multiply(1.6) });
    let center = rect.center();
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
    let row = (ui.spacing().interact_size.y + 6.0).max(30.0);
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
    let height = ui.spacing().interact_size.y.max(30.0);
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
    let (rect, _) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), p.surface2);
    let mut fill = rect;
    fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, CornerRadius::same(3), p.accent);
}

pub fn wt(text: &str) -> WidgetText {
    WidgetText::from(text)
}

pub fn color_edit(ui: &mut Ui, rgb: &mut [u8; 3]) -> bool {
    let mut c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let changed = egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed();
    if changed {
        *rgb = [c.r(), c.g(), c.b()];
    }
    changed
}
