//! Toolbar, tool rail, format panel and status bar.

use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, vec2};

use super::{Editor, Fit, STAMPS, TOOLS, Target, Tool, anim, rgb};
use crate::pdf::edit::{ExistingKind, FontChoice, FontSrc, ItemKind, TextAlign};
use crate::ui::app::App;
use crate::ui::dock::{self, Dock, PanelState, Part, Rail, Side};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, pal};
use crate::ui::widgets::{self, Kind};

const SIZES: [f32; 17] = [6.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 48.0, 60.0, 72.0];

impl Editor {
    pub(super) fn toolbar(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let ctx = ui.ctx().clone();
        egui::Panel::top("editor-toolbar").exact_size(48.0).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::symmetric(10, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let name = egui::Label::new(RichText::new(&self.name).font(theme::bold(13.5))).truncate();
                ui.scope(|ui| {
                    ui.set_max_width((ui.available_width() - 700.0).clamp(90.0, 260.0));
                    ui.add(name).on_hover_text(self.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
                });
                if self.dirty {
                    widgets::badge(ui, "Unsaved", p.warning);
                }
                ui.separator();
                if widgets::icon_button(ui, Icon::Undo, "Undo (Ctrl+Z)", !self.undo.is_empty()).clicked() {
                    self.undo();
                }
                if widgets::icon_button(ui, Icon::Redo, "Redo (Ctrl+Y)", !self.redo.is_empty()).clicked() {
                    self.redo();
                }
                ui.separator();
                if widgets::icon_button(ui, Icon::ChevronLeft, "Previous page (PgUp)", self.viewed > 0).clicked() {
                    self.go_to(self.viewed - 1);
                }
                let mut number = self.viewed + 1;
                if ui.add(egui::DragValue::new(&mut number).range(1..=self.pages.len()).speed(0.1)).changed() {
                    self.go_to(number - 1);
                }
                ui.label(RichText::new(format!("/ {}", self.pages.len())).color(p.weak));
                if widgets::icon_button(ui, Icon::ChevronRight, "Next page (PgDn)", self.viewed + 1 < self.pages.len()).clicked() {
                    self.go_to(self.viewed + 1);
                }
                ui.separator();
                if widgets::icon_button(ui, Icon::ZoomOut, "Zoom out (Ctrl -)", true).clicked() {
                    self.set_zoom(self.zoom / 1.2, None);
                }
                let zoom = widgets::dropdown(ui, &format!("{:.0}%", self.zoom * 100.0), 78.0).on_hover_text("Zoom");
                egui::Popup::menu(&zoom).width(130.0).show(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (label, fit) in [("Fit width", Fit::Width), ("Fit page", Fit::Page)] {
                        if widgets::option_row(ui, label, self.fit == fit) {
                            self.fit = fit;
                            ui.close();
                        }
                    }
                    ui.separator();
                    for percent in [50, 75, 100, 125, 150, 200, 300, 400] {
                        if widgets::option_row(ui, &format!("{percent}%"), self.fit == Fit::None && (self.zoom * 100.0).round() as i32 == percent) {
                            self.set_zoom(percent as f32 / 100.0, None);
                            ui.close();
                        }
                    }
                });
                if widgets::icon_button(ui, Icon::ZoomIn, "Zoom in (Ctrl +)", true).clicked() {
                    self.set_zoom(self.zoom * 1.2, None);
                }
                ui.separator();
                if widgets::icon_toggle(ui, Icon::Search, "Find and replace (Ctrl+F)", self.find.is_some()).clicked() {
                    if self.find.is_some() {
                        self.find = None;
                    } else {
                        self.open_find(&ctx);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let hint = match &self.saved_to {
                        Some(path) => format!("Ctrl+S · updates {}", path.display()),
                        None => "Ctrl+S · saves a new PDF and leaves the original unchanged".into(),
                    };
                    if widgets::button_ex(ui, Some(Icon::Save), "Save", Kind::Primary, true).on_hover_text(hint).clicked() {
                        self.save(&ctx, app, false);
                    }
                    if widgets::icon_button(ui, Icon::Download, "Save as a new file (Ctrl+Shift+S)", true).clicked() {
                        self.save(&ctx, app, true);
                    }
                    if widgets::icon_button(ui, Icon::FolderOpen, "Open another PDF", true).clicked()
                        && let Some(path) = crate::ui::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file()
                    {
                        super::open_path(app, &ctx, path);
                    }
                });
            });
        });
    }

    pub(super) fn tool_rail(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let rail = Rail { id: "editor-tools", compact: 54.0, default: 158.0, min: 140.0, max: 230.0 };
        let was = app.prefs.panels.get(rail.id).copied().unwrap_or(PanelState { width: rail.default, open: false });
        let (width, labels) = rail.width(ui.ctx(), was);
        let mut next = None;
        let rect = egui::Panel::left(rail.id)
            .exact_size(width)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(9, 8)))
            .show(ui, |ui| {
                let rect = ui.max_rect().expand2(vec2(9.0, 8.0));
                ui.spacing_mut().item_spacing.y = 3.0;
                egui::Panel::bottom("editor-tools-foot").show_separator_line(false).frame(Frame::new()).show(ui, |ui| {
                    let (icon, tip) = if labels { (Icon::PanelClose, "Only icons") } else { (Icon::PanelOpen, "Show the names of the tools") };
                    if tool_button(ui, icon, if labels { "Collapse" } else { "" }, tip, false).clicked() {
                        next = Some(PanelState { open: !was.open, ..was });
                    }
                });
                ScrollArea::vertical().auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    for (i, (tool, icon, label, hint)) in TOOLS.iter().enumerate() {
                        if matches!(i, 2 | 5 | 8 | 12) {
                            ui.add_space(3.0);
                            ui.separator();
                            ui.add_space(3.0);
                        }
                        let name = label.split(" (").next().unwrap_or(label);
                        if tool_button(ui, *icon, if labels { name } else { "" }, &format!("{label}\n{hint}"), self.tool == *tool).clicked() {
                            self.set_tool(*tool, app);
                        }
                    }
                });
                rect
            })
            .inner;
        if let Some(state) = rail.handle(ui, rect, was).or(next) {
            app.prefs.panels.insert(rail.id.into(), state);
            app.save_prefs();
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut Ui) {
        let p = pal();
        egui::Panel::bottom("editor-status").exact_size(28.0).frame(Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::symmetric(12, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let hint = match (&self.editing, self.selection.len()) {
                    (Some(_), _) => "Type to change the text. Select words to format them. Esc when done.",
                    (None, n) if n > 1 => "Drag to move everything selected. Arrow keys nudge, Shift+arrows move further.",
                    _ => TOOLS.iter().find(|t| t.0 == self.tool).map(|t| t.3).unwrap_or(""),
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let page = &self.pages[self.viewed.min(self.pages.len() - 1)];
                    widgets::small(ui, format!("{:.0} × {:.0} mm · page {} of {}", page.w / 72.0 * 25.4, page.h / 72.0 * 25.4, self.viewed + 1, self.pages.len()));
                    ui.add_space(12.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let text = widgets::elided(ui, hint, egui::FontId::proportional(11.5), p.weak, ui.available_width());
                        ui.label(text);
                    });
                });
            });
        });
    }

    pub(super) fn properties(&mut self, ui: &mut Ui, app: &mut App) {
        let dock = Dock { id: "editor-props", side: Side::Right, title: "Format".into(), icon: Icon::Sliders, default: 290.0, min: 250.0, max: 480.0 };
        let was = dock.state(&app.prefs);
        let state = dock.show(ui, was, |ui, part| {
            if part == Part::Actions {
                return;
            }
            dock::scroll(ui, "editor-props-scroll", |ui| {
                let key = (self.selection.clone().into_iter().map(|t| format!("{t:?}")).collect::<Vec<_>>(), self.tool as usize);
                let t = anim::appear(ui.ctx(), egui::Id::unique(("format-panel", key)), 0.18);
                ui.multiply_opacity(t);
                if self.selection.is_empty() {
                    self.tool_properties(ui, app);
                } else {
                    self.selection_properties(ui, app);
                }
            });
        });
        dock.keep(state, app);
    }

    fn tool_properties(&mut self, ui: &mut Ui, app: &mut App) {
        let p = pal();
        let (_, icon, label, hint) = TOOLS.iter().find(|t| t.0 == self.tool).copied().expect("a known tool");
        ui.horizontal(|ui| {
            icons::icon(ui, icon, 20.0, p.accent_text);
            widgets::title(ui, label.split(" (").next().unwrap_or(label), 15.0);
        });
        widgets::small(ui, hint);
        ui.add_space(10.0);
        match self.tool {
            Tool::Select | Tool::Hand => {
                let changed = self.pages.iter().filter(|p| p.touched()).count();
                widgets::small(ui, match changed {
                    0 if self.pages.iter().enumerate().any(|(i, p)| p.slot != crate::pdf::pages::PageSlot::keep(i)) => "Pages were rearranged, turned or added.".to_string(),
                    0 => "No content changed yet.".to_string(),
                    1 => "1 page changed.".to_string(),
                    n => format!("{n} pages changed."),
                });
                if let Some(objects) = &self.pages[self.viewed.min(self.pages.len() - 1)].objects {
                    let texts = objects.objects.iter().filter(|o| o.text().is_some()).count();
                    let images = objects.objects.iter().filter(|o| matches!(o.kind, ExistingKind::Image { .. })).count();
                    widgets::small(ui, format!("This page: {texts} text block{}, {images} image{}.", if texts == 1 { "" } else { "s" }, if images == 1 { "" } else { "s" }));
                }
            }
            Tool::Text => {
                let mut d = self.defaults.clone();
                font_menu(ui, Some(d.font), "", &mut |f| d.font = f);
                ui.horizontal(|ui| {
                    size_control(ui, d.size, &mut |s| d.size = s);
                    if letter(ui, "B", d.bold, "Bold") {
                        d.bold = !d.bold;
                    }
                    if letter(ui, "I", d.italic, "Italic") {
                        d.italic = !d.italic;
                    }
                });
                color_row(ui, "Colour", &mut d.color);
                align_row(ui, &mut d.align, false);
                self.defaults = d;
            }
            Tool::Highlight => {
                color_row(ui, "Highlight colour", &mut self.defaults.highlight);
            }
            Tool::Stamp => {
                stamp_menu(ui, &mut self.defaults.stamp);
                color_row(ui, "Colour", &mut self.defaults.color);
            }
            Tool::Image => {
                widgets::note(ui, Icon::Info, "Click the page to place the image.", p.accent_text);
                if widgets::secondary(ui, Icon::Image, "Choose another image…").clicked() {
                    self.set_tool(Tool::Image, app);
                }
            }
            Tool::Signature => {
                if self.signature.is_some() {
                    widgets::note(ui, Icon::Info, "Click the page to place your signature.", p.accent_text);
                }
                if widgets::secondary(ui, Icon::Signature, "Choose or create signature…").clicked() {
                    self.signature_dialog = Some(crate::ui::signature::SignatureDialog::new());
                }
            }
            Tool::Whiteout => widgets::note(ui, Icon::Alert, "Whiteout only covers content. The text underneath stays in the PDF, so it is not secure redaction.", p.warning),
            Tool::Note => {}
            Tool::Underline | Tool::Strike => {
                color_row(ui, "Colour", &mut self.defaults.color);
            }
            Tool::Draw | Tool::Rect | Tool::Ellipse | Tool::Line => {
                color_row(ui, "Colour", &mut self.defaults.color);
                widgets::slider_row(ui, "Line width", &mut self.defaults.stroke_width, 0.5..=12.0, None, " pt", 1);
                if matches!(self.tool, Tool::Rect | Tool::Ellipse) {
                    fill_row(ui, &mut self.defaults.fill);
                }
            }
        }
    }

    fn selection_properties(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        let single = if let [target] = self.selection[..] { Some(target) } else { None };
        let heading = match single {
            None => format!("{} things selected", self.selection.len()),
            Some(Target::Item(id)) => self.item(id).map(|i| i.kind.label()).unwrap_or("").to_string(),
            Some(Target::Object(i)) => match self.cur().object(i).map(|o| &o.kind) {
                Some(ExistingKind::Text(_)) => "Text",
                Some(ExistingKind::Image { .. }) => "Image",
                _ => "Shape",
            }
            .to_string(),
        };
        widgets::title(ui, &heading, 15.0);
        ui.add_space(8.0);

        if let Some(look) = self.look() {
            let current = self.font_name();
            let mut font = None;
            font_menu(ui, look.font, &current, &mut |f| font = Some(f));
            if let Some(font) = font {
                self.restyle(&ctx, "font", |s| s.font = FontSrc::Choice(font));
            }
            let mut size = None;
            ui.horizontal(|ui| {
                size_control(ui, look.size, &mut |s| size = Some(s));
                if letter(ui, "B", look.bold, "Bold (Ctrl+B)") {
                    self.toggle_style(&ctx, true);
                }
                if letter(ui, "I", look.italic, "Italic (Ctrl+I)") {
                    self.toggle_style(&ctx, false);
                }
            });
            if let Some(size) = size {
                self.restyle(&ctx, "size", |s| s.size = size);
            }
            let mut color = look.color;
            if color_row(ui, "Colour", &mut color) {
                self.restyle(&ctx, "color", |s| s.color = color);
            }
            if let Some((mut align, mut leading)) = self.paragraph() {
                let was = (align, leading);
                let existing = matches!(single, Some(Target::Object(_)));
                align_row(ui, &mut align, existing);
                let mut spacing = leading;
                if widgets::slider_row(ui, "Line spacing", &mut spacing, 0.8..=3.0, None, "", 2)
                    && (spacing - leading).abs() > 0.006
                {
                    leading = spacing;
                }
                if (align, leading) != was {
                    self.set_paragraph(&ctx, align, leading);
                }
            }
            section(ui);
        }

        if let Some(Target::Item(id)) = single {
            self.item_properties(ui, id);
        }
        if let Some(target) = single.filter(|t| self.is_image(*t)) {
            if let Some(Target::Object(i)) = single
                && let Some(ExistingKind::Image { width, height, .. }) = self.cur().object(i).map(|o| o.kind.clone())
            {
                widgets::small(ui, format!("{width} × {height} pixels"));
                ui.add_space(4.0);
            }
            match widgets::button_row(ui, &[(Some(Icon::Refresh), "Replace", Kind::Secondary, true), (Some(Icon::Crop), "Crop", Kind::Secondary, self.can_crop(target))]) {
                Some(0) => self.replace_image(target, app),
                Some(_) => self.start_crop(target),
                None => {}
            }
            let width = ui.available_width();
            if widgets::button_wide(ui, Some(Icon::Download), "Save image as a file", Kind::Secondary, true, width).clicked() {
                self.save_image(target, app);
            }
            section(ui);
        }
        let turnable = single.filter(|t| self.is_image(*t) || matches!(t, Target::Object(i) if matches!(self.cur().object(*i).map(|o| &o.kind), Some(ExistingKind::Shape))));
        if single.is_some() {
            self.geometry(ui, turnable, app);
            section(ui);
        }

        if self.editing.is_none() {
            self.arrange_rows(ui);
            section(ui);
        }
        match widgets::button_row(ui, &[(Some(Icon::Copy), "Duplicate", Kind::Secondary, true), (Some(Icon::Trash), "Delete", Kind::Danger, true)]) {
            Some(0) => {
                self.finish_editing();
                self.duplicate(app);
            }
            Some(_) => self.delete_selection(),
            None => {}
        }
        let reset: Vec<usize> = self.selection.iter().filter_map(|t| if let Target::Object(i) = t { self.cur().edit(*i).filter(|e| !e.is_noop()).map(|e| e.index) } else { None }).collect();
        if !reset.is_empty() && self.editing.is_none() && widgets::button_ex(ui, Some(Icon::Undo), "Restore original", Kind::Ghost, true).clicked() {
            let before = self.snapshot();
            self.cur_mut().edits.retain(|e| !reset.contains(&e.index));
            self.commit(before);
        }
    }

    fn font_name(&self) -> String {
        let objects = self.cur().objects.clone().unwrap_or_default();
        let style = match &self.editing {
            Some(editing) => editing.typing.or_else(|| editing.change.rich.style_at(if editing.selected.is_empty() { editing.selected.start.saturating_sub(1) } else { editing.selected.start })),
            None => self.selection.iter().find_map(|t| if let Target::Object(i) = t { self.cur().text_of(*i)?.rich.style_at(0) } else { None }),
        };
        style.map(|s| objects.font_label(&s)).unwrap_or_default()
    }

    /// Position, size, rotation and mirroring.
    fn geometry(&mut self, ui: &mut Ui, turnable: Option<Target>, app: &mut App) {
        let ctx = ui.ctx().clone();
        let [target] = self.selection[..] else { return };
        let Some(was) = self.cur().rect(target) else { return };
        let mut r = was;
        let words = match target {
            Target::Item(id) => self.item(id).is_some_and(|i| i.kind == ItemKind::Text),
            Target::Object(i) => self.cur().object(i).is_some_and(|o| o.text().is_some()),
        };
        widgets::section_label(ui, "Position and size");
        const MM: f32 = 25.4 / 72.0;
        let half = (ui.available_width() - 10.0) / 2.0;
        for (row, pair) in [[("X", 0), ("Y", 1)], [("W", 2), ("H", 3)]].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (label, k) in pair {
                    let (tag, _) = ui.allocate_exact_size(vec2(18.0, 28.0), Sense::hover());
                    ui.painter().text(tag.left_center(), egui::Align2::LEFT_CENTER, label, theme::bold(12.0), pal().weak);
                    let mut mm = r[k] * MM;
                    let field = egui::DragValue::new(&mut mm).speed(0.2).fixed_decimals(1).suffix(" mm").range(if row == 1 { 1.0..=5000.0 } else { -5000.0..=5000.0 });
                    let response = ui.add_enabled_ui(!(row == 1 && words), |ui| ui.add_sized([half - 18.0, 28.0], field)).inner;
                    if response.changed() {
                        r[k] = mm / MM;
                        // Pictures keep their proportions when a number is typed.
                        if row == 1 && turnable.is_some_and(|t| self.is_image(t)) {
                            let other = 5 - k;
                            r[other] = was[other] * r[k] / was[k].max(0.01);
                        }
                    }
                    if k % 2 == 0 {
                        ui.add_space(10.0);
                    }
                }
            });
        }
        if r != was {
            let before = self.snapshot();
            if r[2..] == was[2..] {
                self.move_target(target, r[0] - was[0], r[1] - was[1]);
            } else {
                match target {
                    Target::Item(id) => {
                        if let Some(item) = self.item_mut(id) {
                            item.set_rect(r);
                        }
                    }
                    Target::Object(i) => {
                        let Some(rect) = self.cur().object(i).map(|o| o.rect) else { return };
                        let edit = self.cur_mut().edit_mut(i);
                        let place = edit.place.unwrap_or(super::Placement { rect, turns: 0, flip_h: false, flip_v: false });
                        edit.place = Some(super::Placement { rect: r, ..place });
                        (edit.dx, edit.dy) = (0.0, 0.0);
                    }
                }
            }
            self.commit_merged(before, "geometry", &ctx);
        }
        if let Some(target) = turnable {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (icon, tip, turns, h, v) in [
                    (Icon::RotateCcw, "Rotate left", 3, false, false),
                    (Icon::RotateCw, "Rotate right", 1, false, false),
                    (Icon::FlipH, "Mirror horizontally", 0, true, false),
                    (Icon::FlipV, "Mirror vertically", 0, false, true),
                ] {
                    if widgets::icon_button(ui, icon, tip, true).clicked() {
                        self.turn(target, turns, h, v, app);
                    }
                }
            });
        }
    }

    fn arrange_rows(&mut self, ui: &mut Ui) {
        let many = self.selection.len() > 1;
        widgets::section_label(ui, if many { "Align with each other" } else { "Align on the page" });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = ((ui.available_width() - 6.0 * 32.0) / 5.0).clamp(1.0, 10.0);
            for (tip, horizontal, at) in [("Left", true, 0.0), ("Centre", true, 0.5), ("Right", true, 1.0), ("Top", false, 0.0), ("Middle", false, 0.5), ("Bottom", false, 1.0)] {
                if align_button(ui, horizontal, at, tip) {
                    self.align(horizontal, at);
                }
            }
        });
        if self.selection.len() > 2 {
            if let Some(i) = widgets::button_row(ui, &[(None, "Space across", Kind::Secondary, true), (None, "Space down", Kind::Secondary, true)]) {
                self.distribute(i == 0);
            }
        }
        if let Some(i) = widgets::button_row(ui, &[(None, "Bring to front", Kind::Secondary, true), (None, "Send to back", Kind::Secondary, true)]) {
            self.reorder(i == 0);
        }
    }

    fn item_properties(&mut self, ui: &mut Ui, id: u64) {
        let Some(mut item) = self.item(id).cloned() else { return };
        let original = item.clone();
        let mut any = false;
        if item.kind == ItemKind::Stamp {
            stamp_menu(ui, &mut item.text);
        }
        if item.kind == ItemKind::Stamp {
            widgets::slider_row(ui, "Text size", &mut item.size, 5.0..=96.0, None, " pt", 0);
            any = true;
        }
        if !matches!(item.kind, ItemKind::Text | ItemKind::Image | ItemKind::Signature | ItemKind::Whiteout | ItemKind::Note) {
            color_row(ui, "Colour", &mut item.color);
            any = true;
        }
        if item.kind == ItemKind::Whiteout {
            let mut cover = item.fill.unwrap_or([255, 255, 255]);
            if color_row(ui, "Cover colour", &mut cover) {
                item.fill = Some(cover);
            }
            widgets::note(ui, Icon::Alert, "Not secure redaction: covered content remains in the file.", pal().warning);
            any = true;
        }
        if matches!(item.kind, ItemKind::Draw | ItemKind::Line | ItemKind::Rect | ItemKind::Ellipse | ItemKind::Underline | ItemKind::Strike | ItemKind::Stamp) {
            widgets::slider_row(ui, "Line width", &mut item.stroke_width, 0.5..=12.0, None, " pt", 1);
        }
        if matches!(item.kind, ItemKind::Rect | ItemKind::Ellipse) {
            fill_row(ui, &mut item.fill);
        }
        if !matches!(item.kind, ItemKind::Whiteout | ItemKind::Note) {
            let mut percent = item.opacity * 100.0;
            if widgets::slider_row(ui, "Opacity", &mut percent, 10.0..=100.0, None, "%", 0) {
                item.opacity = percent / 100.0;
            }
            any = true;
        }
        if any {
            section(ui);
        }
        if item != original {
            let before = self.snapshot();
            if let Some(slot) = self.item_mut(id) {
                *slot = item;
            }
            self.commit_merged(before, &format!("item-{id}"), ui.ctx());
        }
    }
}

