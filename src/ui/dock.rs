//! Side panels: they collapse to a slim strip, and their inner edge can be dragged to change the width.

use egui::{Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use serde::{Deserialize, Serialize};

use super::app::App;
use super::icons::{self, Icon};
use super::theme::{self, pal};
use super::{anim, widgets};
use crate::prefs::Prefs;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Width and visibility of a panel, kept in the preferences.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanelState {
    pub width: f32,
    pub open: bool,
}

/// What a panel asks its owner to draw.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Buttons next to the title, from right to left.
    Actions,
    Body,
}

pub struct Dock {
    pub id: &'static str,
    pub side: Side,
    pub title: String,
    pub icon: Icon,
    pub default: f32,
    pub min: f32,
    pub max: f32,
}

/// Height of the controls in a side panel.
pub const PANEL_CONTROL: f32 = 28.0;
const STRIP: f32 = 40.0;
const HEADER: f32 = 44.0;
/// Room that always stays for the page or photo.
const CENTRE: f32 = 340.0;

impl Dock {
    pub fn state(&self, prefs: &Prefs) -> PanelState {
        let state = prefs.panels.get(self.id).copied().unwrap_or(PanelState { width: self.default, open: true });
        PanelState { width: state.width.clamp(self.min, self.max), open: state.open }
    }

    /// Draws the panel. Returns the new state once it is worth saving.
    pub fn show(&self, ui: &mut Ui, was: PanelState, mut add: impl FnMut(&mut Ui, Part)) -> Option<PanelState> {
        let p = pal();
        let ctx = ui.ctx().clone();
        let id = Id::unique(("dock", self.id));
        let live = id.with("live");
        // While the edge is being dragged the width lives here.
        let mut state = ctx.data(|d| d.get_temp::<PanelState>(live)).unwrap_or(was);
        let most = self.max.min(ui.available_width() - CENTRE).max(self.min);
        let full = state.width.clamp(self.min, most).round();
        let t = anim::toggle(&ctx, id.with("open"), state.open);
        let width = egui::lerp(STRIP..=full, t).round();
        let panel = match self.side {
            Side::Left => egui::Panel::left(self.id),
            Side::Right => egui::Panel::right(self.id),
        };
        let mut save = false;
        let rect = panel
            .exact_size(width)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.panel))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.allocate_rect(rect, Sense::hover());
                if t < 0.5 {
                    save |= self.strip(ui, rect, &mut state, id);
                } else {
                    // Always laid out at full width, and never able to push the panel wider.
                    let inner = match self.side {
                        Side::Left => Rect::from_min_size(rect.min, vec2(full, rect.height())),
                        Side::Right => Rect::from_min_max(pos2(rect.right() - full, rect.top()), rect.max),
                    };
                    ui.set_clip_rect(ui.clip_rect().intersect(rect));
                    let head = Rect::from_min_size(inner.min, vec2(inner.width(), HEADER));
                    let mut header = ui.new_child(UiBuilder::new().id_salt("head").max_rect(head.shrink2(vec2(12.0, 0.0))).layout(Layout::left_to_right(egui::Align::Center)));
                    header.multiply_opacity(t);
                    header.spacing_mut().item_spacing.x = 2.0;
                    header.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let hide = if self.side == Side::Left { Icon::PanelClose } else { Icon::PanelRightClose };
                        if widgets::icon_button_sized(ui, hide, "Collapse this panel", true, false, 28.0).clicked() {
                            state.open = false;
                            save = true;
                        }
                        add(ui, Part::Actions);
                        ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(&self.title).font(theme::bold(13.5)).color(p.text)).truncate().selectable(false));
                        });
                    });
                    ui.painter().hline(head.x_range(), head.bottom() - 0.5, Stroke::new(1.0, p.border));
                    let body = Rect::from_min_max(pos2(inner.left() + 12.0, head.bottom()), pos2(inner.right() - 6.0, inner.bottom()));
                    let mut content = ui.new_child(UiBuilder::new().id_salt("body").max_rect(body).layout(Layout::top_down(egui::Align::Min)));
                    content.set_clip_rect(ui.clip_rect().intersect(body.expand2(vec2(6.0, 0.0))));
                    content.multiply_opacity(t);
                    // Panels are denser than the rest of the window.
                    content.spacing_mut().interact_size.y = PANEL_CONTROL;
                    // Number fields would outgrow the row with the usual padding and end up a pixel lower than their neighbours.
                    content.spacing_mut().button_padding.y = 3.0;
                    add(&mut content, Part::Body);
                }
                rect
            })
            .inner;
        if state.open {
            match edge(ui, id, rect, self.side, &mut state.width, self.min, most, self.default) {
                Edge::Idle => {}
                Edge::Moving => {
                    ctx.data_mut(|d| d.insert_temp(live, state));
                }
                Edge::Released => save = true,
                Edge::Closed => {
                    state = PanelState { width: was.width, open: false };
                    save = true;
                }
            }
        } else {
            ui.painter().vline(inner_x(rect, self.side), rect.y_range(), Stroke::new(1.0, p.border));
        }
        if save {
            ctx.data_mut(|d| d.remove::<PanelState>(live));
        }
        (save && state != was).then_some(state)
    }

    pub fn keep(&self, state: Option<PanelState>, app: &mut App) {
        if let Some(state) = state {
            app.prefs.panels.insert(self.id.into(), state);
            app.save_prefs();
        }
    }

    pub fn toggle(&self, app: &mut App) {
        let state = self.state(&app.prefs);
        self.keep(Some(PanelState { open: !state.open, ..state }), app);
    }

    /// The collapsed panel: click anywhere to bring it back.
    fn strip(&self, ui: &mut Ui, rect: Rect, state: &mut PanelState, id: Id) -> bool {
        let p = pal();
        let response = ui.interact(rect, id.with("strip"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("Show {}", self.title));
        let t = anim::toggle(ui.ctx(), id.with("strip-hover"), response.hovered());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::mix(p.panel, p.accent_soft, t));
        let ink = theme::mix(p.soft, p.accent_text, t);
        let top = pos2(rect.center().x, rect.top() + HEADER / 2.0);
        icons::paint(ui.painter(), Rect::from_center_size(top, vec2(16.0, 16.0)), if self.side == Side::Left { Icon::PanelOpen } else { Icon::PanelRightOpen }, ink);
        icons::paint(ui.painter(), Rect::from_center_size(top + vec2(0.0, 34.0), vec2(16.0, 16.0)), self.icon, ink);
        // The title runs down the strip.
        let galley = ui.painter().layout_no_wrap(self.title.clone(), theme::bold(12.0), ink);
        let at = pos2(rect.center().x + galley.size().y / 2.0, top.y + 56.0);
        ui.painter().add(egui::epaint::TextShape::new(at, galley, ink).with_angle(std::f32::consts::FRAC_PI_2));
        if response.clicked() {
            state.open = true;
            return true;
        }
        false
    }
}

