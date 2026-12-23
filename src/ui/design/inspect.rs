//! Right side: everything about the chosen layers or the slide, and the list of layers.

use egui::{Align2, CornerRadius, DragValue, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, pos2, vec2};

use super::panels::paint_shape;
use super::{Designer, Side, heading};
use crate::design::chart::{Chart, ChartKind, Series};
use crate::design::shape::ShapeKind;
use crate::design::templates::SIZES;
use crate::design::text::{Align, Effect, List, VAlign};
use crate::design::{Pattern, Way, Adjust, Border, Dash, Entrance, Fill, Item, Kind, Motion, Rgb, Shadow, Table, Tip, Transition};
use crate::ui::app::App;
use crate::ui::dock::{self, Dock, Part, Side as Edge};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, pal};
use crate::ui::{anim, widgets};

const DASHES: [(Dash, &str); 3] = [(Dash::Solid, "Solid"), (Dash::Dashed, "Dashed"), (Dash::Dotted, "Dotted")];

fn named<T: Clone>(list: &[(T, &str)]) -> Vec<(T, String)> {
    list.iter().map(|(v, l)| (v.clone(), l.to_string())).collect()
}

/// Label and a control over the rest of the row.
fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui, f32) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        widgets::row_label(ui, label);
        let width = ui.available_width() - 6.0;
        add(ui, width)
    })
    .inner
}

pub(super) fn kind_icon(item: &Item) -> Icon {
    match &item.kind {
        Kind::Text(_) => Icon::Type,
        Kind::Shape(_) => Icon::Shapes,
        Kind::Line(_) => Icon::Line,
        Kind::Picture(_) => Icon::Image,
        Kind::Icon(_) => Icon::Star,
        Kind::Ink(_) => Icon::Pencil,
        Kind::Table(_) => Icon::Grid,
        Kind::Chart(_) => Icon::Slides,
    }
}