fn section(ui: &mut Ui) {
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
}

fn font_menu(ui: &mut Ui, font: Option<FontChoice>, original: &str, pick: &mut dyn FnMut(FontChoice)) {
    const ROW: f32 = 30.0;
    static FONTS: std::sync::OnceLock<Vec<FontChoice>> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(FontChoice::all);
    widgets::field(ui, "Font", |ui| {
        let shown = font.map(|f| f.label().to_string()).unwrap_or_else(|| original.to_string());
        let button = widgets::dropdown(ui, &shown, ui.available_width());
        let search = button.id.with("search");
        let opened = button.clicked();
        egui::Popup::menu(&button).width(button.rect.width().max(250.0)).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let mut words = if opened { String::new() } else { ui.data(|d| d.get_temp::<String>(search)).unwrap_or_default() };
            let width = ui.available_width() - 16.0;
            let field = widgets::text_input(ui, &mut words, "Search fonts", width);
            if opened {
                field.request_focus();
            }
            ui.data_mut(|d| d.insert_temp(search, words.clone()));
            let words = words.trim().to_lowercase();
            let found: Vec<FontChoice> = fonts.iter().copied().filter(|f| f.label().to_lowercase().contains(&words)).collect();
            if found.is_empty() {
                widgets::small(ui, "No font with this name.");
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut list = ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).id_salt(&words);
            if opened && let Some(at) = found.iter().position(|f| Some(*f) == font) {
                list = list.vertical_scroll_offset((at as f32 - 4.0).max(0.0) * ROW);
            }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && !words.is_empty();
            let p = pal();
            list.show_rows(ui, ROW, found.len(), |ui, rows| {
                // Fonts are read from disk a few at a time, so that scrolling stays smooth.
                let mut budget = 3;
                for i in rows {
                    let choice = found[i];
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, ROW), Sense::click());
                    let on = font == Some(choice);
                    if on || response.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(7), if on { p.accent_soft } else { p.surface2 });
                    }
                    let family = super::text::preview_font(ui.ctx(), choice, &mut budget);
                    let ink = if on { p.accent_text } else { p.text };
                    let name = widgets::elided(ui, choice.label(), egui::FontId::new(14.5, family), ink, rect.width() - 34.0);
                    ui.painter().galley(egui::pos2(rect.left() + 10.0, rect.center().y - name.size().y / 2.0), name, ink);
                    if on {
                        icons::paint(ui.painter(), egui::Rect::from_center_size(rect.right_center() - vec2(14.0, 0.0), vec2(14.0, 14.0)), Icon::Check, p.accent_text);
                    }
                    if response.clicked() || enter && i == 0 {
                        pick(choice);
                        ui.close();
                    }
                }
            });
        });
    });
}