pub enum Edge {
    Idle,
    Moving,
    Released,
    /// Dragged so far in that the panel should collapse.
    Closed,
}

fn inner_x(rect: Rect, side: Side) -> f32 {
    if side == Side::Left { rect.right() - 0.5 } else { rect.left() + 0.5 }
}

/// The draggable inner edge of a panel.
#[allow(clippy::too_many_arguments)]
pub fn edge(ui: &mut Ui, id: Id, rect: Rect, side: Side, width: &mut f32, min: f32, max: f32, default: f32) -> Edge {
    let p = pal();
    let x = inner_x(rect, side);
    let zone = Rect::from_x_y_ranges(x - 4.0..=x + 4.0, rect.y_range());
    // An area of its own, so that neither the page nor the panel's content takes the pointer first.
    let area = egui::Area::new(id.with("edge")).order(egui::Order::Middle).fixed_pos(zone.min).constrain(false).sense(Sense::hover()).fade_in(false);
    let response = area.show(ui.ctx(), |ui| ui.allocate_rect(zone, Sense::click_and_drag())).inner.on_hover_cursor(CursorIcon::ResizeHorizontal);
    let held = response.dragged();
    let wanted = ui.input(|i| i.pointer.interact_pos()).map(|at| if side == Side::Left { at.x - rect.left() } else { rect.right() - at.x });
    let closing = held && wanted.is_some_and(|w| w < min * 0.6);
    let t = anim::toggle(ui.ctx(), id.with("edge-hover"), response.hovered() || held);
    let ink = if closing { p.danger } else { p.accent };
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, id.with("edge-layer"))).with_clip_rect(rect.expand2(vec2(220.0, 0.0)));
    painter.vline(x, rect.y_range(), Stroke::new(1.0 + 1.5 * t, theme::mix(p.border, ink, t)));
    // A grip shows where to take hold of the edge.
    let grip = Rect::from_center_size(pos2(x, rect.center().y), vec2(9.0, 40.0));
    painter.rect(grip, CornerRadius::same(5), theme::mix(p.panel, ink, t), Stroke::new(1.0, theme::mix(p.btn_border, ink, t)), StrokeKind::Inside);
    for i in -1..=1 {
        painter.circle_filled(grip.center() + vec2(0.0, i as f32 * 6.0), 1.3, theme::mix(p.weak, Color32::WHITE, t));
    }
    if held {
        let text = if closing { "Release to collapse".to_string() } else { format!("{:.0} px", width) };
        let galley = painter.layout_no_wrap(text, theme::bold(11.5), Color32::WHITE);
        let at = if side == Side::Left { Align2::LEFT_CENTER.anchor_size(pos2(x + 14.0, grip.center().y), galley.size()) } else { Align2::RIGHT_CENTER.anchor_size(pos2(x - 14.0, grip.center().y), galley.size()) };
        painter.rect_filled(at.expand2(vec2(8.0, 4.0)), CornerRadius::same(6), ink);
        painter.galley(at.min, galley, Color32::WHITE);
    } else {
        response.clone().on_hover_text_at_pointer("Drag to change the width. Double-click for the normal width.");
    }
    if response.double_clicked() {
        *width = default;
        return Edge::Released;
    }
    if let (true, Some(wanted)) = (held, wanted) {
        *width = wanted.clamp(min, max).round();
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        ui.ctx().data_mut(|d| d.insert_temp(id.with("closing"), closing));
        return Edge::Moving;
    }
    if response.drag_stopped() {
        return if ui.ctx().data_mut(|d| d.remove_temp::<bool>(id.with("closing"))) == Some(true) { Edge::Closed } else { Edge::Released };
    }
    Edge::Idle
}

