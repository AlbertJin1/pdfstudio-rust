//! Window chrome: the custom title bar with browser-style tabs, the breadcrumb top bar and the sidebar,
//! laid out like the Electron build (`TitleBar.jsx`, `Topbar.jsx`, `Sidebar.jsx`).

use std::collections::HashSet;

use egui::{Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, Rect, ResizeDirection, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportCommand, pos2, vec2};

use super::anim;
use super::app::{App, Mode, PickKind};
use super::icons::{self, Icon};
use super::modals::Modal;
use super::theme::{self, pal};
use super::views::{self, Tool};
use super::widgets;
use crate::prefs::ThemeMode;
use crate::services::monitor::UpdateStatus;
use crate::workspace::SourceKind;

pub const TITLEBAR_HEIGHT: f32 = 46.0;
pub const STATUSBAR_HEIGHT: f32 = 28.0;
const SIDEBAR_WIDTH: f32 = 246.0;
const RAIL_WIDTH: f32 = 66.0;

fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// The window has no system frame, so the edges have to start resizing themselves.
pub fn resize_edges(ctx: &egui::Context) {
    if maximized(ctx) || ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let screen = ctx.content_rect();
    let edge = 5.0;
    let (west, east) = (pos.x <= screen.left() + edge, pos.x >= screen.right() - edge);
    let (north, south) = (pos.y <= screen.top() + edge, pos.y >= screen.bottom() - edge);
    let (direction, cursor) = match (north, south, west, east) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
        (true, _, _, true) => (ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
        (_, true, true, _) => (ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
        (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
        (true, ..) => (ResizeDirection::North, CursorIcon::ResizeNorth),
        (_, true, ..) => (ResizeDirection::South, CursorIcon::ResizeSouth),
        (_, _, true, _) => (ResizeDirection::West, CursorIcon::ResizeWest),
        (_, _, _, true) => (ResizeDirection::East, CursorIcon::ResizeEast),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

fn window_button(ui: &mut Ui, icon: Icon, tooltip: &str, close: bool) -> egui::Response {
    let p = pal();
    let (rect, response) = ui.allocate_exact_size(vec2(46.0, TITLEBAR_HEIGHT - 1.0), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, if close { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { p.surface2 }.gamma_multiply(t));
    let color = if close { anim::blend(p.soft, Color32::WHITE, t) } else { p.soft };
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(17.0)), icon, color);
    response.on_hover_text(tooltip)
}

/// A browser-style tab sitting on the bottom edge of the title bar. Returns (clicked, close clicked).
fn tab(ui: &mut Ui, icon: Icon, label: &str, active: bool, closable: bool) -> (bool, bool) {
    let p = pal();
    let label: String = if label.chars().count() > 26 { format!("{}…", label.chars().take(25).collect::<String>()) } else { label.to_string() };
    let galley = ui.painter().layout_no_wrap(label.clone(), theme::bold(12.0), p.text);
    let width = (galley.size().x + 46.0 + if closable { 24.0 } else { 0.0 }).max(150.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, TITLEBAR_HEIGHT - 8.0), Sense::click());
    let radius = CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
    if active {
        ui.painter().rect(rect.expand2(vec2(0.0, 0.5)), radius, p.panel, Stroke::new(1.0, p.border), StrokeKind::Inside);
        // Blend the tab into the bar below it.
        ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left() + 1.0, rect.bottom() - 1.5), pos2(rect.right() - 1.0, rect.bottom() + 1.0)), CornerRadius::ZERO, p.panel);
        // The marker grows out of the middle of the tab that was just opened.
        let half = (rect.width() / 2.0 - 11.0) * anim::appear(ui.ctx(), response.id.with("marker"), 0.22);
        ui.painter().rect_filled(Rect::from_min_max(pos2(rect.center().x - half, rect.top()), pos2(rect.center().x + half, rect.top() + 2.0)), CornerRadius::same(1), p.accent_text);
    } else {
        ui.painter().rect_filled(rect, radius, p.surface2.gamma_multiply(anim::toggle(ui.ctx(), response.id, response.hovered())));
    }
    let color = if active { p.text } else { p.soft };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(15.0)), icon, p.accent_text);
    let galley = ui.painter().layout_no_wrap(label, theme::bold(12.0), color);
    ui.painter().galley(pos2(rect.left() + 34.0, rect.center().y - galley.size().y / 2.0), galley, color);
    let mut closed = false;
    if closable {
        let close_rect = Rect::from_center_size(pos2(rect.right() - 17.0, rect.center().y), Vec2::splat(22.0));
        let close = ui.interact(close_rect, response.id.with("close"), Sense::click());
        if close.hovered() {
            ui.painter().rect_filled(close_rect, CornerRadius::same(6), p.surface2);
        }
        icons::paint(ui.painter(), close_rect.shrink(5.0), Icon::Close, p.weak);
        closed = close.on_hover_text("Close tab").clicked();
    }
    (response.clicked() && !closed, closed)
}