fn size_control(ui: &mut Ui, size: f32, pick: &mut dyn FnMut(f32)) {
    let mut value = size;
    let gap = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 2.0;
    if ui.add_sized([72.0, 28.0], egui::DragValue::new(&mut value).range(3.0..=300.0).speed(0.1).max_decimals(1).suffix(" pt")).changed() {
        pick(value);
    }
    let button = widgets::icon_button_sized(ui, Icon::ChevronDown, "Usual sizes", true, false, 28.0);
    ui.spacing_mut().item_spacing.x = gap;
    egui::Popup::menu(&button).width(96.0).show(|ui| {
        for s in SIZES {
            if widgets::option_row(ui, &format!("{s} pt"), (s - size).abs() < 0.05) {
                pick(s);
                ui.close();
            }
        }
    });
}

/// Tool in the rail: an icon, with its name next to it when there is room.
fn tool_button(ui: &mut Ui, icon: Icon, label: &str, tip: &str, on: bool) -> egui::Response {
    let p = pal();
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    let active = anim::toggle(ui.ctx(), response.id.with("on"), on);
    ui.painter().rect_filled(rect, CornerRadius::same(9), anim::blend(p.surface2.gamma_multiply(t), p.accent_soft, active));
    let ink = theme::mix(theme::mix(p.soft, p.text, t), p.accent_text, active);
    icons::paint(ui.painter(), egui::Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(18.0, 18.0)), icon, ink);
    if !label.is_empty() {
        let name = widgets::elided(ui, label, theme::bold(12.5), ink, rect.width() - 44.0);
        ui.painter().galley(egui::pos2(rect.left() + 38.0, rect.center().y - name.size().y / 2.0), name, ink);
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tip));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

