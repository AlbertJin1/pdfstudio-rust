//! Left side: templates, elements, text, pictures, drawing and styles.

use egui::{Align2, Color32, CornerRadius, Frame, Margin, Rect, Sense, Shape as Mark, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::{Carry, Designer, Section, Tool, heading, tile_frame};
use crate::design::chart::{Chart, ChartKind, Series};
use crate::design::shape::{self, ShapeKind};
use crate::design::templates::{self, Layout};
use crate::design::text::{Align, Effect, Style, Text, VAlign};
use crate::design::{Way, Assets, Border, Dash, Design, Fill, IconArt, Item, Kind, Line, Look, P, Picture, Shape, Slide, Table, Tip, bounds_of, icons as art, library, parts, store};
use crate::ui::app::App;
use crate::ui::dock::{self, Dock, Part, Side as Edge};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, pal};
use crate::ui::{anim, widgets};

const SECTIONS: [(Section, &str, Icon); 6] = [
    (Section::Templates, "Templates", Icon::Grid),
    (Section::Elements, "Elements", Icon::Shapes),
    (Section::Text, "Text", Icon::Type),
    (Section::Pictures, "Pictures", Icon::Image),
    (Section::Draw, "Draw", Icon::Pencil),
    (Section::Styles, "Styles", Icon::Palette),
];

/// What the elements are sorted into.
const KINDS: [&str; 7] = ["All", "Components", "Shapes", "Mine", "Frames", "Charts", "Icons"];
const LINES: [&str; 12] =
    ["Line", "Arrow", "Double arrow", "Dashed line", "Dotted line", "Line with points", "Line with corners", "Arrow with corners", "Curved line", "Curved arrow", "Arc", "Arc with arrow"];
const FRAMES: [ShapeKind; 20] =
    [ShapeKind::Rect, ShapeKind::Ellipse, ShapeKind::Arch, ShapeKind::Hexagon, ShapeKind::Heart, ShapeKind::Star5, ShapeKind::Blob, ShapeKind::Diamond, ShapeKind::Drop, ShapeKind::Triangle,
    ShapeKind::Squircle, ShapeKind::Pill, ShapeKind::Leaf, ShapeKind::Flower, ShapeKind::Badge, ShapeKind::Stamp, ShapeKind::TornPaper, ShapeKind::Shield, ShapeKind::Egg, ShapeKind::CutCorners];