fn add_tab_button(ui: &mut Ui, tooltip: &str) -> egui::Response {
    ui.allocate_ui_with_layout(vec2(28.0, TITLEBAR_HEIGHT - 8.0), Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
        widgets::icon_button_sized(ui, Icon::Plus, tooltip, true, false, 28.0)
    })
    .inner
}

/// A small status pill with a dot, used for the "everything stays local" indicators.
fn status_pill(ui: &mut Ui, text: &str) -> egui::Response {
    let p = pal();
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::bold(11.5), p.success);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 34.0, 28.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(14), p.success_soft, Stroke::new(1.0, p.success_border), StrokeKind::Inside);
    let dot = pos2(rect.left() + 14.0, rect.center().y);
    ui.painter().circle_filled(dot, 6.0, p.success.gamma_multiply(0.18));
    ui.painter().circle_filled(dot, 3.5, p.success);
    ui.painter().galley(pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0), galley, p.success);
    response.on_hover_text("Files are processed on this device. Nothing is uploaded.")
}

pub fn title_bar(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let ctx = ui.ctx().clone();
    let fill = theme::mix(p.panel, p.bg, if p.dark { 0.55 } else { 1.0 });
    egui::Panel::top("titlebar").exact_size(TITLEBAR_HEIGHT).frame(Frame::new().fill(fill)).show(ui, |ui| {
        let bar = ui.max_rect();
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, p.border));
        // The empty part of the bar moves the window, double-click maximizes it.
        let drag = ui.interact(bar, egui::Id::unique("titlebar-drag"), Sense::click_and_drag());
        if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(&ctx)));
        }
        ui.with_layout(Layout::left_to_right(Align::Max), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            // Brand, clicking it returns to the overview.
            let brand_width = if app.prefs.sidebar_collapsed { 196.0 } else { SIDEBAR_WIDTH - 4.0 };
            let (rect, brand) = ui.allocate_exact_size(vec2(brand_width, TITLEBAR_HEIGHT - 1.0), Sense::click_and_drag());
            if brand.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            let logo = Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), Vec2::splat(28.0));
            ui.painter().image(app.logos.app.id(), logo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let x = logo.right() + 10.0;
            let pdf = ui.painter().layout_no_wrap("PDF".into(), theme::heavy(14.5), p.text);
            let studio_x = x + pdf.size().x;
            ui.painter().galley(pos2(x, rect.center().y - 17.0), pdf, p.text);
            ui.painter().text(pos2(studio_x, rect.center().y - 17.0), Align2::LEFT_TOP, "Studio", theme::heavy(14.5), p.accent_text);
            ui.painter().text(pos2(x, rect.center().y + 3.0), Align2::LEFT_TOP, "Document workspace", FontId::proportional(10.5), p.weak);
            if brand.clicked() {
                app.set_mode(Mode::Home);
            }

            let main_active = !matches!(app.mode, Mode::Edit | Mode::Photo | Mode::Design);
            if tab(ui, Icon::Home, "PDF Studio", main_active, false).0 {
                app.mode = app.main_mode;
            }
            if app.editor.is_some() {
                let title = app.editor.as_ref().map(|e| e.tab_title()).unwrap_or_default();
                let (clicked, closed) = tab(ui, Icon::FilePen, &title, app.mode == Mode::Edit, true);
                if clicked {
                    app.set_mode(Mode::Edit);
                }
                if closed {
                    app.close_editor_tab();
                }
            }
            if app.photo.is_some() {
                let (clicked, closed) = tab(ui, Icon::Crop, "Photo Editing", app.mode == Mode::Photo, true);
                if clicked {
                    app.set_mode(Mode::Photo);
                }
                if closed {
                    app.close_photo_tab();
                }
            }
            if let Some(title) = app.designer.as_ref().map(|d| d.title()) {
                let (clicked, closed) = tab(ui, Icon::Shapes, &title, app.mode == Mode::Design, true);
                if clicked {
                    app.set_mode(Mode::Design);
                }
                if closed {
                    app.close_design_tab();
                }
            }
            let missing: Vec<(Icon, &str, Mode)> = [(app.editor.is_none(), (Icon::FilePen, "Edit PDF", Mode::Edit)), (app.photo.is_none(), (Icon::Crop, "Photo Editing", Mode::Photo)), (app.designer.is_none(), (Icon::Shapes, "Design Studio", Mode::Design))].into_iter().filter(|m| m.0).map(|m| m.1).collect();
            if !missing.is_empty() {
                let button = add_tab_button(ui, "New tab");
                if let [(_, _, mode)] = missing[..] {
                    if button.clicked() {
                        app.set_mode(mode);
                    }
                } else {
                    egui::Popup::menu(&button).width(170.0).show(|ui| {
                        for (icon, label, mode) in missing {
                            if widgets::menu_item(ui, icon, label).clicked() {
                                app.set_mode(mode);
                                ui.close();
                            }
                        }
                    });
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if window_button(ui, Icon::Close, "Close", true).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                let max = maximized(&ctx);
                if window_button(ui, if max { Icon::WinRestore } else { Icon::WinMax }, if max { "Restore" } else { "Maximize" }, false).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
                }
                if window_button(ui, Icon::WinMin, "Minimize", false).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                if ui.available_width() > 170.0 {
                    ui.add_space(14.0);
                    status_pill(ui, "Local workspace");
                }
            });
        });
    });
}