fn letter(ui: &mut Ui, text: &str, on: bool, tip: &str) -> bool {
    let p = pal();
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    let active = anim::toggle(ui.ctx(), response.id.with("on"), on);
    ui.painter().rect(rect, CornerRadius::same(7), anim::blend(p.surface2.gamma_multiply(t), p.accent_soft, active), Stroke::new(1.0, theme::mix(p.border, p.accent, active)), StrokeKind::Inside);
    let mut style = RichText::new(text).font(theme::heavy(13.5)).color(if on { p.accent_text } else { p.text });
    if text == "I" {
        style = style.italics();
    }
    ui.place(rect, egui::Label::new(style).selectable(false));
    response.on_hover_text(tip).clicked()
}

fn align_row(ui: &mut Ui, align: &mut TextAlign, justify: bool) {
    widgets::field(ui, "Alignment", |ui| {
        let all = [(TextAlign::Left, "Left"), (TextAlign::Center, "Centre"), (TextAlign::Right, "Right"), (TextAlign::Justify, "Justify")];
        widgets::segmented_wide(ui, align, &all[..if justify { 4 } else { 3 }]);
    });
}

/// Small drawing of two bars against an edge.
fn align_button(ui: &mut Ui, horizontal: bool, at: f32, tip: &str) -> bool {
    let p = pal();
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 30.0), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    ui.painter().rect_filled(rect, CornerRadius::same(7), p.surface2.gamma_multiply(t));
    let c = rect.center();
    let ink = theme::mix(p.soft, p.accent_text, t);
    let turn = |x: f32, y: f32| if horizontal { c + vec2(x, y) } else { c + vec2(y, x) };
    let edge = (at - 0.5) * 16.0;
    ui.painter().line_segment([turn(edge, -8.0), turn(edge, 8.0)], Stroke::new(1.4, ink));
    for (length, y) in [(12.0, -3.5), (7.0, 3.5)] {
        let from = edge - length * at + (0.5 - at) * 4.0;
        ui.painter().rect_filled(egui::Rect::from_two_pos(turn(from, y - 1.8), turn(from + length, y + 1.8)), CornerRadius::same(1), ink);
    }
    response.on_hover_text(tip).clicked()
}