/// Equal columns of tiles. `add` paints one and returns whether it was used.
pub(super) fn tiles(ui: &mut Ui, count: usize, columns: usize, height: f32, mut add: impl FnMut(&mut Ui, usize, Rect, egui::Response)) {
    const GAP: f32 = 8.0;
    let width = ((ui.available_width() - GAP * (columns - 1) as f32) / columns as f32).floor();
    for row in 0..count.div_ceil(columns) {
        let (line, whole) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        if !ui.is_rect_visible(line) {
            continue;
        }
        for c in 0..columns {
            let i = row * columns + c;
            if i < count {
                let rect = Rect::from_min_size(line.min + vec2(c as f32 * (width + GAP), 0.0), vec2(width, height));
                let response = ui.interact(rect, whole.id.with(c), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
                add(ui, i, rect, response);
            }
        }
    }
    ui.add_space(4.0);
}

pub(super) fn key_of(look: &Look) -> String {
    format!("{:?}{}{}", look.colors, look.heading, look.body)
}

/// Slide that shows just these layers, without a background.
pub(super) fn bare(items: Vec<Item>) -> (Slide, Assets, P) {
    let b = bounds_of(&items.iter().flat_map(|i| i.corners()).collect::<Vec<_>>());
    let pad = (b[2] - b[0]).max(b[3] - b[1]) * 0.03;
    let items = items.into_iter().map(|i| Item { x: i.x - b[0] + pad, y: i.y - b[1] + pad, ..i }).collect();
    (Slide { fill: Fill::None, items, ..Default::default() }, Assets::new(), [b[2] - b[0] + 2.0 * pad, b[3] - b[1] + 2.0 * pad])
}

pub(super) fn paint_shape(ui: &Ui, rect: Rect, kind: ShapeKind, fill: Color32) {
    let outline = shape::outline(kind, rect.width(), rect.height(), 0.0);
    for (line, _) in shape::flatten(&outline, 0.2) {
        let points: Vec<egui::Pos2> = line.iter().map(|p| pos2(rect.left() + p[0], rect.top() + p[1])).collect();
        ui.painter().add(Mark::closed_line(points, Stroke::new(1.6, fill)));
    }
}

impl Designer {
    /// A click puts layers in the middle, a drag takes them to where they are dropped.
    fn use_tile(&mut self, response: &egui::Response, make: impl FnOnce(&Self) -> Vec<Item>) {
        if response.clicked() {
            let items = make(self);
            self.add(items, None);
        } else if response.drag_started() {
            let mut items = make(self);
            items.iter_mut().for_each(Item::fit);
            self.finish_typing();
            self.carry = Some(Carry { items });
        }
    }

    /// Things that have a key of their own: text, rectangle, circle, line.
    pub(super) fn quick(&self, i: usize) -> Item {
        let look = &self.d().look;
        let unit = self.unit();
        match i {
            0 => {
                let mut item = self.text_item("Your text", 40.0, false);
                item.w = 720.0 * unit;
                item
            }
            3 => self.line_item(0),
            _ => {
                let kind = if i == 1 { ShapeKind::Rect } else { ShapeKind::Ellipse };
                Item::new(0.0, 0.0, 320.0 * unit, 320.0 * unit, Kind::Shape(Shape { kind, fill: Fill::Solid(look.colors[4]), text: self.inner_text(), ..Default::default() }))
            }
        }
    }

    /// Size of things on this design compared with a slide of 1920 units.
    pub(super) fn unit(&self) -> f32 {
        let [w, h] = self.d().size;
        (w.max(h) / 1920.0).min(w / 1100.0)
    }

    fn inner_text(&self) -> Text {
        let look = &self.d().look;
        let u = self.unit();
        let style = Style { font: look.body.clone(), size: 32.0 * u, color: theme_ink(look.colors[4], look), bold: true, ..Default::default() };
        Text { align: Align::Center, valign: VAlign::Middle, pad: 14.0 * u, ..Text::plain("", style) }
    }

    fn text_item(&self, text: &str, size: f32, heading: bool) -> Item {
        let look = &self.d().look;
        let u = self.unit();
        let style = Style { font: if heading { &look.heading } else { &look.body }.clone(), size: size * u, color: look.colors[2], bold: heading, ..Default::default() };
        // As wide as it needs to be, but never wider than the slide.
        let mut text = Text::plain(text, style);
        text.leading = if heading { 1.1 } else { 1.3 };
        let wide = text.layout(1e6).lines.iter().map(|l| l.width).fold(0.0, f32::max) + size * u * 0.3;
        Item::new(0.0, 0.0, wide.min(self.d().size[0] * 0.8), 10.0, Kind::Text(text))
    }

    fn line_item(&self, i: usize) -> Item {
        let u = self.unit();
        // The lines after the straight ones have a run of their own.
        let bent = i >= 6;
        let way = [Way::Elbow, Way::Elbow, Way::Curve, Way::Curve, Way::Arc, Way::Arc].get(i.wrapping_sub(6)).copied().unwrap_or_default();
        let i = if bent { (i - 6) % 2 } else { i };
        let dash = [Dash::Solid, Dash::Solid, Dash::Solid, Dash::Dashed, Dash::Dotted, Dash::Solid][i];
        let (start, end) = [(Tip::None, Tip::None), (Tip::None, Tip::Arrow), (Tip::Arrow, Tip::Arrow), (Tip::None, Tip::None), (Tip::None, Tip::None), (Tip::Circle, Tip::Circle)][i];
        let stroke = Border { width: 6.0 * u, color: self.d().look.colors[2], dash };
        crate::design::pptx_in::line_between([0.0, 0.0], [480.0 * u, if bent && way != Way::Arc { 240.0 * u } else { 0.0 }], Line { stroke, start, end, way })
    }

    pub(super) fn rail(&mut self, ui: &mut Ui) {
        let p = pal();
        egui::Panel::left("design-rail").exact_size(74.0).resizable(false).show_separator_line(false).frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(7, 10))).show(ui, |ui| {
            let edge = ui.max_rect().expand2(vec2(7.0, 10.0));
            ui.painter().vline(edge.right() - 0.5, edge.y_range(), Stroke::new(1.0, p.border));
            ui.spacing_mut().item_spacing.y = 4.0;
            for (section, label, icon) in SECTIONS {
                let (rect, response) = ui.allocate_exact_size(vec2(60.0, 56.0), Sense::click());
                let on = self.section == section;
                let t = anim::toggle(ui.ctx(), response.id, response.hovered());
                let active = anim::toggle(ui.ctx(), response.id.with("on"), on);
                ui.painter().rect_filled(rect, CornerRadius::same(11), anim::blend(p.surface2.gamma_multiply(t), p.accent_soft, active));
                let ink = theme::mix(theme::mix(p.soft, p.text, t), p.accent_text, active);
                icons::paint(ui.painter(), Rect::from_center_size(rect.center() - vec2(0.0, 9.0), Vec2::splat(20.0)), icon, ink);
                ui.painter().text(rect.center() + vec2(0.0, 15.0), Align2::CENTER_CENTER, label, egui::FontId::proportional(11.0), ink);
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.section = section;
                    if section != Section::Draw {
                        self.tool = Tool::Select;
                    }
                }
            }
        });
    }

    pub(super) fn left_panel(&mut self, ui: &mut Ui, app: &mut App) {
        let (_, label, icon) = SECTIONS.into_iter().find(|s| s.0 == self.section).unwrap_or(SECTIONS[0]);
        let dock = Dock { id: "design-library", side: Edge::Left, title: label.into(), icon, default: 312.0, min: 260.0, max: 520.0 };
        let was = dock.state(&app.prefs);
        let section = self.section;
        let state = dock.show(ui, was, |ui, part| {
            if part == Part::Actions {
                return;
            }
            dock::scroll(ui, ["design-t", "design-e", "design-x", "design-p", "design-d", "design-s"][section as usize], |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                match section {
                    Section::Templates => self.templates_panel(ui, app),
                    Section::Elements => self.elements_panel(ui, app),
                    Section::Text => self.text_panel(ui),
                    Section::Pictures => self.pictures_panel(ui, app),
                    Section::Draw => self.draw_panel(ui),
                    Section::Styles => self.styles_panel(ui),
                }
            });
        });
        dock.keep(state, app);
    }

    fn templates_panel(&mut self, ui: &mut Ui, app: &mut App) {
        widgets::segmented_wide(ui, &mut self.layouts, &[(false, "Templates"), (true, "Slide layouts")]);
        if self.layouts {
            self.layout_tiles(ui);
        } else {
            self.template_tiles(ui, app);
        }
    }

    fn layout_tiles(&mut self, ui: &mut Ui) {
        let design_size = self.d().size;
        let look = self.d().look.clone();
        let key = key_of(&look);
        widgets::small(ui, "Click one to add it as a new slide.");
        let width = (ui.available_width() - 8.0) / 2.0;
        let high = (width * design_size[1] / design_size[0]).min(190.0);
        let mut chosen = None;
        tiles(ui, Layout::ALL.len(), 2, high + 24.0, |ui, i, rect, response| {
            let (layout, name) = Layout::ALL[i];
            let area = Rect::from_min_size(rect.min, vec2(rect.width(), high));
            tile_frame(ui, area, &response, false);
            let design = self.design.as_ref().expect("open");
            if let Some((texture, size)) = self.paint.art(ui.ctx(), &format!("layout{i}{key}{design_size:?}"), area.shrink(3.0).size(), || (templates::slide_for(layout, design), Assets::new(), design_size)) {
                picture(ui, &texture, Rect::from_center_size(area.center(), size), 7);
            }
            caption(ui, rect, name);
            if response.clicked() {
                chosen = Some(layout);
            }
        });
        if let Some(layout) = chosen {
            let slide = templates::slide_for(layout, self.d());
            // An empty slide becomes the new one.
            if self.slide().items.is_empty() && self.slide().picture.is_empty() {
                let notes = std::mem::take(&mut self.slide_mut().notes);
                *self.slide_mut() = Slide { notes, id: self.slide().id, ..slide };
            } else {
                self.add_slide(slide);
            }
        }
    }

    fn template_tiles(&mut self, ui: &mut Ui, app: &mut App) {
        widgets::small(ui, "Click one to see all pages and styles, then add what you need.");
        let width = ui.available_width();
        widgets::text_input(ui, &mut self.template_words, "Search templates", width);
        let words = self.template_words.trim().to_lowercase();
        let groups: Vec<&str> = ["All"].into_iter().chain(templates::groups()).collect();
        if let Some(i) = widgets::chips(ui, groups.iter().enumerate().map(|(i, g)| (g.to_string(), i == self.template_group))) {
            self.template_group = i;
        }
        let group = self.template_group;
        let shown: Vec<usize> = (0..templates::all().len()).filter(|i| (group == 0 || templates::all()[*i].group == groups[group]) && templates::all()[*i].fits(&words)).collect();
        let mine = self.my_templates.take().unwrap_or_else(library::templates);
        let kept: Vec<&library::Entry> = mine.iter().filter(|e| group == 0 && e.about.name.to_lowercase().contains(&words)).collect();
        let mut open = None;
        if !kept.is_empty() {
            heading(ui, "My templates");
            tiles(ui, kept.len(), 2, 116.0, |ui, i, rect, response| {
                let area = Rect::from_min_size(rect.min, vec2(rect.width(), 92.0));
                tile_frame(ui, area, &response, false);
                let path = kept[i].path.clone();
                let file = path.clone();
                if let Some((texture, size)) = self.paint.later(ui.ctx(), &format!("kept{}{:?}", path.display(), kept[i].changed), area.shrink(5.0).size(), move || first_slide(std::fs::read(&file).ok().and_then(|b| store::read(&b).ok()).unwrap_or_default())) {
                    picture(ui, &texture, Rect::from_center_size(area.center(), size), 6);
                }
                caption(ui, rect, &kept[i].about.name);
                if response.clicked() {
                    open = Some(path);
                }
            });
        }
        self.my_templates = Some(mine);
        if let Some(path) = open {
            self.show_my_template(app, path);
        }
        if shown.is_empty() {
            widgets::empty_state(ui, Icon::Search, "No template found", "Try another word, for example poster, sale, school or card.");
        }
        tiles(ui, shown.len(), 2, 128.0, |ui, i, rect, response| {
            self.template_tile(ui, shown[i], rect, &response);
            if response.clicked() {
                self.show_template(app, shown[i]);
            }
        });
    }

    /// A component ready to be put on a slide. Its pictures are painted in full a little later.
    fn part(&mut self, i: usize) -> Vec<Item> {
        let look = self.d().look.clone();
        let (items, mut assets) = crate::design::art::quickly(|| parts::make(i, &look));
        let mut slides = [Slide { items, ..Default::default() }];
        let sketches = crate::design::art::promote(&mut slides, &mut assets);
        self.take_assets(assets, sketches);
        let [slide] = slides;
        self.sized(slide.items)
    }

    fn elements_panel(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let look = self.d().look.clone();
        let key = key_of(&look);
        let width = ui.available_width();
        widgets::text_input(ui, &mut self.search, "Search shapes, icons and components", width);
        let words = self.search.trim().to_lowercase();
        let fits = |name: &str| words.is_empty() || name.to_lowercase().contains(&words);
        let mut any = false;
        if words.is_empty() {
            if let Some(i) = widgets::chips(ui, KINDS.iter().enumerate().map(|(i, k)| (k.to_string(), i == self.kind))) {
                self.kind = i;
            }
        }
        // A search looks everywhere.
        let kind = if words.is_empty() { self.kind } else { 0 };
        let on = |i: usize| kind == 0 || kind == i;

        let shapes: Vec<ShapeKind> = ShapeKind::ALL.iter().copied().filter(|k| on(2) && fits(k.label())).collect();
        if !shapes.is_empty() {
            any = true;
            // The overview shows the most used ones.
            let few = kind == 0 && words.is_empty();
            for (g, name) in ShapeKind::GROUPS.iter().enumerate() {
            let mut shapes: Vec<ShapeKind> = shapes.iter().copied().filter(|k| k.group() == g).collect();
            if few {
                shapes = if g == 0 { vec![ShapeKind::Rect, ShapeKind::Ellipse, ShapeKind::Triangle, ShapeKind::Pill, ShapeKind::Hexagon, ShapeKind::Star5, ShapeKind::ArrowRight, ShapeKind::Bubble, ShapeKind::Heart, ShapeKind::Badge, ShapeKind::Tag, ShapeKind::Check] } else { Vec::new() };
            }
            if shapes.is_empty() {
                continue;
            }
            heading(ui, if few { "Shapes" } else { name });
            tiles(ui, shapes.len(), 6, 40.0, |ui, i, rect, response| {
                let t = tile_frame(ui, rect, &response, false);
                let [w, h] = shapes[i].proportions();
                paint_shape(ui, Rect::from_center_size(rect.center(), vec2(w, h) * 20.0 / w.max(h).max(1.0)), shapes[i], theme::mix(p.soft, p.accent_text, t));
                let response = response.on_hover_text(shapes[i].label());
                self.use_tile(&response, |d| {
                    let u = d.unit();
                    let kind = shapes[i];
                    let [w, h] = kind.proportions();
                    vec![Item::new(0.0, 0.0, 300.0 * u * w, 300.0 * u * h, Kind::Shape(Shape { kind, fill: Fill::Solid(look.colors[4]), text: d.inner_text(), ..Default::default() }))]
                });
            });
            }
            if few && widgets::button_ex(ui, None, &format!("All {} shapes", ShapeKind::ALL.len()), widgets::Kind::Ghost, true).clicked() {
                self.kind = 2;
            }
        }
        let lines: Vec<usize> = (0..LINES.len()).filter(|i| on(2) && fits(LINES[*i])).collect();
        if !lines.is_empty() {
            any = true;
            heading(ui, "Lines and arrows");
            tiles(ui, lines.len(), 6, 40.0, |ui, i, rect, response| {
                let t = tile_frame(ui, rect, &response, false);
                let ink = theme::mix(p.soft, p.accent_text, t);
                let (a, b) = (rect.center() - vec2(12.0, 0.0), rect.center() + vec2(12.0, 0.0));
                let kind = lines[i];
                if kind >= 6 {
                    let (a, b) = (rect.center() - vec2(11.0, 7.0), rect.center() + vec2(11.0, 7.0));
                    let mut run: Vec<egui::Pos2> = match (kind - 6) / 2 {
                        0 => vec![a, pos2(rect.center().x, a.y), pos2(rect.center().x, b.y), b],
                        1 => (0..=16).map(|i| i as f32 / 16.0).map(|t| pos2(egui::lerp(a.x..=b.x, t), egui::lerp(a.y..=b.y, t * t * (3.0 - 2.0 * t)))).collect(),
                        _ => (0..=16).map(|i| i as f32 / 16.0).map(|t| pos2(egui::lerp(a.x..=b.x, t), rect.center().y + 5.0 - 40.0 * t * (1.0 - t))).collect(),
                    };
                    if kind % 2 == 1 {
                        let (end, before) = (run[run.len() - 1], run[run.len() - 2]);
                        let d = (end - before).normalized();
                        let side = vec2(-d.y, d.x);
                        run.extend([end - d * 5.0 + side * 4.5, end, end - d * 5.0 - side * 4.5]);
                    }
                    ui.painter().add(Mark::line(run, Stroke::new(2.0, ink)));
                    let response = response.on_hover_text(LINES[kind]);
                    return self.use_tile(&response, |d| vec![d.line_item(kind)]);
                }
                match kind {
                    3 | 4 => _ = ui.painter().extend(Mark::dashed_line(&[a, b], Stroke::new(2.0, ink), if kind == 3 { 6.0 } else { 2.0 }, 3.5)),
                    _ => _ = ui.painter().line_segment([a, b], Stroke::new(2.0, ink)),
                }
                for (at, side, on) in [(b, -1.0, kind == 1 || kind == 2), (a, 1.0, kind == 2)] {
                    if on {
                        ui.painter().line_segment([at, at + vec2(5.0 * side, -4.5)], Stroke::new(2.0, ink));
                        ui.painter().line_segment([at, at + vec2(5.0 * side, 4.5)], Stroke::new(2.0, ink));
                    }
                }
                if kind == 5 {
                    ui.painter().circle_filled(a, 3.5, ink);
                    ui.painter().circle_filled(b, 3.5, ink);
                }
                let response = response.on_hover_text(LINES[kind]);
                self.use_tile(&response, |d| vec![d.line_item(kind)]);
            });
        }
        any |= self.component_tiles(ui, app, kind, &words);
        let frames: Vec<ShapeKind> = FRAMES.into_iter().filter(|k| on(4) && (fits(k.label()) || fits("frame"))).collect();
        if !frames.is_empty() {
            any = true;
            heading(ui, "Picture frames");
            tiles(ui, frames.len(), 5, 48.0, |ui, i, rect, response| {
                let t = tile_frame(ui, rect, &response, false);
                paint_shape(ui, Rect::from_center_size(rect.center(), Vec2::splat(26.0)), frames[i], theme::mix(p.soft, p.accent_text, t));
                icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(11.0)), Icon::Image, p.weak);
                let response = response.on_hover_text(format!("{} frame: drop a picture on it", frames[i].label()));
                self.use_tile(&response, |d| vec![Item::new(0.0, 0.0, 440.0 * d.unit(), 440.0 * d.unit(), Kind::Picture(Picture { mask: frames[i], ..Default::default() }))]);
            });
        }
        let charts: Vec<(ChartKind, &str)> = ChartKind::ALL.into_iter().filter(|c| on(5) && (fits(c.1) || fits("chart"))).collect();
        let table = on(5) && fits("table");
        if !charts.is_empty() || table {
            any = true;
            heading(ui, "Charts and tables");
            tiles(ui, charts.len() + table as usize, 3, 92.0, |ui, i, rect, response| {
                let area = Rect::from_min_size(rect.min, vec2(rect.width(), 68.0));
                tile_frame(ui, area, &response, false);
                ui.painter().rect_filled(area.shrink(4.0), CornerRadius::same(7), theme::rgb(look.colors[0]));
                let item = if i < charts.len() { chart_item(charts[i].0, &look) } else { table_item(&look) };
                if let Some((texture, size)) = self.paint.art(ui.ctx(), &format!("chart{i}{table}{}{key}", charts.len()), area.shrink(8.0).size(), || {
                    let mut item = item.clone();
                    if let Kind::Chart(c) = &mut item.kind {
                        // Only the picture matters in a small tile.
                        (c.values, c.legend, c.size) = (false, false, 1.0);
                    }
                    bare(vec![item])
                }) {
                    picture(ui, &texture, Rect::from_center_size(area.center(), size), 0);
                }
                caption(ui, rect, charts.get(i).map(|c| c.1).unwrap_or("Table"));
                self.use_tile(&response, |d| d.sized(vec![item]));
            });
        }
        let found: Vec<usize> = (0..art::all().len()).filter(|i| on(6) && (fits(art::all()[*i].0) || (!words.is_empty() && art::all()[*i].1.contains(&words)))).collect();
        if !found.is_empty() {
            any = true;
            heading(ui, "Icons");
            tiles(ui, found.len(), 6, 40.0, |ui, i, rect, response| {
                let (name, _, lines) = &art::all()[found[i]];
                let t = tile_frame(ui, rect, &response, false);
                let ink = theme::mix(p.soft, p.accent_text, t);
                let k = 20.0 / 24.0;
                let corner = rect.center() - Vec2::splat(10.0);
                for (points, closed) in lines {
                    let points: Vec<egui::Pos2> = points.iter().map(|q| corner + vec2(q[0], q[1]) * k).collect();
                    ui.painter().add(if *closed { Mark::closed_line(points, Stroke::new(1.5, ink)) } else { Mark::line(points, Stroke::new(1.5, ink)) });
                }
                let response = response.on_hover_text(*name);
                self.use_tile(&response, |d| vec![Item::new(0.0, 0.0, 200.0 * d.unit(), 200.0 * d.unit(), Kind::Icon(IconArt { name: name.to_string(), color: look.colors[4], weight: 2.0 }))]);
            });
        }
        if !any {
            widgets::empty_state(ui, Icon::Search, "Nothing found", "Try another word, for example arrow, star, phone or chart.");
        }
    }

    /// Ready-made components and the ones the user has kept. True when something was found.
    fn component_tiles(&mut self, ui: &mut Ui, app: &mut App, kind: usize, words: &str) -> bool {
        let look = self.d().look.clone();
        let key = key_of(&look);
        let mut any = false;
        // Components the user has saved come first, they were made for a reason.
        if matches!(kind, 0 | 3) {
            any |= self.my_components(ui, app, words, kind == 3);
        }
        if !matches!(kind, 0 | 1) {
            return any;
        }
        let fits = |p: &parts::Part| {
            let all = format!("{} {} {}", p.name, p.group, p.words).to_lowercase();
            words.split_whitespace().all(|w| all.contains(w))
        };
        if kind == 1 {
            let groups = ["All"].into_iter().chain(parts::GROUPS);
            if let Some(i) = widgets::chips(ui, groups.enumerate().map(|(i, g)| (g.to_string(), i == self.part_group))) {
                self.part_group = i;
            }
        }
        let group = if kind == 1 { self.part_group } else { 0 };
        for (g, name) in parts::GROUPS.into_iter().enumerate().filter(|(g, _)| group == 0 || group == g + 1) {
            let mut ready: Vec<usize> = (0..parts::PARTS.len()).filter(|i| parts::PARTS[*i].group == name && fits(&parts::PARTS[*i])).collect();
            if ready.is_empty() {
                continue;
            }
            any = true;
            let all = ready.len();
            // The overview shows a few of each group.
            if kind == 0 && words.is_empty() {
                ready.truncate(4);
            }
            heading(ui, name);
            tiles(ui, ready.len(), 2, 108.0, |ui, i, rect, response| {
                let i = ready[i];
                let area = Rect::from_min_size(rect.min, vec2(rect.width(), 84.0));
                tile_frame(ui, area, &response, false);
                ui.painter().rect_filled(area.shrink(4.0), CornerRadius::same(7), theme::rgb(look.colors[0]));
                let style = look.clone();
                let made = move || {
                    let (items, assets) = crate::design::art::quickly(|| parts::make(i, &style));
                    let (slide, _, size) = bare(items);
                    (slide, assets, size)
                };
                if let Some((texture, size)) = self.paint.later(ui.ctx(), &format!("part{i}{key}"), area.shrink(9.0).size(), made) {
                    picture(ui, &texture, Rect::from_center_size(area.center(), size), 0);
                }
                caption(ui, rect, parts::PARTS[i].name);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, parts::PARTS[i].name));
                if response.clicked() || response.drag_started() {
                    let items = self.part(i);
                    self.use_tile(&response, |_| items);
                }
            });
            if ready.len() < all && widgets::button_ex(ui, None, &format!("All {all} in {name}"), widgets::Kind::Ghost, true).clicked() {
                (self.kind, self.part_group) = (1, g + 1);
            }
        }
        any
    }

    fn my_components(&mut self, ui: &mut Ui, app: &mut App, words: &str, alone: bool) -> bool {
        let look = self.d().look.clone();
        let mine = self.components.take().unwrap_or_else(library::components);
        let found: Vec<&library::Entry> = mine.iter().filter(|e| e.about.name.to_lowercase().contains(words)).collect();
        let any = !found.is_empty() || alone;
        if words.is_empty() || any {
            heading(ui, "My components");
        }
        let mut again = false;
        if words.is_empty() {
            let width = ui.available_width();
            let add = widgets::button_wide(ui, Some(Icon::Plus), "Add a component", widgets::Kind::Secondary, true, width);
            egui::Popup::menu(&add).show(|ui| {
                widgets::menu_setup(ui, 270.0);
                let n = self.selection.len();
                let label = if n == 1 { "From the chosen layer".to_string() } else if n > 1 { format!("From the {n} chosen layers") } else { "From chosen layers".into() };
                if widgets::command(ui, Icon::Layers, &label, "", n > 0) {
                    self.keep_component(app);
                    again = true;
                }
                if widgets::command(ui, Icon::Slides, "From everything on this slide", "", !self.slide().items.is_empty()) {
                    let ids = self.slide().items.iter().filter(|i| !i.hidden).map(|i| i.id).collect();
                    self.select(ids);
                    self.keep_component(app);
                    again = true;
                }
                if widgets::command(ui, Icon::FolderOpen, "From files (SVG, PNG, JPG, design)…", "", true) {
                    again = self.import_components(app);
                }
            });
            if mine.is_empty() {
                widgets::small(ui, "Keep a logo, a price tag or a footer here and use it in every design. You can also right-click layers on the slide.");
            }
        }
        #[derive(Clone, Copy, PartialEq)]
        enum Do {
            Rename,
            Edit,
            Copy,
            Save,
            Remove,
            Gone,
            Keep,
            Named,
        }
        let mut act = None;
        tiles(ui, found.len(), 2, 108.0, |ui, i, rect, response| {
            let e = found[i];
            let area = Rect::from_min_size(rect.min, vec2(rect.width(), 84.0));
            tile_frame(ui, area, &response, false);
            ui.painter().rect_filled(area.shrink(4.0), CornerRadius::same(7), theme::rgb(look.colors[0]));
            let file = e.path.clone();
            let made = move || {
                let d = std::fs::read(&file).ok().and_then(|b| store::read(&b).ok()).unwrap_or_default();
                let slide = Slide { fill: Fill::None, items: d.slides.first().map(|s| s.items.clone()).unwrap_or_default(), ..Default::default() };
                (slide, d.assets, d.size)
            };
            if let Some((texture, size)) = self.paint.later(ui.ctx(), &format!("mine{}{:?}", e.path.display(), e.changed), area.shrink(9.0).size(), made) {
                picture(ui, &texture, Rect::from_center_size(area.center(), size), 0);
            }
            if let Some((_, name)) = self.naming.as_mut().filter(|n| n.0 == e.path) {
                let field = ui.put(Rect::from_min_max(pos2(rect.left(), area.bottom() + 1.0), rect.right_bottom()), egui::TextEdit::singleline(name).margin(Margin::symmetric(6, 3)).char_limit(60));
                if !field.has_focus() && !field.lost_focus() {
                    field.request_focus();
                }
                if field.lost_focus() {
                    act = Some((i, Do::Named));
                }
            } else {
                caption(ui, rect, &e.about.name);
            }
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &e.about.name));
            if self.removing.as_ref() == Some(&e.path) {
                let p = pal();
                ui.painter().rect_filled(area.shrink(1.0), CornerRadius::same(9), p.surface.gamma_multiply(0.97));
                let mut ask = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(8.0)).layout(egui::Layout::top_down(egui::Align::Center)));
                ask.spacing_mut().item_spacing.y = 4.0;
                let wide = area.width() - 20.0;
                if widgets::button_wide(&mut ask, Some(Icon::Trash), "Remove", widgets::Kind::Danger, true, wide).clicked() {
                    act = Some((i, Do::Gone));
                }
                if widgets::button_wide(&mut ask, None, "Keep it", widgets::Kind::Secondary, true, wide).clicked() {
                    act = Some((i, Do::Keep));
                }
                return;
            }
            let mut menu = |ui: &mut Ui| {
                widgets::menu_setup(ui, 220.0);
                for (icon, label, what) in [
                    (Icon::Type, "Rename", Do::Rename),
                    (Icon::Pencil, "Change it", Do::Edit),
                    (Icon::Copy, "Make a copy", Do::Copy),
                    (Icon::Download, "Save as a file…", Do::Save),
                    (Icon::Trash, "Remove…", Do::Remove),
                ] {
                    if widgets::command(ui, icon, label, "", what != Do::Edit || self.component.is_none()) {
                        act = Some((i, what));
                    }
                }
            };
            response.context_menu(&mut menu);
            let mut spot = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(area.right_top() + vec2(-15.0, 15.0), Vec2::splat(24.0))));
            let more = widgets::icon_button_sized(&mut spot, Icon::Menu, "More", true, false, 24.0);
            egui::Popup::menu(&more).show(&mut menu);
            if (response.clicked() || response.drag_started())
                && let Some(d) = std::fs::read(&e.path).ok().and_then(|b| store::read(&b).ok())
            {
                self.take_assets(d.assets, Vec::new());
                let items = crate::design::fresh(&d.slides[0].items);
                self.use_tile(&response, |_| items);
            }
        });
        if let Some((i, what)) = act {
            let e = found[i];
            let (path, name) = (e.path.clone(), e.about.name.clone());
            let mut failed = None;
            match what {
                Do::Rename => self.naming = Some((path, name)),
                Do::Named => {
                    if let Some((_, new)) = self.naming.take().filter(|n| !n.1.trim().is_empty() && n.1 != name) {
                        failed = library::update_component(&path, |d| d.name = new.trim().into()).err();
                    }
                    again = true;
                }
                Do::Edit => {
                    self.change_component(ui.ctx(), app, path);
                    return true;
                }
                Do::Copy => {
                    let read = std::fs::read(&path).map_err(anyhow::Error::from).and_then(|b| store::read(&b));
                    failed = read.and_then(|d| library::save_component(&format!("{name} copy"), &d.slides[0].items, &d, &Default::default())).err();
                    again = true;
                }
                Do::Save => {
                    let file = format!("{}.{}", crate::util::clean_stem(&name, "Component"), store::EXT);
                    if let Some(to) = crate::ui::FileDialog::new().set_title("Save the component").add_filter("PDF Studio design", &[store::EXT]).set_file_name(file).save_file() {
                        match std::fs::read(&path).map_err(anyhow::Error::from).and_then(|b| Ok(crate::paths::write_atomic(&to, &b)?)) {
                            Ok(()) => app.notify_saved("Component saved. On another computer, add it under My components.", to),
                            Err(e) => failed = Some(e),
                        }
                    }
                }
                Do::Remove => self.removing = Some(path),
                Do::Keep => self.removing = None,
                Do::Gone => {
                    failed = std::fs::remove_file(&path).err().map(anyhow::Error::from);
                    self.removing = None;
                    again = true;
                }
            }
            if let Some(e) = failed {
                app.notify(format!("This did not work: {e:#}"), crate::ui::app::ToastKind::Error);
            }
        }
        self.components = if again { None } else { Some(mine) };
        any
    }

    /// Takes drawings, pictures and design files as components. True when there are new ones.
    fn import_components(&mut self, app: &mut App) -> bool {
        let Some(files) = crate::ui::FileDialog::new().set_title("Add components").add_filter("Drawings, pictures and designs", &["svg", "png", "jpg", "jpeg", "webp", "psdesign"]).pick_files() else { return false };
        let mut count = 0;
        for file in files {
            let stem = crate::util::file_stem(&file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
            let added = std::fs::read(&file).map_err(anyhow::Error::from).and_then(|bytes| match crate::util::extension(&file.to_string_lossy()).as_str() {
                "psdesign" => library::import_component(&bytes).map(|_| ()),
                "svg" => library::save_component(&stem, &crate::design::svg::read(&bytes, 500.0)?, &Design::default(), &Default::default()),
                _ => {
                    let (key, asset) = store::asset(&bytes, &stem)?;
                    let k = 500.0 / asset.size[0].max(asset.size[1]) as f32;
                    let item = Item::new(0.0, 0.0, asset.size[0] as f32 * k, asset.size[1] as f32 * k, Kind::Picture(Picture { asset: key.clone(), ..Default::default() }));
                    let from = Design { assets: [(key, std::sync::Arc::new(asset))].into(), ..Default::default() };
                    library::save_component(&stem, &[item], &from, &Default::default())
                }
            });
            match added {
                Ok(()) => count += 1,
                Err(e) => app.notify(format!("{stem}: {e:#}"), crate::ui::app::ToastKind::Error),
            }
        }
        if count > 0 {
            app.notify(format!("{count} component{} added.", if count == 1 { "" } else { "s" }), crate::ui::app::ToastKind::Success);
        }
        count > 0
    }

    /// Opens a component like a design. What is changed goes back into it.
    fn change_component(&mut self, ctx: &egui::Context, app: &mut App, path: std::path::PathBuf) {
        self.save_now();
        let back = library::path_of(self.d());
        let look = self.d().look.clone();
        app.spawn(ctx, "Opening the component", move |_| {
            let mut d = store::read(&std::fs::read(&path)?)?;
            // Room around it to work in.
            let [w, h] = d.size;
            let size = [(w * 1.4).max(w + 160.0), (h * 1.4).max(h + 160.0)];
            for i in &mut d.slides[0].items {
                i.x += (size[0] - w) / 2.0;
                i.y += (size[1] - h) / 2.0;
            }
            d.slides[0].fill = Fill::Solid(look.colors[0]);
            (d.size, d.look) = (size, look);
            Ok(Box::new(move |app: &mut App| {
                if let Some(designer) = app.designer.as_mut() {
                    designer.load(d);
                    designer.component = Some(path);
                    designer.back_to = Some(back);
                    designer.section = Section::Elements;
                }
            }) as crate::ui::jobs::Apply)
        });
    }

    fn text_panel(&mut self, ui: &mut Ui) {
        let p = pal();
        let look = self.d().look.clone();
        let choices = [("Add a heading", "Heading", 88.0, true, 25.0), ("Add a subheading", "Subheading", 52.0, true, 18.0), ("Add body text", "Write something here. The box grows with the text.", 32.0, false, 14.0)];
        for (label, text, size, bold, shown) in choices {
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click_and_drag());
            tile_frame(ui, rect, &response, false);
            let font = if bold { theme::bold(shown) } else { egui::FontId::proportional(shown) };
            ui.painter().text(rect.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, label, font, p.text);
            self.use_tile(&response.on_hover_cursor(egui::CursorIcon::PointingHand), |d| vec![d.text_item(text, size, bold)]);
        }
        let key = key_of(&look);
        heading(ui, "Ready-made text");
        type Make = fn(&Designer, &Look) -> Vec<Item>;
        let ready: [(&str, Make); 8] = [
            ("Heading and line", |d, l| vec![Item::new(0.0, 0.0, 900.0 * d.unit(), 10.0, Kind::Text(templates::text_pair(l, 1700.0 * d.unit())))]),
            ("Marked", |d, l| {
                let mut i = d.text_item("Look at this", 72.0, true);
                if let Some(t) = i.text_mut() {
                    t.effect = Effect::Highlight(l.colors[5]);
                }
                vec![i]
            }),
            ("Outline", |d, l| {
                let mut i = d.text_item("OUTLINE", 110.0, true);
                if let Some(t) = i.text_mut() {
                    t.effect = Effect::Outline;
                    t.restyle(|s| s.color = l.colors[4]);
                }
                vec![i]
            }),
            ("Wide", |d, l| {
                let mut i = d.text_item("WIDE LETTERS", 40.0, false);
                i.w *= 1.6;
                if let Some(t) = i.text_mut() {
                    t.spacing = 350.0;
                    t.align = Align::Center;
                    t.restyle(|s| s.color = l.colors[4]);
                }
                vec![i]
            }),
            ("Shadow", |d, l| {
                let mut i = d.text_item("Shadow", 110.0, true);
                i.shadow = Some(crate::design::Shadow { x: 6.0 * d.unit(), y: 8.0 * d.unit(), blur: 0.0, color: l.colors[5], alpha: 1.0 });
                vec![i]
            }),
            ("Big number", |d, l| {
                let mut i = d.text_item("100%", 190.0, true);
                if let Some(t) = i.text_mut() {
                    t.restyle(|s| s.color = l.colors[4]);
                }
                vec![i]
            }),
            ("List", |d, _| {
                let mut i = d.text_item("First point\nSecond point\nThird point", 40.0, false);
                i.w = 640.0 * d.unit();
                if let Some(t) = i.text_mut() {
                    t.list = crate::design::text::List::Bullets;
                    t.gap = t.style().size * 0.4;
                }
                vec![i]
            }),
            ("Numbered list", |d, _| {
                let mut i = d.text_item("First step\nSecond step\nThird step", 40.0, false);
                i.w = 640.0 * d.unit();
                if let Some(t) = i.text_mut() {
                    t.list = crate::design::text::List::Numbers;
                    t.gap = t.style().size * 0.4;
                }
                vec![i]
            }),
        ];
        tiles(ui, ready.len(), 2, 104.0, |ui, i, rect, response| {
            let area = Rect::from_min_size(rect.min, vec2(rect.width(), 80.0));
            tile_frame(ui, area, &response, false);
            ui.painter().rect_filled(area.shrink(4.0), CornerRadius::same(7), theme::rgb(look.colors[0]));
            let made = || {
                let mut items = ready[i].1(self, &look);
                items.iter_mut().for_each(Item::fit);
                items
            };
            let items = (response.clicked() || response.drag_started() || !self.paint.has_art(&format!("text{i}{key}"), area.shrink(12.0).size())).then(made);
            if let Some((texture, size)) = self.paint.art(ui.ctx(), &format!("text{i}{key}"), area.shrink(12.0).size(), || bare(items.clone().unwrap_or_default())) {
                picture(ui, &texture, Rect::from_center_size(area.center(), size), 0);
            }
            caption(ui, rect, ready[i].0);
            if let Some(items) = items {
                self.use_tile(&response, |_| items);
            }
        });
    }

    fn pictures_panel(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        let width = ui.available_width();
        if widgets::button_wide(ui, Some(Icon::Upload), "Add pictures", widgets::Kind::Primary, true, width).clicked() {
            self.pick_pictures(&ctx, app);
        }
        widgets::small(ui, "You can also drop picture files on the slide, or copy a picture layer.");
        self.artwork(ui);
        let uploads = self.d().uploads.clone();
        heading(ui, "Your pictures");
        if uploads.is_empty() {
            widgets::small(ui, "Pictures you add are kept in this design and can be used on every slide.");
            return;
        }
        let used = self.d().slides.iter().flat_map(|s| s.items.iter().map(|i| if let Kind::Picture(p) = &i.kind { p.asset.clone() } else { String::new() }).chain([s.picture.clone()])).collect::<std::collections::HashSet<_>>();
        let mut gone = None;
        tiles(ui, uploads.len(), 2, 100.0, |ui, i, rect, response| {
            let key = &uploads[i];
            let Some(asset) = self.d().assets.get(key).cloned() else { return };
            tile_frame(ui, rect, &response, false);
            let (w, h) = (asset.size[0] as f32, asset.size[1] as f32);
            let room = rect.shrink(4.0);
            let found = self.paint.art(ui.ctx(), &format!("photo{key}"), room.size(), || {
                let item = Item::new(0.0, 0.0, w, h, Kind::Picture(Picture { asset: key.clone(), ..Default::default() }));
                (Slide { fill: Fill::None, items: vec![item], ..Default::default() }, [(key.clone(), asset.clone())].into(), [w, h])
            });
            if let Some((texture, size)) = found {
                picture(ui, &texture, Rect::from_center_size(room.center(), size), 6);
            }
            if response.clicked() {
                self.place_picture(key, None);
            } else if response.drag_started() {
                let size = self.d().size;
                let k = (size[0] * 0.5 / w).min(size[1] * 0.6 / h);
                self.carry = Some(Carry { items: vec![Item::new(0.0, 0.0, w * k, h * k, Kind::Picture(Picture { asset: key.clone(), ..Default::default() }))] });
            }
            response.context_menu(|ui| {
                widgets::menu_setup(ui, 210.0);
                if widgets::command(ui, Icon::Image, "Use as the background", "", true) {
                    self.slide_mut().picture = key.clone();
                }
                if widgets::command(ui, Icon::Trash, "Remove from this design", "", !used.contains(key)) {
                    gone = Some(key.clone());
                }
                if used.contains(key) {
                    widgets::small(ui, "   It is used on a slide.");
                }
            });
        });
        if let Some(key) = gone {
            self.d_mut().uploads.retain(|u| *u != key);
            let now = ctx.input(|i| i.time);
            self.touched(now);
        }
    }

    /// Pictures the program paints in the colours of the design.
    fn artwork(&mut self, ui: &mut Ui) {
        use crate::design::art::{self, Art};
        const GROUPS: [&str; 5] = ["All", "Scenery", "Textures", "3D scenes", "People"];
        heading(ui, "Artwork in your colours");
        if let Some(i) = widgets::chips(ui, GROUPS.iter().enumerate().map(|(i, g)| (g.to_string(), i == self.art_group))) {
            self.art_group = i;
        }
        let mut shown: Vec<Art> = Art::ALL.iter().copied().filter(|a| self.art_group == 0 || a.about().1 == GROUPS[self.art_group]).collect();
        if self.art_group == 0 {
            // A few of each kind; the groups show the rest.
            let mut seen = std::collections::HashMap::new();
            shown.retain(|a| {
                let n: &mut usize = seen.entry(a.about().1).or_default();
                *n += 1;
                *n <= 3
            });
        }
        let look = self.d().look.clone();
        let colors = art::colors(&look);
        let key = key_of(&look);
        let size = self.d().size;
        let (mut place, mut back) = (None, None);
        tiles(ui, shown.len(), 3, 74.0, |ui, i, rect, response| {
            let a = shown[i];
            tile_frame(ui, rect, &response, false);
            let room = rect.shrink(3.0);
            let made = move || {
                let (name, asset) = art::quickly(|| art::asset(art::CHOSEN, a, &colors, 1000.0, 1000.0 * 68.0 / 88.0));
                let [w, h] = asset.size.map(|v| v as f32);
                let item = Item::new(0.0, 0.0, w, h, Kind::Picture(Picture { asset: name.clone(), ..Default::default() }));
                (Slide { fill: Fill::None, items: vec![item], ..Default::default() }, [(name, std::sync::Arc::new(asset))].into(), [w, h])
            };
            if let Some((texture, size)) = self.paint.later(ui.ctx(), &format!("art{a:?}{key}"), room.size(), made) {
                // The tile is filled; what does not fit is cut off.
                let k = (room.width() / size.x).max(room.height() / size.y);
                let part = vec2(room.width() / (size.x * k), room.height() / (size.y * k));
                let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
                egui::Image::new((texture.id(), room.size())).uv(uv).corner_radius(CornerRadius::same(8)).paint_at(ui, room);
            }
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a.about().0));
            let response = response.on_hover_text(format!("{}: click to add, right-click for the background", a.about().0));
            if response.clicked() || response.drag_started() {
                place = Some((a, response.drag_started()));
            }
            response.context_menu(|ui| {
                widgets::menu_setup(ui, 210.0);
                if widgets::command(ui, Icon::Image, "Use as the background", "", true) {
                    back = Some(a);
                }
            });
        });
        let make = |d: &mut Self, a: Art, start: &str, w: f32, h: f32| {
            let (name, asset) = art::quickly(|| art::asset(start, a, &colors, w, h));
            let full = art::full(&name).unwrap_or(name);
            d.take_assets([(full.clone(), std::sync::Arc::new(asset))].into(), vec![full.clone()]);
            full
        };
        if let Some(a) = back {
            let name = make(self, a, art::CHOSEN, size[0], size[1]);
            self.slide_mut().picture = name;
        }
        if let Some((a, dragged)) = place {
            // Painted in the shape of the frame it goes into.
            let frame = self.first().filter(|_| !dragged && self.frame_waiting().is_some()).map(|i| (i.w, i.h));
            let (w, h) = frame.unwrap_or(if a.about().1 == "People" { (800.0, 1000.0) } else { (1200.0, 800.0) });
            let name = make(self, a, art::CHOSEN, w, h);
            if dragged {
                let k = (size[0] * 0.5 / w).min(size[1] * 0.6 / h);
                self.carry = Some(Carry { items: vec![Item::new(0.0, 0.0, w * k, h * k, Kind::Picture(Picture { asset: name, ..Default::default() }))] });
            } else {
                self.place_picture(&name, None);
            }
        }
    }

    fn draw_panel(&mut self, ui: &mut Ui) {
        for (tool, label, note, icon) in [
            (Tool::Pen, "Pen", "Draw freely on the slide", Icon::Pencil),
            (Tool::Marker, "Highlighter", "Wide and see-through", Icon::Highlighter),
            (Tool::Eraser, "Eraser", "Removes the lines it touches", Icon::Eraser),
            (Tool::Select, "Select", "Move and change what is there", Icon::Pointer),
        ] {
            let p = pal();
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
            let on = self.tool == tool;
            tile_frame(ui, rect, &response, on);
            icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(26.0, 0.0), Vec2::splat(20.0)), icon, if on { p.accent_text } else { p.soft });
            ui.painter().text(rect.left_center() + vec2(52.0, -8.0), Align2::LEFT_CENTER, label, theme::bold(13.0), p.text);
            ui.painter().text(rect.left_center() + vec2(52.0, 9.0), Align2::LEFT_CENTER, note, egui::FontId::proportional(11.5), p.weak);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.finish_typing();
                self.selection.clear();
                self.tool = tool;
            }
        }
        heading(ui, "Colour and width");
        let mut color = self.pen.0;
        if self.swatches(ui, &mut color) {
            self.pen.0 = color;
        }
        ui.horizontal(|ui| {
            widgets::row_label(ui, "Other colour");
            widgets::color_edit(ui, &mut self.pen.0);
        });
        widgets::slider_row(ui, "Width", &mut self.pen.1, 1.0..=60.0, None, "", 0);
    }

    /// Colours of the design and a few that always help.
    pub(super) fn swatches(&self, ui: &mut Ui, color: &mut [u8; 3]) -> bool {
        const MORE: [[u8; 3]; 10] = [[255; 3], [0; 3], [220, 38, 38], [249, 115, 22], [250, 204, 21], [34, 160, 80], [14, 165, 190], [37, 99, 235], [147, 51, 234], [236, 72, 153]];
        let p = pal();
        let before = *color;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let own = &self.d().look.colors;
            for (_, c) in own.iter().chain(&MORE).enumerate().filter(|(i, c)| *i < own.len() || !own.contains(c)) {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                let t = anim::toggle(ui.ctx(), response.id, response.hovered());
                let on = *c == before;
                ui.painter().circle(rect.center(), 10.0 + t, theme::rgb(*c), Stroke::new(1.0, theme::mix(p.btn_border, p.text, 0.2)));
                if on {
                    ui.painter().circle_stroke(rect.center(), 12.0, Stroke::new(2.0, p.accent));
                }
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    *color = *c;
                }
            }
        });
        *color != before
    }

    fn styles_panel(&mut self, ui: &mut Ui) {
        let p = pal();
        let look = self.d().look.clone();
        widgets::small(ui, "Changes the colours and fonts of every slide at once.");
        let mut new: Option<Look> = None;
        match widgets::button_row(ui, &[(Some(Icon::Refresh), "Shuffle", widgets::Kind::Secondary, true), (Some(Icon::Moon), "Light or dark", widgets::Kind::Secondary, true)]) {
            Some(0) => {
                // Other colours with the same fonts; never the ones that are there.
                let n = templates::look_count();
                let at = (crate::design::new_id() as usize) % n;
                new = (0..n).map(|i| templates::look((at + i) % n)).find(|l| l.colors != look.colors).map(|l| Look { heading: look.heading.clone(), body: look.body.clone(), ..l });
            }
            Some(1) => new = Some(turned(&look)),
            _ => {}
        }
        heading(ui, "Ready-made styles");
        tiles(ui, templates::look_count(), 2, 78.0, |ui, i, rect, response| {
            let l = templates::look(i);
            let on = l == look;
            tile_frame(ui, rect, &response, on);
            let band = Rect::from_min_size(rect.min + vec2(5.0, 5.0), vec2(rect.width() - 10.0, 42.0));
            ui.painter().rect_filled(band, CornerRadius::same(7), theme::rgb(l.colors[0]));
            ui.painter().text(band.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, "Aa", theme::bold(18.0), theme::rgb(l.colors[2]));
            for (n, c) in [l.colors[1], l.colors[4], l.colors[5]].into_iter().enumerate() {
                ui.painter().circle(band.right_center() - vec2(14.0 + (2 - n) as f32 * 17.0, 0.0), 8.0, theme::rgb(c), Stroke::new(1.0, theme::rgb(l.colors[2]).gamma_multiply(0.2)));
            }
            ui.painter().text(rect.left_bottom() + vec2(9.0, -14.0), Align2::LEFT_CENTER, templates::look_name(i), egui::FontId::proportional(12.0), if on { p.accent_text } else { p.soft });
            if response.clicked() {
                new = Some(l);
            }
        });
        heading(ui, "Your colours");
        let mut own = look.clone();
        for (i, name) in ["Background", "Surfaces", "Text", "Quiet text", "Accent", "Second accent"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                widgets::row_label(ui, name);
                if widgets::color_edit(ui, &mut own.colors[i]) {
                    // Two equal colours could not be told apart when the style changes again.
                    while look.colors.iter().enumerate().any(|(n, c)| n != i && *c == own.colors[i]) {
                        own.colors[i][2] = if own.colors[i][2] > 127 { own.colors[i][2] - 1 } else { own.colors[i][2] + 1 };
                    }
                }
            });
        }
        heading(ui, "Fonts");
        for (label, heading) in [("Headings", true), ("Text", false)] {
            let mut font = if heading { own.heading.clone() } else { own.body.clone() };
            ui.horizontal(|ui| {
                widgets::row_label(ui, label);
                let width = ui.available_width() - 4.0;
                if self.font_menu(ui, &mut font, width) {
                    if heading { own.heading = font } else { own.body = font }
                }
            });
        }
        if own != look {
            new = Some(own);
        }
        if let Some(new) = new {
            self.restyle_design(new);
        }
    }

    /// List of all fonts, each shown in its own letters.
    pub(super) fn font_menu(&mut self, ui: &mut Ui, font: &mut String, width: f32) -> bool {
        use crate::pdf::edit::FontChoice;
        static FONTS: std::sync::OnceLock<Vec<(String, FontChoice)>> = std::sync::OnceLock::new();
        let fonts = FONTS.get_or_init(|| {
            let name = |f: FontChoice| if f == FontChoice::Sans { "Arial".to_string() } else { f.label().to_string() };
            let mut all: Vec<_> = FontChoice::all().into_iter().filter(|f| *f != FontChoice::Mono).map(|f| (name(f), f)).collect();
            all.sort_by_key(|f| f.0.to_lowercase());
            all.dedup_by(|a, b| a.0 == b.0);
            all
        });
        let before = font.clone();
        let button = widgets::dropdown(ui, &before, width);
        let opened = button.clicked();
        if opened {
            self.fonts_search.clear();
        }
        egui::Popup::menu(&button).width(270.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let room = ui.available_width() - 16.0;
            let field = widgets::text_input(ui, &mut self.fonts_search, "Search fonts", room);
            if opened {
                field.request_focus();
            }
            let words = self.fonts_search.trim().to_lowercase();
            let found: Vec<&(String, FontChoice)> = fonts.iter().filter(|f| f.0.to_lowercase().contains(&words)).collect();
            if found.is_empty() {
                widgets::small(ui, "No font with this name.");
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut list = egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).id_salt(&words);
            if opened && let Some(at) = found.iter().position(|f| f.0 == before) {
                list = list.vertical_scroll_offset((at as f32 - 4.0).max(0.0) * 30.0);
            }
            let p = pal();
            list.show_rows(ui, 30.0, found.len(), |ui, rows| {
                let mut budget = 3;
                for i in rows {
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                    let on = found[i].0 == before;
                    if on || response.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(7), if on { p.accent_soft } else { p.surface2 });
                    }
                    let family = crate::ui::editor::text::preview_font(ui.ctx(), found[i].1, &mut budget);
                    let ink = if on { p.accent_text } else { p.text };
                    let name = widgets::elided(ui, &found[i].0, egui::FontId::new(14.5, family), ink, rect.width() - 24.0);
                    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - name.size().y / 2.0), name, ink);
                    if response.clicked() {
                        *font = found[i].0.clone();
                        ui.close();
                    }
                }
            });
        });
        *font != before
    }
}