/// The line along the bottom of the window: who made the app, today's date and the time.
pub fn status_bar(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let fill = theme::mix(p.panel, p.bg, if p.dark { 0.55 } else { 1.0 });
    egui::Panel::bottom("statusbar").exact_size(STATUSBAR_HEIGHT).show_separator_line(false).frame(Frame::new().fill(fill)).show(ui, |ui| {
        let bar = ui.max_rect();
        let y = bar.center().y;
        ui.painter().hline(bar.x_range(), bar.top() + 0.5, Stroke::new(1.0, p.border));

        // The developer; a click opens "About".
        let lead = ui.painter().layout_no_wrap("Developed by".into(), FontId::proportional(11.5), p.weak);
        let name = ui.painter().layout_no_wrap(super::about::DEVELOPER.into(), theme::bold(11.5), p.soft);
        let left = bar.left() + 16.0;
        let hit = Rect::from_min_max(pos2(left - 6.0, bar.top() + 1.0), pos2(left + lead.size().x + 5.0 + name.size().x + 6.0, bar.bottom()));
        let response = ui.interact(hit, ui.scope_id().with("developer"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "About PDF Studio"));
        let t = anim::toggle(ui.ctx(), response.id, response.hovered() || response.has_focus());
        let x = left + lead.size().x + 5.0;
        ui.painter().galley(pos2(left, y - lead.size().y / 2.0), lead, p.weak);
        ui.painter().galley_with_override_text_color(pos2(x, y - name.size().y / 2.0), name, anim::blend(p.soft, p.accent_text, t));
        if response.on_hover_text("About PDF Studio").clicked() && app.modal.is_none() {
            app.modal = Some(Modal::About(Default::default()));
        }

        // Date and time, from the right edge.
        let now = chrono::Local::now();
        let mut right = bar.right() - 16.0;
        let parts = [(Icon::Clock, now.format("%-I:%M %p").to_string(), theme::bold(11.5), p.soft), (Icon::Calendar, now.format("%A, %B %-d, %Y").to_string(), FontId::proportional(11.5), p.weak)];
        for (i, (icon, text, font, color)) in parts.into_iter().enumerate() {
            if i > 0 {
                right -= 12.0;
                ui.painter().vline(right, y - 6.0..=y + 6.0, Stroke::new(1.0, p.border));
                right -= 12.0;
            }
            let galley = ui.painter().layout_no_wrap(text, font, color);
            right -= galley.size().x;
            ui.painter().galley(pos2(right, y - galley.size().y / 2.0), galley, color);
            right -= 19.0;
            icons::paint(ui.painter(), Rect::from_center_size(pos2(right + 6.5, y), Vec2::splat(13.0)), icon, p.weak);
        }
        // Wakes the window when the minute changes, also while nothing else happens.
        let left = 60_000 - (chrono::Timelike::second(&now) as u64 * 1000 + now.timestamp_subsec_millis() as u64).min(59_999);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(left + 20));
    });
}