impl Designer {
    pub(super) fn right_panel(&mut self, ui: &mut Ui, app: &mut App) {
        let dock = Dock { id: "design-edit", side: Edge::Right, title: "Design".into(), icon: Icon::Sliders, default: 304.0, min: 270.0, max: 480.0 };
        let was = dock.state(&app.prefs);
        let state = dock.show(ui, was, |ui, part| {
            if part == Part::Actions {
                return;
            }
            ui.add_space(10.0);
            ui.scope(|ui| {
                ui.set_width(ui.available_width() - 14.0);
                widgets::segmented_wide(ui, &mut self.side, &[(Side::Edit, "Edit"), (Side::Layers, "Layers")]);
            });
            let layers = self.side == Side::Layers;
            dock::scroll(ui, if layers { "design-layers" } else { "design-props" }, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                if layers {
                    self.layers_list(ui);
                } else if self.selection.is_empty() {
                    self.slide_settings(ui);
                } else {
                    self.item_settings(ui, app);
                }
            });
        });
        dock.keep(state, app);
    }

    /// Colour button that opens the colours of the design and a free choice.
    fn color_row(&self, ui: &mut Ui, label: &str, color: &mut Rgb) -> bool {
        let before = *color;
        row(ui, label, |ui, width| {
            let p = pal();
            let (rect, button) = ui.allocate_exact_size(vec2(width, widgets::control_height(ui)), Sense::click());
            let t = anim::toggle(ui.ctx(), button.id, button.hovered());
            ui.painter().rect(rect, CornerRadius::same(9), theme::mix(p.btn, p.btn_hover, t), Stroke::new(1.0, theme::mix(p.btn_border, p.accent_text, 0.5 * t)), StrokeKind::Inside);
            let chip = Rect::from_min_size(rect.min + vec2(5.0, 5.0), Vec2::new(30.0, rect.height() - 10.0));
            ui.painter().rect(chip, CornerRadius::same(5), theme::rgb(before), Stroke::new(1.0, p.btn_border), StrokeKind::Inside);
            ui.painter().text(pos2(chip.right() + 9.0, rect.center().y), Align2::LEFT_CENTER, format!("#{:02X}{:02X}{:02X}", before[0], before[1], before[2]), egui::FontId::proportional(12.5), p.text);
            icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(14.0)), Icon::ChevronDown, p.weak);
            button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, label));
            egui::Popup::menu(&button.on_hover_cursor(egui::CursorIcon::PointingHand)).width(250.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                    ui.set_width(238.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    widgets::small(ui, "Colours of this design, and others");
                    self.swatches(ui, color);
                    widgets::color_panel(ui, color);
                });
            });
        });
        *color != before
    }

    fn fill_editor(&self, ui: &mut Ui, fill: &mut Fill, may_be_none: bool) -> bool {
        let before = *fill;
        #[derive(Clone, Copy, PartialEq)]
        enum Way {
            None,
            Solid,
            Gradient,
            Pattern,
        }
        let mut way = match fill {
            Fill::None => Way::None,
            Fill::Solid(_) => Way::Solid,
            Fill::Gradient { .. } => Way::Gradient,
            Fill::Pattern { .. } => Way::Pattern,
        };
        let options: &[(Way, &str)] = if may_be_none { &[(Way::None, "None"), (Way::Solid, "Colour"), (Way::Gradient, "Gradient"), (Way::Pattern, "Pattern")] } else { &[(Way::Solid, "Colour"), (Way::Gradient, "Gradient"), (Way::Pattern, "Pattern")] };
        let look = self.d().look.colors;
        if widgets::segmented_wide(ui, &mut way, options) {
            let first = before.first().unwrap_or(look[4]);
            *fill = match way {
                Way::None => Fill::None,
                Way::Solid => Fill::Solid(first),
                Way::Gradient => Fill::Gradient { from: first, to: if first == look[5] { look[4] } else { look[5] }, angle: 45.0, radial: false },
                Way::Pattern => Fill::Pattern { pattern: Pattern::Dots, ink: if first == look[4] { look[0] } else { look[4] }, paper: first, size: 44.0 * self.unit() },
            };
        }
        if let Fill::Gradient { .. } = fill {
            let [bg, surface, ink, _, a, b] = look;
            let half = |x: Rgb, y: Rgb| [0, 1, 2].map(|i| ((x[i] as u16 + y[i] as u16) / 2) as u8);
            let ready = [(a, b, 45.0, false), (ink, a, 90.0, false), (half(a, ink), a, 45.0, false), (b, bg, 90.0, false), (bg, surface, 90.0, false), (a, bg, 0.0, true), (half(a, b), b, 135.0, false)];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (from, to, angle, radial) in ready {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                    let new = Fill::Gradient { from, to, angle, radial };
                    let mut mesh = egui::Mesh::default();
                    // Good enough for a small chip: colours at the corners along the direction.
                    let (s, c) = f32::to_radians(angle).sin_cos();
                    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                        let t = if radial { if x == y { 0.1 } else { 0.9 } } else { (((x - 0.5) * c + (y - 0.5) * s) / (c.abs() + s.abs()) + 0.5).clamp(0.0, 1.0) };
                        mesh.colored_vertex(rect.lerp_inside(vec2(x, y)), theme::mix(theme::rgb(from), theme::rgb(to), t));
                    }
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(0, 2, 3);
                    ui.painter().add(egui::Shape::mesh(mesh));
                    let on = *fill == new;
                    ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(if on { 2.0 } else { 1.0 }, if on { pal().accent } else { pal().btn_border }), StrokeKind::Outside);
                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        *fill = new;
                    }
                }
            });
        }
        match fill {
            Fill::Pattern { pattern, ink, paper, size } => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for (kind, name, _) in Pattern::ALL {
                        let (rect, response) = ui.allocate_exact_size(vec2(38.0, 30.0), Sense::click());
                        ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::rgb(*paper));
                        let inner = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                        let marks = crate::design::render::pattern(kind, if kind == Pattern::Checks { 8.0 } else { 13.0 }, [rect.left(), rect.top(), rect.right(), rect.bottom()]);
                        for (line, _) in crate::design::shape::flatten(&marks, 0.6) {
                            let points: Vec<egui::Pos2> = line.iter().map(|p| pos2(p[0], p[1])).collect();
                            // Zigzags and waves are the only marks with corners pointing inwards.
                            if matches!(kind, Pattern::Zigzag | Pattern::Waves) {
                                let half = points.len() / 2;
                                let middle = (0..half).map(|i| points[i] + (points[points.len() - 1 - i] - points[i]) * 0.5).collect();
                                inner.add(egui::Shape::line(middle, Stroke::new(3.0, theme::rgb(*ink))));
                            } else {
                                inner.add(egui::Shape::convex_polygon(points, theme::rgb(*ink), Stroke::NONE));
                            }
                        }
                        let on = *pattern == kind;
                        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(if on { 2.0 } else { 1.0 }, if on { pal().accent } else { pal().btn_border }), StrokeKind::Outside);
                        if response.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            *pattern = kind;
                        }
                    }
                });
                self.color_row(ui, "Marks", ink);
                self.color_row(ui, "Behind", paper);
                widgets::slider_row(ui, "Size", size, 12.0..=240.0, None, "", 0);
            }
            Fill::None => {}
            Fill::Solid(c) => _ = self.color_row(ui, "Colour", c),
            Fill::Gradient { from, to, angle, radial } => {
                self.color_row(ui, "From", from);
                self.color_row(ui, "To", to);
                row(ui, "Direction", |ui, _| {
                    let mut round = *radial;
                    if widgets::segmented(ui, &mut round, &[(false, "Straight"), (true, "Round")]) {
                        *radial = round;
                    }
                });
                if !*radial {
                    widgets::slider_row(ui, "Angle", angle, 0.0..=360.0, None, "°", 0);
                }
            }
        }
        *fill != before
    }

    fn slide_settings(&mut self, ui: &mut Ui) {
        heading(ui, "Background");
        let mut fill = self.slide().fill;
        if self.fill_editor(ui, &mut fill, false) {
            self.slide_mut().fill = fill;
        }
        if self.slide().picture.is_empty() {
            widgets::small(ui, "For a picture behind everything, right-click one under Pictures.");
        } else {
            let mut alpha = self.slide().picture_alpha * 100.0;
            if widgets::slider_row(ui, "Picture", &mut alpha, 5.0..=100.0, None, "%", 0) {
                self.slide_mut().picture_alpha = alpha / 100.0;
            }
            if widgets::button_ex(ui, Some(Icon::Trash), "Remove the background picture", widgets::Kind::Secondary, true).clicked() {
                self.slide_mut().picture.clear();
            }
        }
        if self.d().slides.len() > 1 && widgets::button_ex(ui, Some(Icon::Layers), "Use on every slide", widgets::Kind::Secondary, true).clicked() {
            let (fill, picture, alpha) = (self.slide().fill, self.slide().picture.clone(), self.slide().picture_alpha);
            for s in &mut self.d_mut().slides {
                (s.fill, s.picture, s.picture_alpha) = (fill, picture.clone(), alpha);
            }
        }
        heading(ui, "Presenting");
        let mut transition = self.slide().transition;
        if row(ui, "Transition", |ui, w| widgets::select(ui, "transition", &mut transition, &named(&Transition::ALL), w)) {
            self.slide_mut().transition = transition;
        }
        if transition == Transition::Morph {
            widgets::small(ui, "Layers that are also on the slide before glide to their new place. Duplicate a slide, then move things on the copy.");
        }
        let mut seconds = self.slide().seconds;
        if widgets::slider_row(ui, "Next after", &mut seconds, 0.0..=60.0, Some(0.0), " s", 0) {
            self.slide_mut().seconds = seconds;
        }
        widgets::small(ui, if seconds > 0.0 { "The next slide comes by itself." } else { "At 0 the slide waits for a click." });
        if self.d().slides.len() > 1 && widgets::button_ex(ui, Some(Icon::Layers), "Same on every slide", widgets::Kind::Secondary, true).clicked() {
            self.d_mut().slides.iter_mut().for_each(|s| (s.transition, s.seconds) = (transition, seconds));
        }
        self.slide_animation(ui);
        let mut repeat = self.d().repeat;
        // The switch stays clear of the scroll bar.
        let room = ui.available_width() - 8.0;
        let switch = ui.scope(|ui| {
            ui.set_max_width(room);
            widgets::toggle_row(ui, &mut repeat, "Start again at the end", "For a screen that runs by itself")
        });
        if switch.inner.changed() {
            let now = ui.input(|i| i.time);
            self.d_mut().repeat = repeat;
            self.touched(now);
        }
        heading(ui, "Speaker notes");
        let width = ui.available_width() - 6.0;
        ui.add(TextEdit::multiline(&mut self.slide_mut().notes).hint_text("What you want to say. Press S while presenting to see it.").desired_width(width).desired_rows(5));
        heading(ui, "Size of the design");
        let size = self.d().size;
        let current = SIZES.iter().position(|s| s.2 == size);
        let mut chosen = current.unwrap_or(SIZES.len());
        let mut options: Vec<(usize, String)> = SIZES.iter().enumerate().map(|(i, s)| (i, format!("{} ({:.0} × {:.0})", s.0, s.2[0], s.2[1]))).collect();
        if current.is_none() {
            options.push((SIZES.len(), format!("{:.0} × {:.0}", size[0], size[1])));
        }
        if widgets::select(ui, "design-size", &mut chosen, &options, width) && chosen < SIZES.len() {
            let (_, _, size, pt) = SIZES[chosen];
            self.finish_typing();
            self.d_mut().resize(size, pt);
            self.view.fit();
        }
        widgets::small(ui, "Everything is fitted to the new size. Undo brings the old one back.");
    }

    /// One entrance for everything on the slide.
    fn slide_animation(&mut self, ui: &mut Ui) {
        if self.slide().items.is_empty() {
            return;
        }
        let first = self.slide().items[0].clone();
        let same = self.slide().items.iter().all(|i| i.entrance == first.entrance);
        let mut choice = same.then_some(first.entrance);
        let mut options: Vec<(Option<Entrance>, String)> = Entrance::ALL.iter().map(|e| (Some(e.0), e.1.to_string())).collect();
        if !same {
            options.push((None, "Different ones".into()));
        }
        if row(ui, "Layers come in", |ui, w| widgets::select(ui, "slide-entrance", &mut choice, &options, w))
            && let Some(entrance) = choice
        {
            self.slide_mut().items.iter_mut().for_each(|i| i.entrance = entrance);
            self.preview();
        }
        if self.slide().items.iter().any(|i| i.entrance != Entrance::None) {
            let mut click = self.slide().items.iter().any(|i| i.entrance != Entrance::None && i.on_click);
            if row(ui, "Start", |ui, _| widgets::segmented(ui, &mut click, &[(false, "By itself"), (true, "On click")])) {
                self.slide_mut().items.iter_mut().filter(|i| i.entrance != Entrance::None).for_each(|i| i.on_click = click);
            }
            if widgets::button_ex(ui, Some(Icon::Play), "Play the slide", widgets::Kind::Secondary, true).clicked() {
                self.preview();
            }
        }
    }

    fn item_settings(&mut self, ui: &mut Ui, app: &mut App) {
        let Some(first) = self.first().cloned() else {
            self.selection.clear();
            return;
        };
        let count = self.selection.len();
        let p = pal();
        ui.horizontal(|ui| {
            icons::icon(ui, if count > 1 { Icon::Layers } else { kind_icon(&first) }, 16.0, p.accent_text);
            let name = if count > 1 { format!("{count} layers") } else { first.label() };
            let text = widgets::elided(ui, &name, theme::bold(13.5), p.text, ui.available_width() - 10.0);
            ui.label(text);
        });
        if self.picked().all(|i| i.locked) {
            widgets::small(ui, "Locked: it cannot be moved or changed.");
            if widgets::button_ex(ui, Some(Icon::Unlock), "Unlock", widgets::Kind::Secondary, true).clicked() {
                self.lock(false);
            }
            return;
        }
        self.style_tiles(ui, &first);
        let shaped = self.picked().any(|i| matches!(i.kind, Kind::Shape(_)));
        let worded = self.picked().any(|i| matches!(i.kind, Kind::Text(_) | Kind::Table(_)) || matches!(&i.kind, Kind::Shape(s) if !s.text.is_empty())) || self.typing.is_some();
        match &first.kind {
            Kind::Picture(_) if count == 1 => self.picture_settings(ui, app, &first),
            Kind::Chart(c) if count == 1 => self.chart_settings(ui, c.clone()),
            Kind::Table(t) if count == 1 => self.table_settings(ui, t.clone()),
            _ => {}
        }
        if worded {
            self.text_settings(ui, &first);
        }
        if shaped {
            self.shape_settings(ui);
        }
        self.line_settings(ui);
        let icon = self.picked().find_map(|i| if let Kind::Icon(a) = &i.kind { Some((a.color, a.weight)) } else { None });
        if let Some((mut color, mut weight)) = icon {
            heading(ui, "Icon");
            if self.color_row(ui, "Colour", &mut color) {
                self.each(|i| if let Kind::Icon(a) = &mut i.kind { a.color = color });
            }
            if widgets::slider_row(ui, "Thickness", &mut weight, 0.5..=4.0, Some(2.0), "", 1) {
                self.each(|i| if let Kind::Icon(a) = &mut i.kind { a.weight = weight });
            }
        }
        let ink = self.picked().find_map(|i| if let Kind::Ink(a) = &i.kind { Some((a.color, a.width)) } else { None });
        if let Some((mut color, mut width)) = ink {
            heading(ui, "Drawing");
            if self.color_row(ui, "Colour", &mut color) {
                self.each(|i| if let Kind::Ink(a) = &mut i.kind { a.color = color });
            }
            if widgets::slider_row(ui, "Width", &mut width, 1.0..=80.0, None, "", 0) {
                self.each(|i| if let Kind::Ink(a) = &mut i.kind { a.width = width });
            }
        }
        widgets::fold(ui, "Position and size", |ui| self.place_settings(ui, &first, count));
        widgets::fold(ui, "Effects", |ui| self.effect_settings(ui, &first));
        widgets::fold(ui, "Animation", |ui| self.animation_settings(ui, &first));
    }

    /// Ready-made looks for the kind of layer that is chosen.
    fn style_tiles(&mut self, ui: &mut Ui, first: &Item) {
        let look = self.d().look.clone();
        let ready = super::styles::all(first, &look, self.unit());
        if ready.is_empty() {
            return;
        }
        let key = super::panels::key_of(&look);
        let kind = std::mem::discriminant(&first.kind);
        let form = match &first.kind {
            Kind::Shape(s) => format!("{:?}{}", s.kind, s.path.is_empty()),
            Kind::Line(l) => format!("{:?}", l.way),
            Kind::Chart(c) => c.round().to_string(),
            _ => String::new(),
        };
        let mut chosen = None;
        widgets::fold(ui, "Ready-made styles", |ui| {
            let count = ready.len();
            super::panels::tiles(ui, count, 4, 50.0, |ui, i, rect, response| {
                super::tile_frame(ui, rect, &response, false);
                ui.painter().rect_filled(rect.shrink(3.0), CornerRadius::same(7), theme::rgb(look.colors[0]));
                let style = &ready[i];
                if let Some((texture, size)) = self.paint.art(ui.ctx(), &format!("style{kind:?}{form}{i}{key}"), rect.shrink(6.0).size(), || super::styles::sample(style, first, &look)) {
                    super::panels::picture(ui, &texture, egui::Rect::from_center_size(rect.center(), size), 0);
                }
                let response = response.on_hover_text(style.name);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, style.name));
                if response.clicked() {
                    chosen = Some(i);
                }
            });
        });
        if let Some(i) = chosen {
            self.finish_typing();
            let style = &ready[i];
            self.each(|item| {
                if std::mem::discriminant(&item.kind) == kind {
                    (style.apply)(item);
                }
            });
        }
    }

    fn place_settings(&mut self, ui: &mut Ui, first: &Item, count: usize) {
        let what = if self.units().len() > 1 { "with each other" } else { "on the slide" };
        widgets::small(ui, format!("Align {what}"));
        let sides = [(Icon::ObjLeft, "Left", false), (Icon::ObjCenter, "Centre", false), (Icon::ObjRight, "Right", false), (Icon::ObjTop, "Top", false), (Icon::ObjMiddle, "Middle", false), (Icon::ObjBottom, "Bottom", false)];
        if let Some(i) = widgets::icon_row(ui, &sides) {
            self.line_up(i);
        }
        if self.units().len() > 2
            && let Some(i) = widgets::icon_row(ui, &[(Icon::SpreadH, "Equal gaps next to each other", false), (Icon::SpreadV, "Equal gaps below each other", false)])
        {
            self.spread(i);
        }
        if count > 1 {
            return;
        }
        let number = |ui: &mut Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str, w: f32| {
            ui.add_sized([w, widgets::control_height(ui)], DragValue::new(v).range(range).max_decimals(0).prefix(format!("{label}  ")).suffix(suffix.to_string())).changed()
        };
        let mut n = first.clone();
        let width = (ui.available_width() - 14.0) / 2.0;
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            changed |= number(ui, "X", &mut n.x, -20000.0..=20000.0, "", width);
            changed |= number(ui, "Y", &mut n.y, -20000.0..=20000.0, "", width);
        });
        let fixed = matches!(first.kind, Kind::Text(_));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let ratio = first.w / first.h.max(0.01);
            let keep = self.keep_ratio && !fixed;
            if number(ui, "W", &mut n.w, 4.0..=20000.0, "", width) {
                changed = true;
                if keep {
                    n.h = n.w / ratio;
                }
            }
            ui.add_enabled_ui(!fixed, |ui| {
                if number(ui, "H", &mut n.h, 4.0..=20000.0, "", width) {
                    changed = true;
                    if keep {
                        n.w = n.h * ratio;
                    }
                }
            });
        });
        if !fixed {
            widgets::check(ui, &mut self.keep_ratio, "Keep the proportions");
        }
        let mut angle = (n.angle + 180.0).rem_euclid(360.0) - 180.0;
        if widgets::slider_row(ui, "Rotation", &mut angle, -180.0..=180.0, Some(0.0), "°", 0) {
            n.angle = angle.rem_euclid(360.0);
            changed = true;
        }
        if !matches!(n.kind, Kind::Text(_) | Kind::Table(_) | Kind::Chart(_) | Kind::Line(_))
            && let Some(i) = widgets::icon_row(ui, &[(Icon::FlipH, "Mirror left and right", n.flip[0]), (Icon::FlipV, "Mirror top and bottom", n.flip[1])])
        {
            n.flip[i] = !n.flip[i];
            changed = true;
        }
        if changed {
            self.each(|i| *i = n.clone());
        }
    }

    fn effect_settings(&mut self, ui: &mut Ui, first: &Item) {
        let mut opacity = first.opacity * 100.0;
        if widgets::slider_row(ui, "Opacity", &mut opacity, 0.0..=100.0, Some(100.0), "%", 0) {
            self.each(|i| i.opacity = opacity / 100.0);
        }
        let mut on = first.shadow.is_some();
        if widgets::toggle_row(ui, &mut on, "Shadow", "").changed() {
            let u = self.unit();
            self.each(|i| i.shadow = on.then_some(Shadow { x: 0.0, y: 10.0 * u, blur: 28.0 * u, color: [0; 3], alpha: 0.3 }));
        }
        if let Some(mut s) = first.shadow.filter(|_| on) {
            let before = s;
            self.color_row(ui, "Colour", &mut s.color);
            let mut strength = s.alpha * 100.0;
            if widgets::slider_row(ui, "Strength", &mut strength, 0.0..=100.0, None, "%", 0) {
                s.alpha = strength / 100.0;
            }
            widgets::slider_row(ui, "Softness", &mut s.blur, 0.0..=120.0, None, "", 0);
            widgets::slider_row(ui, "Sideways", &mut s.x, -80.0..=80.0, Some(0.0), "", 0);
            widgets::slider_row(ui, "Down", &mut s.y, -80.0..=80.0, Some(0.0), "", 0);
            if s != before {
                self.each(|i| i.shadow = Some(s));
            }
        }
        let mut link = first.link.clone();
        if row(ui, "Link", |ui, w| widgets::text_input(ui, &mut link, "www.example.com", w)).changed() {
            self.each(|i| i.link = link.clone());
        }
    }

    fn animation_settings(&mut self, ui: &mut Ui, first: &Item) {
        let mut entrance = first.entrance;
        if row(ui, "Comes in", |ui, w| widgets::select(ui, "entrance", &mut entrance, &named(&Entrance::ALL), w)) {
            self.each(|i| i.entrance = entrance);
            self.preview();
        }
        if entrance != Entrance::None {
            let mut click = first.on_click;
            if row(ui, "Starts", |ui, _| widgets::segmented(ui, &mut click, &[(false, "By itself"), (true, "On click")])) {
                self.each(|i| i.on_click = click);
            }
            let mut delay = first.delay;
            if widgets::slider_row(ui, "Wait", &mut delay, 0.0..=10.0, Some(0.0), " s", 1) {
                self.each(|i| i.delay = delay);
            }
        }
        let mut motion = first.motion;
        if row(ui, "Then moves", |ui, w| widgets::select(ui, "motion", &mut motion, &named(&Motion::ALL), w)) {
            self.each(|i| i.motion = motion);
            self.preview();
        }
        if widgets::button_ex(ui, Some(Icon::Play), "Play the slide", widgets::Kind::Secondary, true).clicked() {
            self.preview();
        }
        widgets::small(ui, "Layers come in from the bottom of the layer list to the top.");
    }

    fn text_settings(&mut self, ui: &mut Ui, first: &Item) {
        let Some(style) = self.style_now() else { return };
        heading(ui, "Text");
        let width = ui.available_width() - 6.0;
        let mut font = style.font.clone();
        if self.font_menu(ui, &mut font, width) {
            self.restyle(|s| s.font = font.clone());
        }
        // Sizes are shown in points, as in other programs.
        let pt = self.d().pt;
        let mut size = (style.size * pt * 10.0).round() / 10.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let each = width - 40.0;
            let before = size;
            if widgets::icon_button_sized(ui, Icon::Minus, "Smaller", true, false, 28.0).clicked() {
                size = (size - if size > 40.0 { 4.0 } else { 1.0 }).max(2.0);
            }
            ui.add_sized([each - 34.0, widgets::control_height(ui)], DragValue::new(&mut size).range(2.0..=900.0).speed(0.3).max_decimals(1).suffix(" pt"));
            if widgets::icon_button_sized(ui, Icon::Plus, "Larger", true, false, 28.0).clicked() {
                size += if size >= 40.0 { 4.0 } else { 1.0 };
            }
            if size != before {
                self.restyle(|s| s.size = size / pt);
            }
        });
        let mut color = style.color;
        if self.color_row(ui, "Colour", &mut color) {
            self.restyle(|s| s.color = color);
        }
        let looks = [(Icon::Bold, "Bold (Ctrl+B)", style.bold), (Icon::Italic, "Italic (Ctrl+I)", style.italic), (Icon::Underline, "Underline (Ctrl+U)", style.underline), (Icon::Strike, "Strike through", style.strike)];
        match widgets::icon_row(ui, &looks) {
            Some(0) => self.restyle(|s| s.bold = !style.bold),
            Some(1) => self.restyle(|s| s.italic = !style.italic),
            Some(2) => self.restyle(|s| s.underline = !style.underline),
            Some(3) => self.restyle(|s| s.strike = !style.strike),
            _ => {}
        }
        let align = match &first.kind {
            Kind::Table(t) => t.align,
            _ => first.text().map(|t| t.align).unwrap_or_default(),
        };
        const SIDES: [Align; 4] = [Align::Left, Align::Center, Align::Right, Align::Justify];
        let sides = [(Icon::TextLeft, "Left", align == SIDES[0]), (Icon::TextCenter, "Centre", align == SIDES[1]), (Icon::TextRight, "Right", align == SIDES[2]), (Icon::TextJustify, "Both sides", align == SIDES[3])];
        if let Some(i) = widgets::icon_row(ui, &sides) {
            self.each(|item| match &mut item.kind {
                Kind::Table(t) => t.align = SIDES[i],
                _ => {
                    if let Some(t) = item.text_mut() {
                        t.align = SIDES[i];
                    }
                }
            });
        }
        let Some(text) = first.text().cloned() else { return };
        const LISTS: [List; 3] = [List::None, List::Bullets, List::Numbers];
        let lists = [(Icon::Type, "No list", text.list == LISTS[0]), (Icon::List, "Bullets", text.list == LISTS[1]), (Icon::Numbers, "Numbers", text.list == LISTS[2])];
        if let Some(i) = widgets::icon_row(ui, &lists) {
            self.each(|item| {
                if let Some(t) = item.text_mut() {
                    t.list = LISTS[i];
                }
            });
        }
        widgets::fold(ui, "Spacing and text effects", |ui| {
            let mut t = text.clone();
            widgets::slider_row(ui, "Lines", &mut t.leading, 0.7..=2.5, Some(1.2), "", 2);
            widgets::slider_row(ui, "Letters", &mut t.spacing, -100.0..=600.0, Some(0.0), "", 0);
            widgets::slider_row(ui, "Paragraphs", &mut t.gap, 0.0..=120.0, Some(0.0), "", 0);
            if matches!(first.kind, Kind::Shape(_)) {
                widgets::slider_row(ui, "Margin", &mut t.pad, 0.0..=160.0, None, "", 0);
                let places = [(Icon::ObjTop, "Text at the top", t.valign == VAlign::Top), (Icon::ObjMiddle, "Text in the middle", t.valign == VAlign::Middle), (Icon::ObjBottom, "Text at the bottom", t.valign == VAlign::Bottom)];
                if let Some(i) = widgets::icon_row(ui, &places) {
                    t.valign = [VAlign::Top, VAlign::Middle, VAlign::Bottom][i];
                }
            }
            let [_, _, _, _, a, b] = self.d().look.colors;
            // Keeps the colour that was chosen when another effect is tried.
            let own = match t.effect {
                Effect::Highlight(c) | Effect::Splice(c) | Effect::Echo(c) | Effect::Glitch(c, _) | Effect::Block(c) | Effect::Sticker(c) | Effect::Neon(c) => Some(c),
                _ => None,
            };
            let effects = [
                ("None", Effect::None),
                ("Outline", Effect::Outline),
                ("Marked", Effect::Highlight(own.unwrap_or(b))),
                ("Splice", Effect::Splice(own.unwrap_or(b))),
                ("Echo", Effect::Echo(own.unwrap_or(b))),
                ("Glitch", Effect::Glitch(own.unwrap_or(a), if let Effect::Glitch(_, x) = t.effect { x } else { b })),
                ("Block", Effect::Block(own.unwrap_or(b))),
                ("Sticker", Effect::Sticker(own.unwrap_or(b))),
                ("Neon", Effect::Neon(own.unwrap_or(a))),
            ];
            widgets::small(ui, "Effect");
            let same = |e: &Effect| std::mem::discriminant(e) == std::mem::discriminant(&t.effect);
            if let Some(i) = widgets::chips(ui, effects.iter().map(|(name, e)| (name.to_string(), same(e)))) {
                t.effect = effects[i].1;
            }
            match &mut t.effect {
                Effect::None | Effect::Outline => {}
                Effect::Glitch(a, b) => {
                    self.color_row(ui, "Colour", a);
                    self.color_row(ui, "Second", b);
                }
                Effect::Highlight(c) | Effect::Splice(c) | Effect::Echo(c) | Effect::Block(c) | Effect::Sticker(c) | Effect::Neon(c) => _ = self.color_row(ui, "Colour", c),
            }
            if matches!(first.kind, Kind::Text(_)) {
                let mut bend = t.curve * 100.0;
                if widgets::slider_row(ui, "Bend", &mut bend, -100.0..=100.0, Some(0.0), "%", 0) {
                    t.curve = if bend.abs() < 1.5 { 0.0 } else { bend / 100.0 };
                }
            }
            if t != text {
                self.each(|i| {
                    let free = matches!(i.kind, Kind::Text(_));
                    if free && t.curve == 0.0 {
                        *i = i.straight();
                    }
                    if let Some(x) = i.text_mut() {
                        (x.leading, x.spacing, x.gap, x.pad, x.valign, x.effect) = (t.leading, t.spacing, t.gap, t.pad, t.valign, t.effect);
                        if free {
                            x.curve = t.curve;
                        }
                    }
                });
            }
        });
    }

    fn border_editor(&self, ui: &mut Ui, b: &mut Border) -> bool {
        let before = *b;
        if widgets::slider_row(ui, "Border", &mut b.width, 0.0..=60.0, Some(0.0), "", 0) && before.width == 0.0 {
            b.color = self.d().look.colors[2];
        }
        if b.width > 0.0 {
            self.color_row(ui, "Colour", &mut b.color);
            row(ui, "Kind", |ui, w| widgets::select(ui, "dash", &mut b.dash, &named(&DASHES), w));
        }
        *b != before
    }

    /// Pictures of all shapes, to change one into another.
    fn shape_menu(&self, ui: &mut Ui, kind: &mut ShapeKind) -> bool {
        let before = *kind;
        row(ui, "Shape", |ui, w| {
            let button = widgets::dropdown(ui, before.label(), w);
            egui::Popup::menu(&button).width(252.0).show(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                for line in ShapeKind::ALL.chunks(6) {
                    ui.horizontal(|ui| {
                        for k in line {
                            let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                            let t = super::tile_frame(ui, rect, &response, *k == before);
                            paint_shape(ui, rect.shrink(9.0), *k, theme::mix(pal().soft, pal().accent_text, t));
                            if response.on_hover_text(k.label()).clicked() {
                                *kind = *k;
                                ui.close();
                            }
                        }
                    });
                }
            });
        });
        *kind != before
    }

    fn shape_settings(&mut self, ui: &mut Ui) {
        let Some((shape, small)) = self.picked().find_map(|i| if let Kind::Shape(s) = &i.kind { Some((s.clone(), i.w.min(i.h))) } else { None }) else { return };
        heading(ui, "Shape");
        let mut fill = shape.fill;
        if self.fill_editor(ui, &mut fill, true) {
            self.each(|i| if let Kind::Shape(s) = &mut i.kind { s.fill = fill });
        }
        let mut border = shape.border;
        if self.border_editor(ui, &mut border) {
            self.each(|i| if let Kind::Shape(s) = &mut i.kind { s.border = border });
        }
        if !shape.code.is_empty() {
            let (mut text, mut round) = (shape.code.clone(), shape.radius > 0.0);
            let width = ui.available_width() - 6.0;
            widgets::small(ui, "Web address or text in the code");
            let mut changed = widgets::text_input(ui, &mut text, "https://www.example.com", width).changed();
            changed |= widgets::segmented_wide(ui, &mut round, &[(false, "Squares"), (true, "Dots")]);
            if changed && !text.trim().is_empty() {
                match super::tools::qr_shape(&text, round, shape.fill) {
                    Some(new) => self.each(|i| if let Kind::Shape(s) = &mut i.kind && !s.code.is_empty() { (s.path, s.code, s.radius) = (new.path.clone(), new.code.clone(), new.radius) }),
                    None => _ = widgets::small(ui, "This text is too long for a QR code."),
                }
            }
            return;
        }
        if shape.path.is_empty() {
            let mut kind = shape.kind;
            if self.shape_menu(ui, &mut kind) {
                self.each(|i| if let Kind::Shape(s) = &mut i.kind { s.kind = kind });
            }
            if shape.kind == ShapeKind::Rect {
                let mut part = (shape.radius / (small / 2.0).max(1.0) * 100.0).min(100.0);
                if widgets::slider_row(ui, "Corners", &mut part, 0.0..=100.0, Some(0.0), "%", 0) {
                    self.each(|i| {
                        let half = i.w.min(i.h) / 2.0;
                        if let Kind::Shape(s) = &mut i.kind {
                            s.radius = half * part / 100.0;
                        }
                    });
                }
            }
        }
        if shape.text.is_empty() && self.typing.is_none() {
            widgets::small(ui, "Double-click the shape to write in it.");
        }
    }

    fn line_settings(&mut self, ui: &mut Ui) {
        let Some(line) = self.picked().find_map(|i| if let Kind::Line(l) = &i.kind { Some(l.clone()) } else { None }) else { return };
        heading(ui, "Line");
        let mut l = line.clone();
        self.color_row(ui, "Colour", &mut l.stroke.color);
        widgets::slider_row(ui, "Width", &mut l.stroke.width, 1.0..=60.0, None, "", 0);
        row(ui, "Run", |ui, w| widgets::select(ui, "line-way", &mut l.way, &named(&Way::ALL), w));
        row(ui, "Kind", |ui, w| widgets::select(ui, "line-dash", &mut l.stroke.dash, &named(&DASHES), w));
        let tips = named(&[(Tip::None, "Nothing"), (Tip::Arrow, "Arrow"), (Tip::Circle, "Point"), (Tip::Bar, "Bar")]);
        row(ui, "Start", |ui, w| widgets::select(ui, "tip-start", &mut l.start, &tips, w));
        row(ui, "End", |ui, w| widgets::select(ui, "tip-end", &mut l.end, &tips, w));
        if l != line {
            self.each(|i| if let Kind::Line(x) = &mut i.kind { *x = l.clone() });
        }
    }

    fn picture_settings(&mut self, ui: &mut Ui, app: &mut App, item: &Item) {
        let Kind::Picture(pic) = &item.kind else { return };
        heading(ui, "Picture");
        let ctx = ui.ctx().clone();
        let mut n = pic.clone();
        let empty = pic.asset.is_empty();
        if empty {
            widgets::small(ui, "An empty frame: drop a picture on it, or choose artwork under Pictures.");
            if widgets::button_ex(ui, Some(Icon::Upload), "Choose a picture", widgets::Kind::Primary, true).clicked() {
                self.pick_pictures(&ctx, app);
            }
        } else {
            if crate::design::art::is_sample(&pic.asset) {
                widgets::small(ui, "A sample from the template: drop your own picture on it.");
            }
            let on = self.cropping == Some(item.id);
            let picked = widgets::button_row(ui, &[(Some(if on { Icon::Check } else { Icon::Crop }), if on { "Done" } else { "Crop" }, if on { widgets::Kind::Primary } else { widgets::Kind::Secondary }, true), (Some(Icon::Refresh), "Replace", widgets::Kind::Secondary, true)]);
            match picked {
                Some(0) => self.cropping = if on { None } else { Some(item.id) },
                Some(1) => {
                    if let Some(file) = crate::ui::FileDialog::new().set_title("Replace the picture").add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"]).pick_file() {
                        match std::fs::read(&file).map_err(anyhow::Error::from).and_then(|b| self.d_mut().add_picture(&b, &file.to_string_lossy())) {
                            Ok(key) => {
                                if let Some(a) = self.d().assets.get(&key) {
                                    n.crop = super::cover(a.size[0] as f32 / a.size[1] as f32, item.w / item.h);
                                }
                                n.asset = key;
                            }
                            Err(e) => app.notify(format!("{e:#}"), crate::ui::app::ToastKind::Error),
                        }
                    }
                }
                _ => {}
            }
            if on && let Some(a) = self.d().assets.get(&pic.asset) {
                let most = super::cover(a.size[0] as f32 / a.size[1] as f32, item.w / item.h);
                let mut zoom = (most[2] / pic.crop[2] * 100.0).max(100.0);
                if widgets::slider_row(ui, "Zoom", &mut zoom, 100.0..=800.0, Some(100.0), "%", 0) {
                    self.zoom_crop(item.id, zoom / (most[2] / pic.crop[2] * 100.0));
                    return;
                }
                widgets::small(ui, "Drag the picture to choose what shows. The mouse wheel zooms.");
            }
        }
        self.shape_menu(ui, &mut n.mask);
        if n.mask == ShapeKind::Rect {
            let half = item.w.min(item.h) / 2.0;
            let mut part = (n.radius / half.max(1.0) * 100.0).min(100.0);
            if widgets::slider_row(ui, "Corners", &mut part, 0.0..=100.0, Some(0.0), "%", 0) {
                n.radius = half * part / 100.0;
            }
        }
        self.border_editor(ui, &mut n.border);
        if !empty {
            widgets::fold(ui, "Colours of the picture", |ui| {
                const LOOKS: [(&str, [f32; 5]); 8] = [
                    ("Original", [0.0; 5]),
                    ("Vivid", [0.03, 0.15, 0.35, 0.0, 0.0]),
                    ("Warm", [0.03, 0.05, 0.1, 0.35, 0.0]),
                    ("Cool", [0.0, 0.05, 0.0, -0.35, 0.0]),
                    ("Black and white", [0.0, 0.1, -1.0, 0.0, 0.0]),
                    ("Faded", [0.05, -0.1, -0.2, 0.05, 0.4]),
                    ("Strong", [-0.03, 0.4, 0.1, 0.0, 0.0]),
                    ("Soft", [0.12, -0.2, -0.1, 0.1, 0.1]),
                ];
                let make = |v: [f32; 5]| Adjust { brightness: v[0], contrast: v[1], saturation: v[2], warmth: v[3], fade: v[4] };
                if let Some(i) = widgets::chips(ui, LOOKS.iter().map(|l| (l.0.to_string(), make(l.1) == n.adjust))) {
                    n.adjust = make(LOOKS[i].1);
                }
                let a = &mut n.adjust;
                for (label, v, low) in [("Brightness", &mut a.brightness, -100.0), ("Contrast", &mut a.contrast, -100.0), ("Saturation", &mut a.saturation, -100.0), ("Warmth", &mut a.warmth, -100.0), ("Fade", &mut a.fade, 0.0)] {
                    let mut x = *v * 100.0;
                    if widgets::slider_row(ui, label, &mut x, low..=100.0, Some(0.0), "", 0) {
                        *v = x / 100.0;
                    }
                }
            });
        }
        if n != *pic {
            self.each(|i| i.kind = Kind::Picture(n.clone()));
        }
    }

    fn table_settings(&mut self, ui: &mut Ui, table: Table) {
        heading(ui, "Table");
        let mut t = table.clone();
        let (r, c) = self.table_cell().unwrap_or((t.rows.len() - 1, t.columns.len() - 1));
        let (rows, columns) = (t.rows.len(), t.columns.len());
        widgets::small(ui, "Double-click a cell to type. Tab goes to the next one.");
        match widgets::button_row(ui, &[(Some(Icon::Plus), "Row", widgets::Kind::Secondary, rows < 60), (Some(Icon::Minus), "Row", widgets::Kind::Secondary, rows > 1)]) {
            Some(0) => t.rows.insert(r.min(rows - 1) + 1, vec![String::new(); columns]),
            Some(1) => _ = t.rows.remove(r.min(rows - 1)),
            _ => {}
        }
        match widgets::button_row(ui, &[(Some(Icon::Plus), "Column", widgets::Kind::Secondary, columns < 20), (Some(Icon::Minus), "Column", widgets::Kind::Secondary, columns > 1)]) {
            Some(0) => {
                let at = c.min(columns - 1) + 1;
                let share = t.columns.iter().sum::<f32>() / columns as f32;
                t.columns.insert(at, share);
                t.rows.iter_mut().for_each(|r| r.insert(at.min(r.len()), String::new()));
            }
            Some(1) => {
                let at = c.min(columns - 1);
                t.columns.remove(at);
                t.rows.iter_mut().for_each(|r| {
                    if at < r.len() {
                        r.remove(at);
                    }
                });
            }
            _ => {}
        }
        if (t.rows.len(), t.columns.len()) != (rows, columns) {
            // The cell with the caret may be gone.
            self.finish_typing();
        }
        widgets::check(ui, &mut t.header, "First row is a heading");
        if t.header {
            self.color_row(ui, "Heading", &mut t.header_fill);
            self.color_row(ui, "Its text", &mut t.header_ink);
        }
        self.color_row(ui, "Rows", &mut t.fill);
        self.color_row(ui, "Every second", &mut t.band);
        self.color_row(ui, "Lines", &mut t.lines);
        widgets::slider_row(ui, "Line width", &mut t.line_width, 0.0..=12.0, None, "", 0);
        if t != table {
            self.each(|i| i.kind = Kind::Table(t.clone()));
        }
    }

    fn chart_settings(&mut self, ui: &mut Ui, chart: Chart) {
        heading(ui, "Chart");
        let mut c = chart.clone();
        row(ui, "Kind", |ui, w| widgets::select(ui, "chart-kind", &mut c.kind, &named(&ChartKind::ALL), w));
        widgets::small(ui, "Numbers");
        // One column for the names, one for each series.
        let width = ui.available_width() - 6.0;
        let name = (width * 0.32).max(70.0);
        let each = ((width - name) / c.series.len().max(1) as f32 - 4.0).max(54.0);
        let mut drop: (Option<usize>, Option<usize>) = (None, None);
        egui::ScrollArea::horizontal().id_salt("chart-data").auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("chart-grid").spacing(vec2(4.0, 4.0)).show(ui, |ui| {
                ui.allocate_exact_size(vec2(name, 4.0), Sense::hover());
                for (s, series) in c.series.iter_mut().enumerate() {
                    let field = widgets::text_input(ui, &mut series.name, "Name", each);
                    field.context_menu(|ui| {
                        widgets::menu_setup(ui, 170.0);
                        if widgets::command(ui, Icon::Trash, "Remove this series", "", true) {
                            drop.1 = Some(s);
                        }
                    });
                }
                ui.end_row();
                for r in 0..c.labels.len() {
                    let field = widgets::text_input(ui, &mut c.labels[r], "Name", name);
                    field.context_menu(|ui| {
                        widgets::menu_setup(ui, 170.0);
                        if widgets::command(ui, Icon::Trash, "Remove this row", "", true) {
                            drop.0 = Some(r);
                        }
                    });
                    for series in &mut c.series {
                        series.values.resize(c.labels.len(), 0.0);
                        ui.add_sized([each, widgets::control_height(ui)], DragValue::new(&mut series.values[r]).speed(0.5).max_decimals(2));
                    }
                    ui.end_row();
                }
            });
        });
        let (rows, series) = (c.labels.len(), c.series.len());
        match widgets::button_row(ui, &[(Some(Icon::Plus), "Row", widgets::Kind::Secondary, rows < 40), (Some(Icon::Minus), "Row", widgets::Kind::Secondary, rows > 1)]) {
            Some(0) => {
                c.labels.push(format!("Item {}", rows + 1));
                c.series.iter_mut().for_each(|s| s.values.push(10.0));
            }
            Some(1) => drop.0 = Some(rows - 1),
            _ => {}
        }
        if !c.round() {
            match widgets::button_row(ui, &[(Some(Icon::Plus), "Series", widgets::Kind::Secondary, series < 6), (Some(Icon::Minus), "Series", widgets::Kind::Secondary, series > 1)]) {
                Some(0) => c.series.push(Series { name: format!("Series {}", series + 1), values: vec![10.0; rows] }),
                Some(1) => drop.1 = Some(series - 1),
                _ => {}
            }
        }
        if let Some(r) = drop.0.filter(|_| rows > 1) {
            c.labels.remove(r);
            c.series.iter_mut().for_each(|s| _ = s.values.remove(r));
        }
        if let Some(s) = drop.1.filter(|_| series > 1) {
            c.series.remove(s);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            widgets::row_label(ui, "Before, after");
            let half = (ui.available_width() - 12.0) / 2.0;
            widgets::text_input(ui, &mut c.unit[0], "₱", half);
            widgets::text_input(ui, &mut c.unit[1], "%", half);
        });
        widgets::check(ui, &mut c.values, "Show the numbers");
        widgets::check(ui, &mut c.legend, "Show the legend");
        if !c.round() {
            widgets::check(ui, &mut c.grid, "Show lines behind the chart");
        }
        widgets::fold(ui, "Colours and text", |ui| {
            let many = if c.round() { c.labels.len() } else { c.series.len() }.max(1);
            for i in 0..many {
                let mut color = c.color(i);
                let label = if c.round() { c.labels.get(i) } else { c.series.get(i).map(|s| &s.name) }.cloned().unwrap_or_default();
                if self.color_row(ui, &label.chars().take(13).collect::<String>(), &mut color) {
                    let all: Vec<Rgb> = (0..many.max(c.colors.len())).map(|n| c.color(n)).collect();
                    c.colors = all;
                    c.colors[i] = color;
                }
            }
            self.color_row(ui, "Text", &mut c.ink);
            let width = ui.available_width() - 6.0;
            self.font_menu(ui, &mut c.font, width);
            let pt = self.d().pt;
            let mut size = c.size * pt;
            if widgets::slider_row(ui, "Text size", &mut size, 4.0..=60.0, None, " pt", 0) {
                c.size = size / pt;
            }
        });
        if c != chart {
            self.each(|i| i.kind = Kind::Chart(c.clone()));
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Layers

    fn layers_list(&mut self, ui: &mut Ui) {
        const ROW: f32 = 40.0;
        let p = pal();
        let ctx = ui.ctx().clone();
        // The topmost layer comes first.
        let list: Vec<Item> = self.slide().items.iter().rev().cloned().collect();
        if list.is_empty() {
            widgets::empty_state(ui, Icon::Layers, "No layers yet", "Everything you add to the slide shows up here, the topmost first.");
            return;
        }
        widgets::small(ui, "Topmost first. Drag to change the order, double-click to rename.");
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), list.len() as f32 * ROW), Sense::hover());
        let pointer = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
        let from = self.layer_drag.and_then(|id| list.iter().position(|i| i.id == id));
        let target = from.map(|_| (((pointer.y - area.top()) / ROW).floor().max(0.0) as usize).min(list.len() - 1));
        let mut rename: Option<(u64, String)> = None;
        for (i, item) in list.iter().enumerate() {
            let place = match (from, target) {
                (Some(f), Some(t)) if i != f => {
                    if f < i && i <= t { i - 1 } else if t <= i && i < f { i + 1 } else { i }
                }
                _ => i,
            };
            let held = from == Some(i);
            let y = anim::value(&ctx, egui::Id::unique(("layer", item.id)), place as f32, 0.12) * ROW;
            let top = if held { pointer.y - ROW / 2.0 } else { area.top() + y };
            let rect = Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), ROW - 4.0));
            let response = ui.interact(rect, egui::Id::unique(("layer-row", item.id)), Sense::click_and_drag());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let on = self.selection.contains(&item.id);
            let t = anim::toggle(&ctx, response.id, response.hovered());
            let fill = if on { p.accent_soft } else { theme::mix(p.panel, p.surface2, t.max(held as u8 as f32)) };
            ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
            if held {
                ui.painter().rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.5, p.accent), StrokeKind::Inside);
            }
            let mut x = rect.left() + 8.0;
            if let Some(g) = item.group {
                // Members of a group hang on a coloured line.
                let hue = (g % 360) as f32 / 360.0;
                let color = egui::Color32::from(egui::ecolor::Hsva::new(hue, 0.6, if p.dark { 0.8 } else { 0.7 }, 1.0));
                ui.painter().rect_filled(Rect::from_min_size(pos2(x - 3.0, rect.top() + 4.0), vec2(3.0, rect.height() - 8.0)), CornerRadius::same(2), color);
                x += 6.0;
            }
            let ink = if item.hidden { p.weak } else if on { p.accent_text } else { p.text };
            icons::paint(ui.painter(), Rect::from_center_size(pos2(x + 10.0, rect.center().y), Vec2::splat(16.0)), kind_icon(item), if on { p.accent_text } else { p.soft });
            let end = rect.right() - 62.0;
            if self.renaming.as_ref().is_some_and(|r| r.0 == item.id) {
                if let Some((id, name)) = &mut self.renaming {
                    let field = Rect::from_min_max(pos2(x + 26.0, rect.top() + 3.0), pos2(end - 2.0, rect.bottom() - 3.0));
                    let edit = ui.put(field, TextEdit::singleline(name).margin(egui::Margin::symmetric(6, 4)));
                    if !edit.has_focus() && !edit.lost_focus() {
                        edit.request_focus();
                    }
                    if edit.lost_focus() {
                        rename = Some((*id, name.clone()));
                    }
                }
            } else {
                let galley = widgets::elided(ui, &item.label(), egui::FontId::proportional(12.5), ink, end - x - 28.0);
                ui.painter().galley(pos2(x + 28.0, rect.center().y - galley.size().y / 2.0), galley, ink);
            }
            for (n, (icon, tip, lit)) in [(if item.hidden { Icon::EyeOff } else { Icon::Eye }, if item.hidden { "Show" } else { "Hide" }, item.hidden), (if item.locked { Icon::Lock } else { Icon::Unlock }, if item.locked { "Unlock" } else { "Lock" }, item.locked)].into_iter().enumerate() {
                let spot = Rect::from_center_size(pos2(rect.right() - 44.0 + n as f32 * 27.0, rect.center().y), Vec2::splat(25.0));
                let button = ui.interact(spot, response.id.with(n), Sense::click());
                let hover = anim::toggle(&ctx, button.id, button.hovered());
                ui.painter().rect_filled(spot, CornerRadius::same(7), p.btn_hover.gamma_multiply(hover));
                let quiet = theme::mix(p.weak, p.text, hover).gamma_multiply(if lit { 1.0 } else { 0.35 + 0.65 * t.max(hover) });
                icons::paint(ui.painter(), Rect::from_center_size(spot.center(), Vec2::splat(14.0)), icon, if lit { p.accent_text } else { quiet });
                if button.on_hover_text(tip).clicked()
                    && let Some(i) = self.slide_mut().item_mut(item.id)
                {
                    if n == 0 { i.hidden = !i.hidden } else { i.locked = !i.locked }
                }
            }
            if response.double_clicked() {
                self.renaming = Some((item.id, item.label()));
            } else if response.clicked() {
                let many = ctx.input(|i| i.modifiers.shift || i.modifiers.command);
                let mut ids = if many { self.selection.clone() } else { Vec::new() };
                if many && on { ids.retain(|i| *i != item.id) } else { ids.push(item.id) }
                self.select(ids);
                self.inside = item.group;
                self.side = Side::Layers;
            }
            if response.drag_started() {
                self.finish_typing();
                self.layer_drag = Some(item.id);
            }
        }
        if let Some((id, name)) = rename {
            self.renaming = None;
            if let Some(i) = self.slide_mut().item_mut(id)
                && name != i.label()
            {
                i.name = name.trim().chars().take(60).collect();
            }
        }
        if let (Some(from), Some(to)) = (from, target) {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            ctx.request_repaint();
            if ctx.input(|i| !i.pointer.primary_down()) {
                self.layer_drag = None;
                let items = &mut self.slide_mut().items;
                let n = items.len();
                let mut item = items.remove(n - 1 - from);
                let at = n - 1 - to;
                // Between two members of a group it joins them, elsewhere it leaves its group.
                let around = (at.checked_sub(1).and_then(|i| items.get(i)).and_then(|i| i.group), items.get(at).and_then(|i| i.group));
                item.group = match around {
                    (Some(a), Some(b)) if a == b => Some(a),
                    (a, b) if item.group.is_some() && (a == item.group || b == item.group) => item.group,
                    _ => None,
                };
                items.insert(at, item);
            }
        }
    }
}