fn theme_ink(fill: [u8; 3], look: &Look) -> [u8; 3] {
    let far = |c: [u8; 3]| theme::contrast(theme::rgb(c), theme::rgb(fill));
    if far(look.colors[0]) >= far(look.colors[2]) { look.colors[0] } else { look.colors[2] }
}

/// The same colours with a dark background instead of a light one, or the other way round.
fn turned(look: &Look) -> Look {
    let [bg, _, ink, quiet, a, b] = look.colors;
    let part = |x: [u8; 3], y: [u8; 3], t: f32| [0, 1, 2].map(|i| (x[i] as f32 + (y[i] as f32 - x[i] as f32) * t).round() as u8);
    let mut colors = [ink, part(ink, bg, 0.12), bg, part(quiet, bg, 0.35), a, b];
    // Equal colours could not be told apart later.
    for i in 1..6 {
        while colors[..i].contains(&colors[i]) {
            colors[i][2] = if colors[i][2] > 127 { colors[i][2] - 1 } else { colors[i][2] + 1 };
        }
    }
    Look { colors, ..look.clone() }
}

pub(super) fn first_slide(d: Design) -> (Slide, Assets, P) {
    (d.slides.into_iter().next().unwrap_or_default(), d.assets, d.size)
}

pub(super) fn picture(ui: &Ui, texture: &egui::TextureHandle, rect: Rect, round: u8) {
    egui::Image::new((texture.id(), rect.size())).corner_radius(CornerRadius::same(round)).paint_at(ui, rect);
}