pub fn top_bar(app: &mut App, ui: &mut Ui) {
    let p = pal();
    egui::Panel::top("topbar").exact_size(54.0).frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(24, 0))).show(ui, |ui| {
        let rect = ui.max_rect().expand2(vec2(24.0, 0.0));
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let home = ui.add(egui::Label::new(RichText::new("Studio").size(12.0).color(p.weak)).sense(Sense::click()));
            if home.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                app.set_mode(Mode::Home);
            }
            icons::icon(ui, Icon::ChevronRight, 13.0, p.weak);
            ui.label(RichText::new(app.mode.label()).font(theme::bold(12.5)));
            if app.mode == Mode::Workspace {
                let source = app.ws.active_page().and_then(|pg| pg.source_id()).and_then(|s| app.ws.source(s)).map(|s| s.name.clone());
                if let Some(name) = source {
                    icons::icon(ui, Icon::ChevronRight, 13.0, p.weak);
                    ui.add(egui::Label::new(RichText::new(name).size(12.0).color(p.weak)).truncate());
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let about = widgets::icon_button(ui, Icon::Info, "About PDF Studio", true);
                let end = about.rect;
                if about.clicked() {
                    app.modal = Some(Modal::About(Default::default()));
                }
                if widgets::icon_button(ui, Icon::Help, "User guide (F1)", true).clicked() {
                    app.modal = Some(Modal::Guide(super::tour::Tour::new(0)));
                }
                if widgets::icon_button(ui, Icon::Keyboard, "Keyboard shortcuts", true).clicked() {
                    app.modal = Some(Modal::Shortcuts);
                }
                let (icon, tip) = if app.dark { (Icon::Sun, "Switch to light theme") } else { (Icon::Moon, "Switch to dark theme") };
                let theme = widgets::icon_button(ui, icon, tip, true);
                super::tour::mark(ui, "help", theme.rect.union(end));
                if theme.clicked() {
                    app.prefs.theme = if app.dark { ThemeMode::Light } else { ThemeMode::Dark };
                    app.save_prefs();
                }
                ui.add_space(6.0);
                if ui.available_width() > 190.0 {
                    status_pill(ui, "On-device processing");
                }
                let snapshot = app.monitor.snapshot();
                if snapshot.ready.is_some() {
                    if widgets::button_ex(ui, Some(Icon::Download), "Update ready", widgets::Kind::Secondary, true).clicked() {
                        app.modal = Some(Modal::UpdateReady);
                    }
                } else if let UpdateStatus::Downloading { fraction, .. } = snapshot.update {
                    widgets::small(ui, format!("Downloading update {:.0}%", fraction * 100.0));
                }
            });
        });
    });
}

struct Nav<'a> {
    icon: Icon,
    label: &'a str,
    active: bool,
    hint: &'a str,
    count: Option<usize>,
    badge: &'a str,
}

