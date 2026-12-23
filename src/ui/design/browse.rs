//! Templates: their tiles, and the window that shows all pages in every style before one is used.

use std::path::PathBuf;
use std::sync::Arc;

use egui::{Align2, CornerRadius, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::panels::{first_slide, picture};
use super::{Designer, tile_frame};
use crate::design::templates::{self, Template};
use crate::design::{Assets, Design, Look, P, Slide, art, library, new_id, store};
use crate::ui::app::{App, ToastKind};
use crate::ui::icons::{self, Icon};
use crate::ui::jobs::Apply;
use crate::ui::modals::{self, Modal};
use crate::ui::theme::{self, pal};
use crate::ui::widgets;

#[derive(Clone)]
enum Source {
    Ready(usize),
    /// A design the user kept as a template.
    Mine(PathBuf, Arc<Design>),
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Own,
    /// The style of the design that is open.
    Open,
    Look(usize),
}

pub struct Detail {
    source: Source,
    style: Style,
    page: usize,
    /// Pages that are added to the open design.
    chosen: Vec<bool>,
    open: Option<Look>,
    /// The button to remove it was pressed once.
    sure: bool,
}

impl Source {
    fn name(&self) -> String {
        match self {
            Source::Ready(i) => templates::all()[*i].name.into(),
            Source::Mine(_, d) => d.name.clone(),
        }
    }

    fn size(&self) -> P {
        match self {
            Source::Ready(i) => templates::all()[*i].size(),
            Source::Mine(_, d) => d.size,
        }
    }

    fn count(&self) -> usize {
        match self {
            Source::Ready(i) => templates::all()[*i].count(),
            Source::Mine(_, d) => d.slides.len(),
        }
    }

    /// One page or all of them, with sketches for pictures.
    fn make(&self, look: Option<&Look>, page: Option<usize>) -> Design {
        match self {
            Source::Ready(i) => {
                let t: &Template = &templates::all()[*i];
                art::quickly(|| page.map(|n| t.page(look, n)).unwrap_or_else(|| t.make(look)))
            }
            Source::Mine(_, d) => {
                let mut d = Design::clone(d);
                if let Some(n) = page {
                    d.slides = vec![d.slides.swap_remove(n)];
                }
                if let Some(look) = look {
                    if page.is_none() {
                        d.restyle(look.clone());
                        return d;
                    }
                    // The old pictures stand in for the ones in new colours.
                    for (old, new) in d.relook(look.clone()) {
                        if let Some(a) = d.assets.get(&old).cloned() {
                            d.assets.entry(new).or_insert(a);
                        }
                    }
                }
                d
            }
        }
    }
}

impl Detail {
    fn new(source: Source, open: Option<Look>) -> Self {
        let n = source.count();
        Self { source, style: Style::Own, page: 0, chosen: vec![true; n], open, sure: false }
    }

    fn look(&self) -> Option<Look> {
        match self.style {
            Style::Own => None,
            Style::Open => self.open.clone(),
            Style::Look(i) => Some(templates::look(i)),
        }
    }

    /// Name for its pictures in the cache.
    fn key(&self, page: usize) -> String {
        let source = match &self.source {
            Source::Ready(i) => i.to_string(),
            Source::Mine(path, d) => format!("{}{}", path.display(), d.id),
        };
        let style = match (&self.style, &self.open) {
            (Style::Own, _) | (Style::Open, None) => String::new(),
            (Style::Open, Some(l)) => super::panels::key_of(l),
            (Style::Look(i), _) => i.to_string(),
        };
        format!("page{source}/{style}/{page}")
    }
}

impl Designer {
    /// Tile of a ready-made template: the first page, its name and how many pages there are.
    pub(super) fn template_tile(&mut self, ui: &mut Ui, i: usize, rect: Rect, response: &egui::Response) {
        let p = pal();
        let t = &templates::all()[i];
        tile_frame(ui, rect, response, false);
        let area = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 30.0)).shrink(7.0);
        match self.paint.later(ui.ctx(), &format!("cover{i}"), area.size(), move || first_slide(art::quickly(|| t.page(None, 0)))) {
            Some((texture, size)) => picture(ui, &texture, Rect::from_center_size(area.center(), size), 6),
            None => waiting(ui, area, t.size()),
        }
        let pages = t.count();
        let note = if pages > 1 { format!("{pages} pages") } else { String::new() };
        let note = ui.painter().layout_no_wrap(note, egui::FontId::proportional(11.0), p.weak);
        let room = rect.width() - 30.0 - note.size().x;
        let y = rect.bottom() - 17.0;
        ui.painter().galley(pos2(rect.right() - 11.0 - note.size().x, y - note.size().y / 2.0), note, p.weak);
        let name = widgets::elided(ui, t.name, theme::bold(12.5), p.text, room);
        ui.painter().galley(pos2(rect.left() + 11.0, y - name.size().y / 2.0), name, p.text);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t.name));
    }

    pub(super) fn show_template(&self, app: &mut App, i: usize) {
        app.modal = Some(Modal::DesignTemplate(Box::new(Detail::new(Source::Ready(i), self.design.as_ref().map(|d| d.look.clone())))));
    }

    pub(super) fn show_my_template(&self, app: &mut App, path: PathBuf) {
        match std::fs::read(&path).map_err(anyhow::Error::from).and_then(|b| store::read(&b)) {
            Ok(d) => app.modal = Some(Modal::DesignTemplate(Box::new(Detail::new(Source::Mine(path, Arc::new(d)), self.design.as_ref().map(|d| d.look.clone()))))),
            Err(e) => app.notify(format!("The template could not be opened: {e:#}"), ToastKind::Error),
        }
    }

    /// Adds slides of another design after the current one, in the size of this one.
    fn insert(&mut self, mut other: Design, sketches: Vec<String>) {
        let (size, pt) = (self.d().size, self.d().pt);
        if other.size != size {
            other.resize(size, pt);
        }
        self.take_assets(other.assets, sketches);
        self.finish_typing();
        // An empty slide makes room for the new ones.
        let blank = self.slide().items.is_empty() && self.slide().picture.is_empty() && self.d().slides.len() == 1;
        let at = if blank { 0 } else { self.page + 1 };
        self.selection.clear();
        self.d_mut().slides.splice(at..at + blank as usize, other.slides);
        self.page = 0;
        self.go_to(at);
    }
}