fn caption(ui: &Ui, rect: Rect, text: &str) {
    let p = pal();
    let galley = widgets::elided(ui, text, egui::FontId::proportional(11.5), p.soft, rect.width() - 6.0);
    ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, rect.bottom() - 19.0), galley, p.soft);
}

pub(super) fn chart_item(kind: ChartKind, look: &Look) -> Item {
    let round = kind.round();
    let c = look.colors;
    let series = if round { vec![Series { name: "Share".into(), values: if matches!(kind, ChartKind::Rings | ChartKind::Funnel | ChartKind::Progress) { vec![92.0, 74.0, 58.0, 41.0] } else { vec![45.0, 30.0, 15.0, 10.0] } }] } else { vec![Series { name: "This year".into(), values: vec![42.0, 55.0, 61.0, 78.0] }, Series { name: "Last year".into(), values: vec![38.0, 41.0, 52.0, 57.0] }] };
    let labels = if round { ["North", "South", "East", "West"] } else { ["Q1", "Q2", "Q3", "Q4"] };
    let chart = Chart { kind, labels: labels.map(String::from).to_vec(), series, colors: vec![c[4], c[5], c[3], c[2]], ink: c[2], font: look.body.clone(), size: 26.0, legend: true, ..Default::default() };
    Item::new(0.0, 0.0, 900.0, 560.0, Kind::Chart(chart))
}

pub(super) fn table_item(look: &Look) -> Item {
    let c = look.colors;
    let rows = [["Name", "Amount", "Status"], ["First", "120", "Done"], ["Second", "85", "Open"], ["Third", "240", "Done"]].map(|r| r.map(String::from).to_vec()).to_vec();
    let style = Style { font: look.body.clone(), size: 30.0, color: c[2], ..Default::default() };
    let table = Table { rows, columns: vec![1.0; 3], style, align: Align::Left, header: true, header_fill: c[4], header_ink: theme_ink(c[4], look), fill: c[0], band: c[1], lines: c[1], line_width: 2.0 };
    Item::new(0.0, 0.0, 900.0, 320.0, Kind::Table(table))
}

/// White outline around the picture of a slide that is hard to see on the panel.
pub(super) fn ring(ui: &Ui, rect: Rect, round: u8, on: f32) {
    let p = pal();
    ui.painter().rect_stroke(rect, CornerRadius::same(round), Stroke::new(1.0 + on, theme::mix(p.border, p.accent, on)), StrokeKind::Outside);
}