fn nav_item(ui: &mut Ui, collapsed: bool, item: Nav<'_>, tooltip: &str) -> egui::Response {
    let p = pal();
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
    let hovered = response.hovered();
    let on = anim::toggle(ui.ctx(), response.id.with("on"), item.active);
    let t = anim::toggle(ui.ctx(), response.id, hovered);
    ui.painter().rect_filled(rect, CornerRadius::same(10), p.surface2.gamma_multiply(t * (1.0 - on)));
    if on > 0.0 {
        ui.painter().rect(rect, CornerRadius::same(10), p.accent_soft.gamma_multiply(on), Stroke::new(1.0, p.accent_text.gamma_multiply(0.25 * on)), StrokeKind::Inside);
    }
    if item.active {
        // One marker for the whole list: it travels to the active entry.
        let y = anim::value(ui.ctx(), egui::Id::unique("nav-marker"), rect.top() + 9.0, 0.2);
        ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left() - 13.0, y), vec2(3.0, 22.0)), CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 }, p.accent_text);
    }
    let color = if item.active { p.accent_text } else { p.soft };
    let icon_color = if item.active || hovered { p.accent_text } else { p.weak };
    let icon_x = if collapsed { rect.center().x } else { rect.left() + 20.0 };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(icon_x, rect.center().y), Vec2::splat(17.0)), item.icon, icon_color);
    if !collapsed {
        ui.painter().text(pos2(rect.left() + 40.0, rect.center().y), Align2::LEFT_CENTER, item.label, theme::bold(12.5), color);
        let mut right = rect.right() - 8.0;
        if !item.badge.is_empty() {
            let g = ui.painter().layout_no_wrap(item.badge.to_string(), theme::heavy(8.5), p.accent_text);
            let b = Rect::from_min_size(pos2(right - g.size().x - 10.0, rect.center().y - 8.5), vec2(g.size().x + 10.0, 17.0));
            ui.painter().rect(b, CornerRadius::same(5), p.accent_soft, Stroke::new(1.0, p.accent_text.gamma_multiply(0.22)), StrokeKind::Inside);
            ui.painter().galley(b.center() - g.size() / 2.0, g, p.accent_text);
            right = b.left() - 6.0;
        }
        if let Some(count) = item.count {
            let g = ui.painter().layout_no_wrap(count.to_string(), theme::heavy(10.0), p.on_accent);
            let b = Rect::from_min_size(pos2(right - g.size().x.max(10.0) - 11.0, rect.center().y - 9.0), vec2(g.size().x.max(10.0) + 11.0, 18.0));
            ui.painter().rect_filled(b, CornerRadius::same(6), p.accent);
            ui.painter().galley(b.center() - g.size() / 2.0, g, p.on_accent);
        }
        if !item.hint.is_empty() {
            ui.painter().text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, item.hint, theme::bold(10.0), p.weak.gamma_multiply(0.75));
        }
    }
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if collapsed || !tooltip.is_empty() { response.on_hover_text(if tooltip.is_empty() { item.label } else { tooltip }) } else { response }
}

fn quick_item(ui: &mut Ui, collapsed: bool, icon: Icon, label: &str, tone: Color32, ink: Color32) -> bool {
    let p = pal();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    ui.painter().rect_filled(rect, CornerRadius::same(10), p.surface2.gamma_multiply(t));
    let center = pos2(if collapsed { rect.center().x } else { rect.left() + 20.0 }, rect.center().y);
    let chip = Rect::from_center_size(center, Vec2::splat(26.0));
    ui.painter().rect_filled(chip, CornerRadius::same(8), tone);
    icons::paint(ui.painter(), chip.shrink(6.0), icon, ink);
    if !collapsed {
        ui.painter().text(pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, label, theme::bold(12.0), p.soft);
    }
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if collapsed { response.on_hover_text(label).clicked() } else { response.clicked() }
}

fn divider(ui: &mut Ui) {
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range().shrink(5.0), rect.center().y, Stroke::new(1.0, pal().border));
    ui.add_space(8.0);
}

/// Section caption with an optional action button on the right.
fn section(ui: &mut Ui, text: &str, action: Option<(Icon, &str)>) -> bool {
    ui.horizontal(|ui| {
        widgets::section_label(ui, text);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            action.map(|(icon, tip)| widgets::icon_button_sized(ui, icon, tip, true, false, 28.0).clicked()).unwrap_or(false)
        })
        .inner
    })
    .inner
}