/// Inner margin of panel sections that end at the panel's bottom.
pub fn foot(ui: &mut Ui, id: &'static str, add: impl FnOnce(&mut Ui)) {
    let p = pal();
    egui::Panel::bottom(id).show_separator_line(false).frame(Frame::new().inner_margin(Margin { left: 0, right: 14, top: 12, bottom: 12 })).show(ui, |ui| {
        let top = ui.max_rect().top() - 12.0;
        ui.painter().hline(ui.clip_rect().x_range(), top, Stroke::new(1.0, p.border));
        add(ui);
    });
}

/// Scrolling content of a panel, with room for the scroll bar next to it.
pub fn scroll(ui: &mut Ui, id: &'static str, add: impl FnOnce(&mut Ui)) {
    ui.spacing_mut().scroll.fade.strength = 0.0;
    theme::bar_in_margin(ui, -3.0);
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        let width = ui.available_width() - 14.0;
        ui.set_width(width);
        ui.add_space(12.0);
        add(ui);
        ui.add_space(12.0);
    });
}

/// A bar of buttons that is either just icons or, pulled wider, icons with labels.
pub struct Rail {
    pub id: &'static str,
    pub compact: f32,
    pub default: f32,
    pub min: f32,
    pub max: f32,
}

impl Rail {
    fn live(&self) -> Id {
        Id::unique(("rail", self.id, "live"))
    }

    /// Width now, and whether labels are shown.
    pub fn width(&self, ctx: &egui::Context, was: PanelState) -> (f32, bool) {
        let state = ctx.data(|d| d.get_temp::<PanelState>(self.live())).unwrap_or(was);
        let full = state.width.clamp(self.min, self.max);
        let t = anim::value(ctx, Id::unique(("rail", self.id)), if state.open { 1.0 } else { 0.0 }, 0.2);
        let width = egui::lerp(self.compact..=full, t).round();
        (width, width > (self.compact + self.min) / 2.0)
    }

    /// The draggable edge, drawn after the bar. Returns the new state once it is worth saving.
    pub fn handle(&self, ui: &mut Ui, rect: Rect, was: PanelState) -> Option<PanelState> {
        let ctx = ui.ctx().clone();
        let mut state = ctx.data(|d| d.get_temp::<PanelState>(self.live())).unwrap_or(was);
        let result = edge(ui, Id::unique(("rail", self.id)), rect, Side::Left, &mut state.width, self.min, self.max, self.default);
        match result {
            Edge::Idle => return None,
            Edge::Moving => {
                state.open = ctx.data(|d| d.get_temp::<bool>(Id::unique(("rail", self.id)).with("closing"))) != Some(true);
                ctx.data_mut(|d| d.insert_temp(self.live(), state));
                return None;
            }
            Edge::Released => state.open = true,
            Edge::Closed => state = PanelState { width: was.width, open: false },
        }
        ctx.data_mut(|d| d.remove::<PanelState>(self.live()));
        (state != was).then_some(state)
    }
}