fn stamp_menu(ui: &mut Ui, stamp: &mut String) {
    let options: Vec<(String, String)> = STAMPS.iter().map(|s| (s.to_string(), s.to_string())).collect();
    widgets::field(ui, "Stamp", |ui| {
        let width = ui.available_width();
        widgets::select(ui, "stamp", stamp, &options, width)
    });
}

fn fill_row(ui: &mut Ui, fill: &mut Option<[u8; 3]>) {
    let mut filled = fill.is_some();
    if widgets::check(ui, &mut filled, "Fill") {
        *fill = filled.then_some([0xe8, 0xf0, 0xff]);
    }
    if let Some(fill) = fill {
        color_row(ui, "Fill colour", fill);
    }
}

fn color_row(ui: &mut Ui, label: &str, color: &mut [u8; 3]) -> bool {
    widgets::field(ui, label, |ui| {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            changed |= widgets::color_edit(ui, color);
            for preset in [[0x1c, 0x20, 0x2e], [0xb4, 0x23, 0x2a], [0x17, 0x5c, 0xd3], [0x17, 0x84, 0x5b], [0xff, 0xe0, 0x3d], [0xff, 0xff, 0xff]] {
                let (rect, response) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                let t = anim::toggle(ui.ctx(), response.id, response.hovered());
                ui.painter().circle(rect.center(), 7.5 + 1.5 * t, rgb(preset), Stroke::new(1.0, pal().btn_border));
                if *color == preset {
                    ui.painter().circle_stroke(rect.center(), 10.0, Stroke::new(1.5, pal().accent));
                }
                if response.clicked() {
                    *color = preset;
                    changed = true;
                }
            }
        });
        changed
    })
}