pub fn sidebar(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let ctx = ui.ctx().clone();
    // Narrow windows always use the icon rail so the content never gets squeezed.
    let narrow = ctx.content_rect().width() < 920.0;
    let collapsed = app.prefs.sidebar_collapsed || narrow;
    // The bar slides between its two widths; labels appear once there is room for them.
    let rail = super::dock::Rail { id: "sidebar", compact: RAIL_WIDTH, default: SIDEBAR_WIDTH, min: 210.0, max: 380.0 };
    let kept = app.prefs.panels.get(rail.id).map(|p| p.width).unwrap_or(SIDEBAR_WIDTH);
    let was = super::dock::PanelState { width: kept, open: !collapsed };
    let (width, labels) = rail.width(&ctx, was);
    let collapsed = !labels;
    let rect = egui::Panel::left("sidebar").exact_size(width).resizable(false).show_separator_line(false).frame(Frame::new().fill(p.panel)).show(ui, |ui| {
        let rect = ui.max_rect();
        egui::Panel::bottom("sidebar-footer").show_separator_line(false).frame(Frame::new().inner_margin(Margin { left: 12, right: 13, top: 10, bottom: 10 })).show(ui, |ui| footer(app, ui, collapsed));
        egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin { left: 13, right: 13, top: 14, bottom: 0 })).show(ui, |ui| {
            // Ends just before the grip of the sidebar's edge.
            theme::bar_in_margin(ui, 8.0);
            egui::ScrollArea::vertical().id_salt("sidebar-scroll").auto_shrink([false, false]).show(ui, |ui| {
                // Keep the active-item marker (drawn left of the item) inside the clip rectangle.
                ui.set_clip_rect(ui.clip_rect().expand2(vec2(13.0, 0.0)));
                ui.spacing_mut().item_spacing.y = 3.0;
                let toggle_icon = if collapsed { Icon::PanelOpen } else { Icon::PanelClose };
                let toggled = if collapsed {
                    ui.vertical_centered(|ui| widgets::icon_button_sized(ui, toggle_icon, "Expand sidebar (Ctrl+B)", true, false, 32.0).clicked()).inner
                } else {
                    section(ui, "Workspace", Some((toggle_icon, "Collapse sidebar (Ctrl+B)")))
                };
                if toggled && !narrow {
                    app.prefs.sidebar_collapsed = !app.prefs.sidebar_collapsed;
                    app.save_prefs();
                }
                ui.add_space(4.0);
                navigation(app, ui, collapsed);
                divider(ui);
                documents(app, ui, collapsed);
                divider(ui);
                if !collapsed {
                    section(ui, "Quick tools", None);
                }
                for (icon, label, tone, ink, tool) in [
                    (Icon::Scissors, "Split PDF", p.tone_lavender, p.ink_lavender, Tool::Split),
                    (Icon::FileText, "PDF to Word", p.tone_blue, p.ink_blue, Tool::PdfToWord),
                    (Icon::Image, "Export images", p.tone_orange, p.ink_orange, Tool::PdfToImages),
                    (Icon::Refresh, "Format converter", p.tone_green, p.ink_green, Tool::FormatConverter),
                    (Icon::Crop, "Photo Editing", p.tone_orange, p.ink_orange, Tool::PhotoEditing),
                ] {
                    if quick_item(ui, collapsed, icon, label, tone, ink) {
                        views::start_tool(app, &ctx, tool);
                    }
                }
                ui.add_space(8.0);
            });
        });
        rect
    })
    .inner;
    if narrow {
        ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, p.border));
    } else if let Some(state) = rail.handle(ui, rect, was) {
        app.prefs.sidebar_collapsed = !state.open;
        app.prefs.panels.insert(rail.id.into(), state);
        app.save_prefs();
    }
}