/// Page that is still being drawn.
fn waiting(ui: &Ui, area: Rect, size: P) {
    let p = pal();
    let k = (area.width() / size[0]).min(area.height() / size[1]);
    let page = Rect::from_center_size(area.center(), vec2(size[0], size[1]) * k);
    let t = (ui.ctx().input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
    ui.painter().rect_filled(page, CornerRadius::same(6), theme::mix(p.surface2, p.border, 0.25 + 0.35 * t));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
}

pub fn show(s: &mut Detail, ctx: &egui::Context, app: &mut App) -> bool {
    let Some(mut designer) = app.designer.take() else { return false };
    let stay = dialog(s, ctx, app, &mut designer);
    app.designer = Some(designer);
    stay
}

fn dialog(s: &mut Detail, ctx: &egui::Context, app: &mut App, designer: &mut Designer) -> bool {
    #[derive(PartialEq)]
    enum Go {
        No,
        New,
        Add,
        Remove,
    }
    let p = pal();
    let mut go = Go::No;
    let count = s.source.count();
    let size = s.source.size();
    let editing = designer.design.is_some() && designer.component.is_none();
    let group = match &s.source {
        Source::Ready(i) => templates::all()[*i].group,
        Source::Mine(..) => "My templates",
    };
    let name = s.source.name();
    let width = (ctx.content_rect().width() - 120.0).clamp(560.0, 1040.0);
    let high = (ctx.content_rect().height() - 330.0).clamp(220.0, 560.0);
    let (_, close) = modals::dialog(ctx, "design-template", group, &name, width, |ui| {
        ui.horizontal_top(|ui| {
            let side = 268.0;
            let left = ui.available_width() - side - 20.0;
            ui.vertical(|ui| {
                ui.set_width(left);
                let (stage, _) = ui.allocate_exact_size(vec2(left, high), Sense::hover());
                ui.painter().rect_filled(stage, CornerRadius::same(12), p.canvas);
                let room = stage.shrink(16.0);
                let (all, style) = (s.source.clone(), s.look());
                let make = |page: usize| {
                    let (source, look) = (all.clone(), style.clone());
                    move || -> (Slide, Assets, P) { first_slide(source.make(look.as_ref(), Some(page))) }
                };
                match designer.paint.later(ui.ctx(), &s.key(s.page), room.size(), make(s.page)) {
                    Some((texture, size)) => {
                        let at = Rect::from_center_size(room.center(), size);
                        ui.painter().add(egui::Shadow { offset: [0, 6], blur: 22, spread: 0, color: egui::Color32::from_black_alpha(60) }.as_shape(at, CornerRadius::same(6)));
                        picture(ui, &texture, at, 6);
                    }
                    None => waiting(ui, room, size),
                }
                if count > 1 {
                    let tall = 64.0;
                    let wide = (tall * size[0] / size[1]).clamp(36.0, 124.0);
                    ScrollArea::horizontal().id_salt("template-pages").auto_shrink([false, true]).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for n in 0..count {
                                let (rect, response) = ui.allocate_exact_size(vec2(wide + 6.0, tall + 8.0), Sense::click());
                                let area = rect.shrink2(vec2(3.0, 4.0));
                                match designer.paint.later(ui.ctx(), &s.key(n), area.size(), make(n)) {
                                    Some((texture, size)) => picture(ui, &texture, Rect::from_center_size(area.center(), size), 4),
                                    None => waiting(ui, area, size),
                                }
                                let on = n == s.page;
                                ui.painter().rect_stroke(area, CornerRadius::same(5), Stroke::new(if on { 2.5 } else { 1.0 }, if on { p.accent } else { p.border }), StrokeKind::Outside);
                                if editing {
                                    let mark = Rect::from_center_size(area.right_top() + vec2(-11.0, 11.0), Vec2::splat(18.0));
                                    let tick = ui.interact(mark, response.id.with("mark"), Sense::click()).on_hover_text("Add this page");
                                    let on = s.chosen[n];
                                    ui.painter().circle(mark.center(), 8.5, if on { p.accent } else { p.surface }, Stroke::new(1.2, if on { p.accent } else { p.weak }));
                                    if on {
                                        icons::paint(ui.painter(), Rect::from_center_size(mark.center(), Vec2::splat(11.0)), Icon::Check, p.on_accent);
                                    }
                                    if tick.clicked() {
                                        s.chosen[n] = !on;
                                    }
                                }
                                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    s.page = n;
                                }
                            }
                        });
                    });
                }
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(side);
                let what = templates::SIZES.iter().find(|x| x.2 == size).map(|x| x.0).unwrap_or("Own size");
                widgets::weak(ui, format!("{what}, {:.0} × {:.0}  ·  {count} page{}", size[0], size[1], if count == 1 { "" } else { "s" }));
                super::heading(ui, "Style");
                ScrollArea::vertical().id_salt("template-styles").max_height(high - 62.0 + if count > 1 { 80.0 } else { 0.0 }).auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let own = match &s.source {
                        Source::Ready(i) => templates::all()[*i].look(),
                        Source::Mine(_, d) => d.look.clone(),
                    };
                    let mut row = |ui: &mut Ui, style: Style, name: &str, look: &Look| {
                        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 38.0), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            return;
                        }
                        let on = s.style == style;
                        tile_frame(ui, rect, &response, on);
                        ui.painter().text(rect.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, name, if on { theme::bold(12.5) } else { egui::FontId::proportional(12.5) }, if on { p.accent_text } else { p.text });
                        for (n, c) in [0, 1, 4, 5, 2].into_iter().enumerate() {
                            ui.painter().circle(rect.right_center() - vec2(16.0 + (4 - n) as f32 * 15.0, 0.0), 8.0, theme::rgb(look.colors[c]), Stroke::new(1.0, p.btn_border));
                        }
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
                        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            s.style = style;
                        }
                    };
                    row(ui, Style::Own, "As designed", &own);
                    if let Some(look) = &s.open.clone().filter(|_| editing) {
                        row(ui, Style::Open, "Like my design", look);
                    }
                    for i in 0..templates::look_count() {
                        row(ui, Style::Look(i), templates::look_name(i), &templates::look(i));
                    }
                });
            });
        });
        widgets::footer(ui, |ui| {
            let n = s.chosen.iter().filter(|c| **c).count();
            if editing {
                if widgets::button_ex(ui, Some(Icon::Plus), &format!("Add {n} slide{}", if n == 1 { "" } else { "s" }), widgets::Kind::Primary, n > 0).on_hover_text("Puts the pages with a check mark after the current slide").clicked() {
                    go = Go::Add;
                }
                if widgets::button_ex(ui, Some(Icon::FilePlus), "As a new design", widgets::Kind::Secondary, true).clicked() {
                    go = Go::New;
                }
            } else if widgets::button_ex(ui, Some(Icon::Pencil), "Use this template", widgets::Kind::Primary, true).clicked() {
                go = Go::New;
            }
            if matches!(s.source, Source::Mine(..)) && widgets::button_ex(ui, Some(Icon::Trash), if s.sure { "Remove for good?" } else { "Remove" }, if s.sure { widgets::Kind::Danger } else { widgets::Kind::Ghost }, true).on_hover_text("Designs made from this template stay.").clicked() {
                if s.sure {
                    go = Go::Remove;
                }
                s.sure = true;
            }
        });
    });
    if go == Go::No || app.busy() {
        return !close;
    }
    if let (Go::Remove, Source::Mine(path, _)) = (&go, &s.source) {
        if let Err(e) = std::fs::remove_file(path) {
            app.notify(format!("The template could not be removed: {e}"), ToastKind::Error);
        }
        designer.start.forget();
        designer.my_templates = None;
        return false;
    }
    let (source, look, chosen) = (s.source.clone(), s.look(), s.chosen.clone());
    app.spawn(ctx, "Preparing the template", move |_| {
        let mut design = source.make(look.as_ref(), None);
        let sketches = art::promote(&mut design.slides, &mut design.assets);
        Ok(Box::new(move |app: &mut App| {
            let Some(d) = app.designer.as_mut() else { return };
            if go == Go::Add && d.design.is_some() {
                let mut chosen = chosen.iter();
                design.slides.retain(|_| *chosen.next().unwrap_or(&true));
                design.slides = design.slides.iter().map(Slide::duplicate).collect();
                d.insert(design, sketches);
            } else {
                design.slides = design.slides.iter().map(Slide::duplicate).collect();
                d.begin(design, sketches);
            }
        }) as Apply)
    });
    false
}

impl Designer {
    /// Opens a new design; it is kept from the start.
    pub(super) fn begin(&mut self, mut design: Design, sketches: Vec<String>) {
        design.id = format!("{:x}", new_id());
        self.sketches.extend(sketches);
        self.load(design);
        self.touched(0.0);
    }

    pub(super) fn keep_template(&mut self, app: &mut App, name: &str) {
        let design = Design { name: name.trim().into(), ..self.d().clone() };
        match library::save_template(&design, &self.sketches) {
            Ok(()) => app.notify(format!("\"{}\" is now under My templates.", design.name), ToastKind::Success),
            Err(e) => app.notify(format!("The template could not be saved: {e:#}"), ToastKind::Error),
        }
    }
}