fn navigation(app: &mut App, ui: &mut Ui, collapsed: bool) {
    let pages = app.ws.pages.len();
    let mut first = Rect::NOTHING;
    for (mode, hint, badge, tooltip) in [
        (Mode::Home, "Ctrl 1", "", "Overview (Ctrl+1)"),
        (Mode::Workspace, "", "", "Page workspace (Ctrl+2)"),
        (Mode::Design, "", "NEW", "Make slides, posters and posts with layers and templates"),
        (Mode::Edit, "", "", "Edit PDF content"),
        (Mode::Photo, "", "", "Crop, adjust, watermark and export photos"),
        (Mode::Convert, "", "TOOLS", "Conversion studio (Ctrl+3)"),
        (Mode::History, "", "", "Recent sources (Ctrl+4)"),
        (Mode::Settings, "", "", "Application settings (Ctrl+5)"),
    ] {
        let item = Nav { icon: mode.icon(), label: mode.label(), active: app.mode == mode, hint, count: (mode == Mode::Workspace && pages > 0).then_some(pages), badge };
        let response = nav_item(ui, collapsed, item, tooltip);
        match mode {
            Mode::Home => first = response.rect,
            Mode::Design => super::tour::mark(ui, "nav-design", response.rect),
            Mode::Edit => super::tour::mark(ui, "nav-edit", response.rect),
            Mode::Photo => super::tour::mark(ui, "nav-photo", response.rect),
            Mode::Settings => super::tour::mark(ui, "navigation", first.union(response.rect)),
            _ => {}
        }
        if response.clicked() {
            let empty_editor = app.editor.as_ref().map(|e| !e.is_open()).unwrap_or(true);
            if mode == Mode::Edit && empty_editor && app.ws.sources.len() == 1 && app.ws.sources[0].kind == SourceKind::Pdf {
                let s = app.ws.sources[0].clone();
                let ctx = ui.ctx().clone();
                app.open_in_editor(&ctx, s.name, s.path, s.bytes, s.password);
            } else {
                app.set_mode(mode);
            }
        }
    }
}

fn documents(app: &mut App, ui: &mut Ui, collapsed: bool) {
    let p = pal();
    let ctx = ui.ctx().clone();
    if !collapsed && section(ui, "Your documents", Some((Icon::Plus, "Add documents (Ctrl+O)"))) {
        app.pick_files(&ctx, PickKind::Any);
    }
    if app.ws.sources.is_empty() {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
        ui.painter().rect_filled(rect, CornerRadius::same(10), if response.hovered() { p.accent_soft } else { p.surface2.gamma_multiply(0.6) });
        widgets::dashed_rect(ui, rect, p.btn_border);
        let icon_x = if collapsed { rect.center().x } else { rect.left() + 20.0 };
        icons::paint(ui.painter(), Rect::from_center_size(pos2(icon_x, rect.center().y), Vec2::splat(16.0)), Icon::FolderOpen, p.accent_text);
        if !collapsed {
            ui.painter().text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, "Add your first file", theme::bold(11.5), p.weak);
            icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(13.0)), Icon::ChevronRight, p.weak);
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Open documents (Ctrl+O)").clicked() {
            app.pick_files(&ctx, PickKind::Any);
        }
        return;
    }
    let active_source = app.ws.active_page().and_then(|pg| pg.source_id());
    let (mut open, mut remove) = (None, None);
    for source in &app.ws.sources {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
        let current = active_source == Some(source.id);
        let over_row = ui.rect_contains_pointer(rect);
        if current || over_row {
            ui.painter().rect_filled(rect, CornerRadius::same(10), p.surface2);
        }
        let pdf = source.kind == SourceKind::Pdf;
        let chip = Rect::from_center_size(pos2(if collapsed { rect.center().x } else { rect.left() + 20.0 }, rect.center().y), Vec2::splat(28.0));
        ui.painter().rect_filled(chip, CornerRadius::same(8), if pdf { p.tone_lavender } else { p.tone_blue });
        icons::paint(ui.painter(), chip.shrink(7.0), if pdf { Icon::FileText } else { Icon::Image }, if pdf { p.ink_lavender } else { p.ink_blue });
        if !collapsed {
            let text_rect = Rect::from_min_max(pos2(rect.left() + 42.0, rect.top() + 5.0), pos2(rect.right() - 30.0, rect.bottom() - 3.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(Layout::top_down(Align::Min)));
            child.spacing_mut().item_spacing.y = 0.0;
            child.add(egui::Label::new(RichText::new(&source.name).font(theme::bold(12.0))).truncate().selectable(false));
            let pages = format!("{} page{} · {}", source.page_count, if source.page_count == 1 { "" } else { "s" }, crate::util::format_bytes(source.size_bytes()));
            child.add(egui::Label::new(RichText::new(pages).size(10.5).color(p.weak)).truncate().selectable(false));
            if over_row {
                let close = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(22.0));
                let hit = ui.interact(close, response.id.with("remove"), Sense::click());
                if hit.hovered() {
                    ui.painter().rect_filled(close, CornerRadius::same(6), p.surface);
                }
                icons::paint(ui.painter(), close.shrink(6.0), Icon::Close, p.weak);
                if hit.on_hover_text("Remove from workspace").clicked() {
                    remove = Some(source.id);
                }
            }
        }
        if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(&source.name).clicked() {
            open = Some(source.id);
        }
    }
    if let Some(id) = remove {
        app.ws.remove_source(id);
        let open: HashSet<u64> = app.ws.sources.iter().map(|s| s.id).collect();
        app.thumbs.retain_sources(&open);
    } else if let Some(id) = open {
        let first = app.ws.pages.iter().find(|pg| pg.source_id() == Some(id)).map(|pg| pg.id);
        if let Some(first) = first {
            app.ws.select_click(first, false, false);
            app.scroll_to_page = Some(first);
            app.set_mode(Mode::Workspace);
        }
    }
}

fn footer(app: &mut App, ui: &mut Ui, collapsed: bool) {
    let p = pal();
    let rect = ui.max_rect().expand2(vec2(13.0, 10.0));
    ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, p.border));
    if collapsed {
        ui.vertical_centered(|ui| {
            let ctx = ui.ctx().clone();
            if widgets::icon_button(ui, Icon::FolderOpen, "Open documents (Ctrl+O)", true).clicked() {
                app.pick_files(&ctx, PickKind::Any);
            }
            if widgets::icon_button(ui, Icon::Shield, "Your files stay yours: processed on this device", true).clicked() {
                app.modal = Some(Modal::About(Default::default()));
            }
        });
        return;
    }
    let tall = ui.ctx().content_rect().height() > 880.0;
    if tall {
        Frame::new().fill(p.success_soft).stroke(Stroke::new(1.0, p.success_border)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (chip, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                ui.painter().rect_filled(chip, CornerRadius::same(8), p.tone_green);
                icons::paint(ui.painter(), chip.shrink(6.0), Icon::Shield, p.ink_green);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new("Your files stay yours").font(theme::bold(11.5)).color(p.success));
                    ui.label(RichText::new("Nothing leaves this computer.").size(10.0).color(p.weak));
                });
            });
        });
        ui.add_space(6.0);
    }
    let (row, account) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
    if account.hovered() {
        ui.painter().rect(row, CornerRadius::same(12), p.surface2, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    let avatar = Rect::from_center_size(pos2(row.left() + 25.0, row.center().y), Vec2::splat(34.0));
    ui.painter().rect_filled(avatar, CornerRadius::same(10), p.accent);
    ui.painter().text(avatar.center(), Align2::CENTER_CENTER, "PS", theme::heavy(11.0), p.on_accent);
    let gear = Rect::from_center_size(pos2(row.right() - 20.0, row.center().y), Vec2::splat(16.0));
    let x = avatar.right() + 10.0;
    let room = gear.left() - 8.0 - x;
    let name = widgets::elided(ui, "Personal workspace", theme::bold(12.0), p.text, room);
    let version = widgets::elided(ui, concat!("Version ", env!("CARGO_PKG_VERSION")), FontId::proportional(11.0), p.weak, room);
    let top = row.center().y - (name.size().y + version.size().y) / 2.0;
    let below = top + name.size().y;
    ui.painter().galley(pos2(x, top), name, p.text);
    ui.painter().galley(pos2(x, below), version, p.weak);
    icons::paint(ui.painter(), gear, Icon::Settings, if account.hovered() { p.accent_text } else { p.weak });
    if account.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Open settings").clicked() {
        app.set_mode(Mode::Settings);
    }
    ui.add_space(4.0);
    let logo = if app.dark { &app.logos.rsc_dark } else { &app.logos.rsc_light };
    let size = logo.size_vec2();
    let width = 158.0_f32.min(ui.available_width());
    ui.vertical_centered(|ui| ui.add(egui::Image::new(logo).fit_to_exact_size(vec2(width, width * size.y / size.x.max(1.0)))));
}
