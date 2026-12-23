//! Main views: Overview, Page workspace, Convert, Recent sources and Settings.

use egui::{Align2, Color32, CornerRadius, Frame, Margin, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::anim;
use super::app::{App, Mode, PickKind, SettingsTab, ToastKind};
use super::icons::{self, Icon};
use super::modals::{self, Modal};
use super::theme::{self, pal};
use super::tour;
use super::widgets::{self, Kind};
use crate::prefs::{Accent, Density, FontScale, ThemeMode, Tone};
use crate::services::monitor::{Command, UpdateStatus};
use crate::workspace::{PageOverlay, SourceKind};

#[derive(Clone, Copy)]
pub enum Tool {
    Design,
    EditPdf,
    Organize,
    PdfToWord,
    PdfToImages,
    Compress,
    ImagesToPdf,
    ImageToText,
    FormatConverter,
    PhotoEditing,
    Split,
    WordToPdf,
}

impl Tool {
    pub(super) fn info(self) -> (Icon, &'static str, &'static str) {
        match self {
            Tool::Design => (Icon::Shapes, "Design Studio", "Make slides, posters, signs and posts from templates, layers and components"),
            Tool::EditPdf => (Icon::FilePen, "Edit PDF", "Edit text and images, add signatures, highlights, stamps and shapes"),
            Tool::Organize => (Icon::Layers, "Merge & organize", "Reorder, rotate, duplicate and combine pages from many files"),
            Tool::PdfToWord => (Icon::FileText, "PDF to Word", "Real headings, lists and tables that look like the PDF"),
            Tool::PdfToImages => (Icon::Image, "PDF to images", "Export pages as high-quality PNG or JPG"),
            Tool::Compress => (Icon::Archive, "Compress PDF", "Target a size in % or MB, control DPI, quality and colour"),
            Tool::ImagesToPdf => (Icon::FilePlus, "Images to PDF", "Build a polished PDF from your image files"),
            Tool::ImageToText => (Icon::ScanText, "Image to text", "Extract text (OCR) from photos, screenshots and scans"),
            Tool::FormatConverter => (Icon::Refresh, "Format converter", "Convert WebP, PNG, JPG and more, shrink to a size limit and strip location data"),
            Tool::PhotoEditing => (Icon::Crop, "Photo Editing", "Crop, rotate, watermark, resize and adjust photos"),
            Tool::Split => (Icon::Scissors, "Split PDF", "Every page, groups of N pages, or custom ranges"),
            Tool::WordToPdf => (Icon::Pdf, "Word to PDF", "Turn a .docx into a PDF with Word, LibreOffice or the built-in renderer"),
        }
    }

    pub(super) fn tone(self) -> (Color32, Color32) {
        let p = pal();
        match self {
            Tool::EditPdf | Tool::Organize | Tool::ImageToText | Tool::Split => (p.tone_lavender, p.ink_lavender),
            Tool::PdfToWord | Tool::Compress | Tool::WordToPdf => (p.tone_blue, p.ink_blue),
            Tool::PdfToImages | Tool::PhotoEditing | Tool::Design => (p.tone_orange, p.ink_orange),
            Tool::ImagesToPdf | Tool::FormatConverter => (p.tone_green, p.ink_green),
        }
    }
}

pub fn start_tool(app: &mut App, ctx: &egui::Context, tool: Tool) {
    if app.locked() {
        return;
    }
    match tool {
        Tool::Design => app.set_mode(Mode::Design),
        Tool::EditPdf => {
            let single_pdf = app.ws.sources.iter().filter(|s| s.kind == SourceKind::Pdf).count() == 1;
            if single_pdf && app.editor.as_ref().map(|e| !e.is_open()).unwrap_or(true) {
                let s = app.ws.sources.iter().find(|s| s.kind == SourceKind::Pdf).cloned().unwrap();
                app.open_in_editor(ctx, s.name, s.path, s.bytes, s.password);
            } else {
                app.set_mode(Mode::Edit);
            }
        }
        Tool::Organize => {
            app.set_mode(Mode::Workspace);
            if app.ws.pages.is_empty() {
                app.pick_files(ctx, PickKind::Any);
            }
        }
        Tool::PdfToWord => app.modal = Some(Modal::Word(modals::WordState::new(&app.prefs))),
        Tool::PdfToImages => app.modal = Some(Modal::Images(modals::ImagesState::new(&app.prefs, !app.ws.selected.is_empty()))),
        Tool::Compress => {
            let mut state = Box::<modals::CompressState>::default();
            // Preselect the workspace document when exactly one PDF is open.
            let pdfs: Vec<_> = app.ws.sources.iter().filter(|s| s.kind == SourceKind::Pdf).collect();
            if pdfs.len() == 1 {
                let s = pdfs[0];
                state.picker.file = Some(modals::PickedPdf { name: s.name.clone(), path: s.path.clone(), bytes: s.bytes.clone(), pages: s.page_count, password: s.password.clone(), locked: false });
            }
            app.modal = Some(Modal::Compress(state));
        }
        Tool::ImagesToPdf => {
            app.set_mode(Mode::Workspace);
            app.pick_files(ctx, PickKind::Images);
        }
        Tool::ImageToText => app.modal = Some(Modal::ImageText(Box::new(modals::OcrState::new(&app.prefs)))),
        Tool::FormatConverter => app.modal = Some(Modal::ImageConvert(Box::default())),
        Tool::PhotoEditing => app.set_mode(Mode::Photo),
        Tool::Split => app.modal = Some(Modal::Split(modals::SplitState::default())),
        Tool::WordToPdf => app.modal = Some(Modal::WordToPdf(modals::WordToPdfState::default())),
    }
}

const HOME_TOOLS: [Tool; 12] = [Tool::Design, Tool::EditPdf, Tool::Organize, Tool::PdfToWord, Tool::PdfToImages, Tool::Compress, Tool::ImagesToPdf, Tool::ImageToText, Tool::FormatConverter, Tool::PhotoEditing, Tool::Split, Tool::WordToPdf];

fn tool_grid(app: &mut App, ui: &mut Ui, tools: &[Tool]) {
    let ctx = ui.ctx().clone();
    let top = ui.cursor().min;
    let gap = 12.0;
    let avail = ui.available_width();
    let columns = ((avail + gap) / (330.0 + gap)).floor().clamp(1.0, 3.0) as usize;
    let width = (avail - gap * (columns as f32 - 1.0)) / columns as f32;
    for row in tools.chunks(columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for tool in row {
                let (icon, title, desc) = tool.info();
                let (tone, ink) = tool.tone();
                if widgets::tool_card(ui, icon, tone, ink, title, desc, width).clicked() {
                    start_tool(app, &ctx, *tool);
                }
            }
        });
        ui.add_space((gap - ui.spacing().item_spacing.y).max(0.0));
    }
    tour::mark(ui, "tasks", Rect::from_min_max(top, pos2(top.x + avail, ui.cursor().top() - gap)));
}

/// Eyebrow, headline and description, with optional actions on the right.
fn page_header(ui: &mut Ui, eyebrow: &str, title: &str, subtitle: &str, actions: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((width - 340.0).max(260.0));
            ui.spacing_mut().item_spacing.y = 4.0;
            widgets::eyebrow(ui, eyebrow);
            ui.label(RichText::new(title).font(theme::heavy(25.0)));
            ui.add(egui::Label::new(RichText::new(subtitle).size(12.5).color(pal().weak)).wrap());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
    });
    ui.add_space(14.0);
}

/// A scrolling page: content is inset so the scroll bar never touches it.
fn scroll_page(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    theme::bar_in_margin(ui, 10.0);
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        Frame::new().inner_margin(Margin { left: 0, right: 12, top: 2, bottom: 12 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    });
}

// -------------------------------------------------------------------------------------------------------
// Overview

/// Decorative fanned pages on the right of the welcome card.
fn hero_art(ui: &Ui, rect: Rect) {
    let p = pal();
    let painter = ui.painter().with_clip_rect(rect);
    let center = rect.center();
    // The rings stay inside the card instead of being cut off by it.
    let reach = rect.width().min(rect.height()) / 2.0;
    for (part, alpha) in [(1.0, 0.05), (0.74, 0.07), (0.48, 0.09)] {
        painter.circle_filled(center, reach * part, p.accent.gamma_multiply(alpha));
    }
    let sheet = |offset: Vec2, angle: f32, fill: Color32, accented: bool| {
        let (sin, cos) = angle.to_radians().sin_cos();
        let turn = |x: f32, y: f32| center + offset + vec2(x * cos - y * sin, x * sin + y * cos);
        let shape = |x0: f32, y0: f32, x1: f32, y1: f32| vec![turn(x0, y0), turn(x1, y0), turn(x1, y1), turn(x0, y1)];
        painter.add(egui::Shape::convex_polygon(shape(-46.0, -58.0, 46.0, 66.0), Color32::from_black_alpha(if p.dark { 60 } else { 12 }), Stroke::NONE));
        painter.add(egui::Shape::convex_polygon(shape(-48.0, -64.0, 48.0, 62.0), fill, Stroke::new(1.0, p.accent_text.gamma_multiply(0.35))));
        if accented {
            painter.add(egui::Shape::convex_polygon(shape(-34.0, -48.0, 8.0, -40.0), p.accent_text, Stroke::NONE));
            for (i, w) in [68.0, 60.0, 68.0, 44.0].iter().enumerate() {
                let y = -24.0 + i as f32 * 13.0;
                painter.add(egui::Shape::convex_polygon(shape(-34.0, y, -34.0 + w, y + 5.0), p.weak.gamma_multiply(0.35), Stroke::NONE));
            }
            painter.add(egui::Shape::convex_polygon(shape(-34.0, 32.0, 34.0, 46.0), p.accent_soft, Stroke::NONE));
        }
    };
    sheet(vec2(-44.0, 10.0), -13.0, theme::mix(p.surface, p.accent_soft, 0.7), false);
    sheet(vec2(44.0, 12.0), 12.0, theme::mix(p.surface, p.accent_soft, 0.7), false);
    sheet(vec2(0.0, -2.0), 0.0, p.surface, true);
}

fn welcome_card(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let ctx = ui.ctx().clone();
    let fill = theme::mix(p.surface, p.accent_soft, if p.dark { 0.28 } else { 0.22 });
    let border = theme::mix(p.border, p.accent_text, 0.18);
    Frame::new().fill(fill).stroke(Stroke::new(1.0, border)).corner_radius(CornerRadius::same(18)).inner_margin(Margin { left: 32, right: 24, top: 28, bottom: 24 }).show(ui, |ui| {
        let width = ui.available_width();
        ui.set_width(width);
        let art = width > 700.0;
        let response = ui
            .vertical(|ui| {
                ui.set_max_width(if art { width - 300.0 } else { width });
                widgets::eyebrow(ui, "Workspace overview");
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new("Manage your PDF documents.").font(theme::heavy(31.0))).wrap());
                ui.add_space(4.0);
                ui.scope(|ui| {
                    ui.set_max_width(470.0);
                    let text = "Open files to combine, reorder, and convert pages in one workspace. Your documents are processed locally on this device.";
                    ui.add(egui::Label::new(RichText::new(text).size(13.0).color(p.weak)).wrap());
                });
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    let open = widgets::button_large(ui, Some(Icon::Plus), "Open documents", Kind::Primary, !app.busy(), Some("Ctrl O"));
                    tour::mark(ui, "open", open.rect);
                    if open.clicked() {
                        app.pick_files(&ctx, PickKind::Any);
                    }
                    if widgets::button_large(ui, Some(Icon::FolderOpen), "Go to workspace", Kind::Secondary, true, None).clicked() {
                        app.set_mode(Mode::Workspace);
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for (icon, text) in [(Icon::Lock, "Local processing"), (Icon::FileText, "PDFs, images and Word")] {
                        icons::icon(ui, icon, 14.0, p.accent_text);
                        ui.label(RichText::new(text).size(11.5).color(p.weak));
                        ui.add_space(10.0);
                    }
                });
            })
            .response;
        if art {
            let rect = Rect::from_min_max(pos2(response.rect.left() + width - 290.0, response.rect.top()), pos2(response.rect.left() + width, response.rect.bottom()));
            hero_art(ui, rect);
        }
    });
}

fn stat_card(ui: &mut Ui, width: f32, icon: Icon, tone: (Color32, Color32), label: &str, value: &str, foot: &str, small_value: bool) {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 80.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(13), p.surface, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let chip = Rect::from_min_size(rect.min + vec2(16.0, 21.0), Vec2::splat(38.0));
    ui.painter().rect_filled(chip, CornerRadius::same(11), tone.0);
    icons::paint(ui.painter(), chip.shrink(10.0), icon, tone.1);
    let x = chip.right() + 13.0;
    ui.painter().text(pos2(x, rect.top() + 29.0), Align2::LEFT_CENTER, label, egui::FontId::proportional(11.5), p.weak);
    let (size, color) = if small_value { (15.0, p.success) } else { (21.0, p.text) };
    ui.painter().text(pos2(x, rect.top() + 51.0), Align2::LEFT_CENTER, value, theme::heavy(size), color);
    if width > 250.0 {
        ui.painter().text(rect.right_bottom() + vec2(-14.0, -14.0), Align2::RIGHT_BOTTOM, foot, egui::FontId::proportional(10.5), p.weak.gamma_multiply(0.8));
    }
}

pub fn home(app: &mut App, ui: &mut Ui) {
    let p = pal();
    scroll_page(ui, |ui| {
        welcome_card(app, ui);
        ui.add_space(8.0);
        let gap = 12.0;
        let width = (ui.available_width() - gap * 2.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            stat_card(ui, width, Icon::Layers, (p.tone_lavender, p.ink_lavender), "Pages in workspace", &app.ws.pages.len().to_string(), "Current session", false);
            stat_card(ui, width, Icon::HardDrive, (p.tone_green, p.ink_green), "Sources opened", &app.ws.sources.len().to_string(), "Local files", false);
            stat_card(ui, width, Icon::Shield, (p.tone_orange, p.ink_orange), "File processing", "On this device", "No cloud upload", true);
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("Common tasks").font(theme::heavy(17.0)));
                ui.label(RichText::new("Choose a tool to get started.").size(12.0).color(p.weak));
            });
            widgets::right_row(ui, |ui| widgets::small(ui, format!("{} available tools", HOME_TOOLS.len())));
        });
        ui.add_space(6.0);
        tool_grid(app, ui, &HOME_TOOLS);
        ui.add_space(8.0);
        Frame::new().fill(p.success_soft).stroke(Stroke::new(1.0, p.success_border)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icons::icon(ui, Icon::Lock, 20.0, p.success);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new("Private by design.").font(theme::bold(12.0)).color(p.success));
                    ui.label(RichText::new("PDF Studio does not upload your documents to a cloud service.").size(11.5).color(p.weak));
                });
                widgets::right_row(ui, |ui| {
                    if widgets::button_ex(ui, Some(Icon::ArrowRight), "Learn more", Kind::Ghost, true).clicked() {
                        app.modal = Some(Modal::About(Default::default()));
                    }
                });
            });
        });
    });
}

// -------------------------------------------------------------------------------------------------------
// Page workspace

const CARD_W: f32 = 176.0;
const CARD_H: f32 = 250.0;
const THUMB: u32 = 260;

pub fn workspace(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let ctx = ui.ctx().clone();
    let has = !app.ws.pages.is_empty();
    let all = ui.available_rect_before_wrap();
    tour::mark(ui, "pages", Rect::from_min_max(all.min + vec2(0.0, 84.0), all.max - vec2(12.0, 0.0)));
    Frame::new().inner_margin(Margin { right: 12, ..Margin::ZERO }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        page_header(ui, "Page management", "Page workspace", "Arrange your pages exactly how you want them. Drag to reorder, select multiple pages, then export a clean PDF.", |ui| {
            let export = widgets::button_ex(ui, Some(Icon::Download), "Merge & export PDF", Kind::Primary, has).on_hover_text("Ctrl+S");
            tour::mark(ui, "export", export.rect);
            if export.clicked() {
                app.modal = Some(Modal::Export(modals::ExportState::new(&app.export, false)));
            }
            if widgets::secondary(ui, Icon::FolderOpen, "Add files").on_hover_text("Ctrl+O").clicked() {
                app.pick_files(&ctx, PickKind::Any);
            }
        });
        if !has {
            empty_workspace(app, ui);
        } else {
            toolbar(app, ui);
        }
    });
    if app.ws.pages.is_empty() {
        return;
    }
    ui.add_space(10.0);
    Frame::new().inner_margin(Margin { right: 12, ..Margin::ZERO }).show(ui, |ui| {
        let height = ui.available_height();
        Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(1)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(height - 4.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Panel::top("grid-head").show_separator_line(false).frame(Frame::new().inner_margin(Margin::symmetric(14, 9))).show(ui, |ui| grid_header(app, ui));
            egui::Panel::bottom("grid-foot").show_separator_line(false).frame(Frame::new().inner_margin(Margin::symmetric(14, 8))).show(ui, |ui| {
                let line = ui.max_rect().expand2(vec2(14.0, 8.0));
                ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0, p.border));
                ui.horizontal(|ui| {
                    let selected = app.ws.selected.len();
                    widgets::small(ui, format!("{} page{} total · {selected} selected", app.ws.pages.len(), if app.ws.pages.len() == 1 { "" } else { "s" }));
                    widgets::right_row(ui, |ui| widgets::small(ui, "Shift-click range · Ctrl-click multiple · Ctrl+arrows move · Enter preview"));
                });
            });
            egui::CentralPanel::default().frame(Frame::new().fill(p.canvas)).show(ui, |ui| {
                dots(ui, ui.max_rect());
                page_grid(app, ui);
            });
        });
    });
}

/// The faint dotted paper behind the page grid.
fn dots(ui: &Ui, rect: Rect) {
    let p = pal();
    let color = p.border.gamma_multiply(if p.dark { 0.9 } else { 1.2 });
    let mut y = rect.top() + 8.0;
    while y < rect.bottom() {
        let mut x = rect.left() + 8.0;
        while x < rect.right() {
            ui.painter().rect_filled(Rect::from_center_size(pos2(x, y), Vec2::splat(1.4)), CornerRadius::ZERO, color);
            x += 18.0;
        }
        y += 18.0;
    }
}

fn empty_workspace(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    let height = (ui.available_height() - 16.0).clamp(280.0, 460.0);
    if widgets::drop_zone(ui, Icon::Download, "Drop PDFs, images or Word files here", "or click to browse · PDF, PNG, JPG, WebP, BMP, GIF, TIFF, DOCX", height, hovering).clicked() {
        app.pick_files(&ctx, PickKind::Any);
    }
}

fn toolbar(app: &mut App, ui: &mut Ui) {
    let p = pal();
    Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let has = !app.ws.pages.is_empty();
            if widgets::icon_button(ui, Icon::Undo, "Undo (Ctrl+Z)", app.ws.can_undo()).clicked() {
                app.ws.undo();
            }
            if widgets::icon_button(ui, Icon::Redo, "Redo (Ctrl+Y)", app.ws.can_redo()).clicked() {
                app.ws.redo();
            }
            ui.separator();
            if widgets::icon_button(ui, Icon::RotateCcw, "Rotate left (Shift+R)", has).clicked() {
                app.ws.rotate_selected(-90);
            }
            if widgets::icon_button(ui, Icon::RotateCw, "Rotate right (R)", has).clicked() {
                app.ws.rotate_selected(90);
            }
            if widgets::icon_button(ui, Icon::Copy, "Duplicate (Ctrl+D)", has).clicked() {
                app.ws.duplicate_selected();
            }
            if widgets::icon_button(ui, Icon::Trash, "Delete (Del)", has).clicked() {
                app.request_delete();
            }
            ui.separator();
            if widgets::icon_button(ui, Icon::Type, "Add text to selected pages", has).clicked() {
                app.modal = Some(Modal::TextOverlay(modals::TextOverlayState::default()));
            }
            if widgets::icon_button(ui, Icon::Square, "Add a cover block to selected pages", has).clicked() {
                app.modal = Some(Modal::CoverOverlay([255, 255, 255]));
            }
            if widgets::icon_button(ui, Icon::FilePlus, "Insert blank page (Ctrl+Shift+N)", true).clicked() {
                app.ws.add_blank_page();
            }
            if widgets::icon_button(ui, Icon::Grid, "Select all (Ctrl+A)", has).clicked() {
                app.ws.select_all();
            }
            ui.separator();
            if widgets::button_ex(ui, Some(Icon::Scissors), "Split", Kind::Ghost, has).on_hover_text("Split into separate PDFs").clicked() {
                app.modal = Some(Modal::Split(modals::SplitState::default()));
            }
            if widgets::button_ex(ui, Some(Icon::Image), "Images", Kind::Ghost, has).on_hover_text("Export pages as images").clicked() {
                app.modal = Some(Modal::Images(modals::ImagesState::new(&app.prefs, !app.ws.selected.is_empty())));
            }
            if widgets::button_ex(ui, Some(Icon::Download), "Export selected", Kind::Ghost, !app.ws.selected.is_empty()).on_hover_text("Ctrl+Shift+S").clicked() {
                app.modal = Some(Modal::Export(modals::ExportState::new(&app.export, true)));
            }
        });
    });
}

fn grid_header(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let line = ui.max_rect().expand2(vec2(14.0, 9.0));
    ui.painter().hline(line.x_range(), line.bottom(), Stroke::new(1.0, p.border));
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Pages").font(theme::bold(13.0)));
                widgets::badge(ui, &app.ws.pages.len().to_string(), p.accent_text);
            });
            widgets::small(ui, if app.ws.search.trim().is_empty() { "Drag pages to reorder them" } else { "Clear the search to reorder pages" });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::Reverse, "Reverse page order", app.ws.pages.len() > 1).clicked() {
                app.ws.reverse();
            }
            if !app.ws.search.is_empty() && widgets::icon_button(ui, Icon::Close, "Clear search", true).clicked() {
                app.ws.search.clear();
            }
            let search = widgets::text_input(ui, &mut app.ws.search, "Find a page  (Ctrl+F)", 200.0);
            if app.search_focus {
                search.request_focus();
                app.search_focus = false;
            }
            icons::icon(ui, Icon::Search, 15.0, p.weak);
        });
    });
}

/// A small button drawn inside a page card.
fn card_button(ui: &mut Ui, id: egui::Id, rect: Rect, icon: Icon, tooltip: &str, enabled: bool) -> bool {
    let p = pal();
    let response = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && response.hovered();
    if hovered {
        ui.painter().rect_filled(rect, CornerRadius::same(6), p.accent_soft);
    }
    let color = if !enabled { p.weak.gamma_multiply(0.4) } else if hovered { p.accent_text } else { p.soft };
    icons::paint(ui.painter(), rect.shrink(4.0), icon, color);
    response.on_hover_text(tooltip).clicked()
}

/// Remaining turn (radians) of a page that was just rotated, easing back to zero. Also reports whether it still moves.
fn card_turn(app: &mut App, id: u64, rotation: i32, dt: f32) -> (f32, bool) {
    let Some(card) = app.cards.get_mut(&id) else { return (0.0, false) };
    let before = card.rotation.replace(rotation).unwrap_or(rotation);
    if before != rotation && anim::enabled() {
        let delta = (rotation - before + 180).rem_euclid(360) - 180;
        card.turn -= (delta as f32).to_radians();
    }
    card.turn *= (-dt * 13.0).exp();
    if card.turn.abs() < 0.01 {
        card.turn = 0.0;
    }
    (card.turn, card.turn != 0.0)
}

/// Paints a page picture, turned by `angle` radians while a rotation is still settling.
fn paint_turned(painter: &egui::Painter, texture: &egui::TextureHandle, center: egui::Pos2, size: Vec2, angle: f32) {
    let mut mesh = egui::Mesh::with_texture(texture.id());
    mesh.add_rect_with_uv(Rect::from_center_size(center, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    if angle.abs() > 0.001 {
        mesh.rotate(egui::emath::Rot2::from_angle(angle), center);
    }
    painter.add(mesh);
}

/// Everything on a page card that does not react to the pointer. Also used for the cards being dragged.
#[allow(clippy::too_many_arguments)]
fn paint_card(app: &mut App, painter: &egui::Painter, rect: Rect, page: &crate::workspace::Page, index: usize, selected: bool, active: bool, hover: f32, lift: f32, turn: f32) {
    let p = pal();
    let radius = CornerRadius::same(11);
    let glow = hover.max(lift);
    if glow > 0.0 {
        let shadow = egui::Shadow {
            offset: [0, (7.0 + 13.0 * lift) as i8],
            blur: (18.0 + 18.0 * lift) as u8,
            spread: 0,
            color: theme::mix(p.accent, Color32::BLACK, lift * 0.45).gamma_multiply(0.16 * hover.min(1.0 - lift) + 0.34 * lift),
        };
        painter.add(shadow.as_shape(rect, radius));
    }
    let fill = if selected { theme::mix(p.surface, p.accent_soft, 0.55) } else { p.surface };
    let stroke = if active && selected {
        Stroke::new(2.0, p.accent_text)
    } else if selected {
        Stroke::new(1.5, p.accent_text.gamma_multiply(0.7))
    } else {
        Stroke::new(1.0, theme::mix(p.border, p.accent_text, 0.5 * glow))
    };
    painter.rect(rect, radius, fill, stroke, StrokeKind::Inside);

    // Page number.
    let number = format!("{:02}", index + 1);
    let badge = Rect::from_min_size(rect.min + vec2(9.0, 8.0), vec2(12.0 + number.len() as f32 * 7.0, 19.0));
    painter.rect_filled(badge, CornerRadius::same(6), if selected { p.accent } else { p.surface2 });
    painter.text(badge.center(), Align2::CENTER_CENTER, &number, theme::heavy(10.5), if selected { p.on_accent } else { p.soft });

    // Thumbnail.
    let zone = Rect::from_min_max(rect.min + vec2(9.0, 33.0), pos2(rect.right() - 9.0, rect.bottom() - 46.0));
    painter.rect_filled(zone, CornerRadius::same(8), p.canvas);
    let thumb_area = zone.shrink(8.0);
    let source = page.source_id().and_then(|s| app.ws.source(s)).cloned();
    // Until the turned picture is rendered, the previous one stands in, rotated.
    let texture = match app.thumbs.get(source.as_ref(), &page.content, page.rotation, THUMB) {
        Some(t) => Some((t, 0.0)),
        None => [90, 180, 270].iter().find_map(|back| app.thumbs.peek(&page.content, (page.rotation + back).rem_euclid(360), THUMB).map(|t| (t, -(*back as f32).to_radians()))),
    };
    match texture {
        Some((texture, stand_in)) => {
            let size = texture.size_vec2();
            let sideways = (stand_in / std::f32::consts::FRAC_PI_2).round() as i32 % 2 != 0;
            let shown = if sideways { vec2(size.y, size.x) } else { size };
            let k = (thumb_area.width() / shown.x).min(thumb_area.height() / shown.y);
            // Shrinks a little mid-turn so the corners stay inside the card.
            let k = k * (1.0 - 0.28 * (turn * 2.0).sin().abs());
            let image_rect = Rect::from_center_size(thumb_area.center(), shown * k);
            if turn.abs() < 0.001 {
                painter.rect_filled(image_rect.translate(vec2(0.0, 2.0)).expand(1.0), CornerRadius::same(3), Color32::from_black_alpha(if p.dark { 80 } else { 22 }));
            }
            paint_turned(painter, &texture, image_rect.center(), size * k, stand_in + turn);
            if turn.abs() < 0.001 {
                paint_overlays(app, painter, image_rect, page);
            }
        }
        None => {
            if app.thumbs.is_failed(&page.content, page.rotation, THUMB) {
                icons::paint(painter, Rect::from_center_size(thumb_area.center(), Vec2::splat(22.0)), Icon::Alert, p.warning);
            } else {
                // A quiet page-shaped placeholder that breathes while the picture is rendered.
                let (w, h) = app.ws.page_size(page);
                let k = (thumb_area.width() / w.max(1.0)).min(thumb_area.height() / h.max(1.0));
                let beat = if anim::enabled() { (painter.ctx().input(|i| i.time) * 3.2).sin() as f32 * 0.5 + 0.5 } else { 0.5 };
                painter.rect_filled(Rect::from_center_size(thumb_area.center(), vec2(w, h) * k), CornerRadius::same(3), theme::mix(p.surface, p.accent_soft, 0.25 + 0.5 * beat));
                painter.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            }
        }
    }

    // Footer: label and details.
    painter.hline(rect.x_range().shrink(1.0), rect.bottom() - 40.0, Stroke::new(1.0, p.border));
    let label: String = if page.label.chars().count() > 22 { format!("{}…", page.label.chars().take(21).collect::<String>()) } else { page.label.clone() };
    painter.text(pos2(rect.left() + 11.0, rect.bottom() - 34.0), Align2::LEFT_TOP, label, theme::bold(11.5), p.text);
    let (w, h) = app.ws.page_size(page);
    let mut meta = format!("{} × {} mm", (w / 72.0 * 25.4).round(), (h / 72.0 * 25.4).round());
    if page.rotation != 0 {
        meta.push_str(&format!(" · {}°", page.rotation));
    }
    if !page.overlays.is_empty() {
        meta.push_str(&format!(" · {} mark{}", page.overlays.len(), if page.overlays.len() == 1 { "" } else { "s" }));
    }
    painter.text(pos2(rect.left() + 11.0, rect.bottom() - 18.0), Align2::LEFT_TOP, meta, egui::FontId::proportional(10.0), p.weak);
    let check = pos2(rect.right() - 17.0, rect.bottom() - 20.0);
    let mark = anim::toggle(painter.ctx(), egui::Id::unique(("page-check", page.id)), selected);
    if mark > 0.0 {
        painter.circle_filled(check, 8.5 * mark, p.accent);
        icons::paint(painter, Rect::from_center_size(check, Vec2::splat(11.0 * mark)), Icon::Check, p.on_accent);
    } else if hover > 0.0 {
        painter.circle_stroke(check, 8.0, Stroke::new(1.0, p.btn_border.gamma_multiply(hover)));
    }
}

/// Text and cover blocks added in the workspace.
fn paint_overlays(app: &App, painter: &egui::Painter, image_rect: Rect, page: &crate::workspace::Page) {
    for overlay in &page.overlays {
        match overlay {
            PageOverlay::Rect { x, y, w, h, color } => {
                let r = Rect::from_min_size(
                    image_rect.min + vec2(x / 100.0 * image_rect.width(), y / 100.0 * image_rect.height()),
                    vec2(w / 100.0 * image_rect.width(), h / 100.0 * image_rect.height()),
                );
                painter.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(color[0], color[1], color[2]));
            }
            PageOverlay::Text { text, x, y, size, color } => {
                let scale = image_rect.width() / app.ws.page_size(page).0.max(1.0);
                painter.text(
                    image_rect.min + vec2(x / 100.0 * image_rect.width(), y / 100.0 * image_rect.height()),
                    Align2::LEFT_TOP,
                    text.lines().next().unwrap_or(""),
                    egui::FontId::proportional((size * scale).max(4.0)),
                    Color32::from_rgb(color[0], color[1], color[2]),
                );
            }
        }
    }
}

fn page_grid(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let ctx = ui.ctx().clone();
    let filtered = app.ws.filtered_ids();
    let searching = !app.ws.search.trim().is_empty();
    if filtered.is_empty() {
        widgets::empty_state(ui, Icon::Search, "No pages match your search", "Try a page number or part of a file name.");
        return;
    }
    let total = app.ws.pages.len();
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let released = ctx.input(|i| i.pointer.any_released());
    let (now, dt) = (ctx.input(|i| i.time), anim::dt(&ctx));
    let view = ui.max_rect();
    let mut action: Option<GridAction> = None;
    if app.cards.len() > total {
        let open: std::collections::HashSet<u64> = app.ws.pages.iter().map(|pg| pg.id).collect();
        app.cards.retain(|id, _| open.contains(id));
    }
    theme::bar_in_margin(ui, -4.0);
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let gap = 16.0;
        let avail = ui.available_width() - gap * 2.0;
        let columns = ((avail + gap) / (CARD_W + gap)).floor().max(1.0) as usize;
        app.grid_columns = columns;
        // The "add pages" tile takes one more slot.
        let rows = (filtered.len() + usize::from(!searching)).div_ceil(columns);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * (CARD_H + gap) + gap), Sense::hover());
        // Positions are kept relative to the grid, so scrolling never counts as movement.
        let slot = |n: usize| pos2(gap + (n % columns) as f32 * (CARD_W + gap), gap + (n / columns) as f32 * (CARD_H + gap));
        let on_screen = |at: egui::Pos2| Rect::from_min_size(area.min + at.to_vec2(), vec2(CARD_W, CARD_H));

        // While pages are being dragged the others close ranks and leave one gap where the pages will land.
        let held: Vec<u64> = app.drag.as_ref().map(|d| d.ids.clone()).unwrap_or_default();
        let resting: Vec<u64> = filtered.iter().copied().filter(|id| !held.contains(id)).collect();
        let mut opening = None;
        if let (Some(drag), Some(pointer)) = (app.drag.as_mut(), pointer) {
            let middle = pointer - drag.grab + vec2(CARD_W, CARD_H) / 2.0 - area.min.to_vec2();
            let column = (((middle.x - gap / 2.0) / (CARD_W + gap)).floor().max(0.0) as usize).min(columns - 1);
            let row = ((middle.y - gap / 2.0) / (CARD_H + gap)).floor().max(0.0) as usize;
            let k = (row * columns + column).min(resting.len());
            opening = Some(k);
            drag.insert_at = Some(resting.get(k).and_then(|id| app.ws.index_of(*id)).unwrap_or(total));
        }
        let mut moving = false;
        if let Some(k) = opening {
            let mut at = app.drag.as_ref().and_then(|d| d.gap).unwrap_or(slot(k));
            moving |= anim::follow(&mut at, slot(k), dt, 22.0);
            if let Some(drag) = app.drag.as_mut() {
                drag.gap = Some(at);
            }
            let rect = on_screen(at).shrink(2.0);
            ui.painter().rect_filled(rect, CornerRadius::same(11), p.accent_soft.gamma_multiply(0.75));
            widgets::dashed_rect(ui, rect, p.accent_text.gamma_multiply(0.8));
        }

        // Every card glides to its slot; cards still on their way are painted above the others.
        let mut order: Vec<(u64, bool)> = Vec::new();
        for (n, id) in resting.iter().enumerate() {
            let target = slot(n + usize::from(opening.is_some_and(|k| n >= k)));
            let card = app.cards.entry(*id).or_insert_with(|| super::app::CardMotion { at: target + vec2(0.0, 14.0), born: now + n.min(14) as f64 * 0.028, turn: 0.0, rotation: None });
            let travelling = anim::follow(&mut card.at, target, dt, 15.0);
            moving |= travelling;
            order.push((*id, travelling && card.at.distance(target) > 24.0));
        }
        order.sort_by_key(|(_, above)| *above);

        for (id, _) in order {
            let Some(index) = app.ws.index_of(id) else { continue };
            let page = app.ws.pages[index].clone();
            let rect = on_screen(app.cards[&id].at);
            if app.scroll_to_page == Some(id) {
                ui.scroll_to_rect(rect, None);
                app.scroll_to_page = None;
            }
            if !ui.is_rect_visible(rect) {
                if let Some(card) = app.cards.get_mut(&id) {
                    (card.turn, card.rotation) = (0.0, Some(page.rotation));
                }
                continue;
            }
            let (turn, fresh) = card_turn(app, id, page.rotation, dt);
            let shown = if anim::enabled() { anim::ease_out(((now - app.cards[&id].born) / 0.26) as f32) } else { 1.0 };
            moving |= shown < 1.0 || fresh;
            let base = egui::Id::unique(("page-card", page.id));
            let response = ui.interact(rect, base, Sense::click_and_drag());
            let selected = app.ws.selected.contains(&page.id);
            let active = app.ws.active == Some(page.id);
            let hovered = app.drag.is_none() && ui.rect_contains_pointer(rect);
            let hover = anim::toggle(&ctx, base.with("hover"), hovered);
            let lift = anim::toggle(&ctx, base.with("lift"), false);
            let rect = rect.translate(vec2(0.0, -2.0 * hover));
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(shown);
            // While dragging, the numbers already show the order the pages would have.
            let number = match opening {
                Some(k) => resting.iter().position(|other| *other == id).map(|n| if n >= k { n + held.len() } else { n }).unwrap_or(index),
                None => index,
            };
            paint_card(app, &painter, rect, &page, number, selected, active, hover, lift, turn);

            if (hovered || active) && app.drag.is_none() {
                let button = |i: f32| Rect::from_min_size(pos2(rect.right() - 9.0 - (4.0 - i) * 24.0, rect.top() + 6.0), Vec2::splat(23.0));
                if card_button(ui, base.with("left"), button(0.0), Icon::ChevronLeft, "Move earlier", index > 0 && !searching) {
                    action = Some(GridAction::MoveTo(page.id, index.saturating_sub(1)));
                }
                if card_button(ui, base.with("right"), button(1.0), Icon::ChevronRight, "Move later", index + 1 < total && !searching) {
                    action = Some(GridAction::MoveTo(page.id, index + 2));
                }
                if card_button(ui, base.with("rotate"), button(2.0), Icon::RotateCw, "Rotate right", true) {
                    action = Some(GridAction::Rotate(page.id, 90));
                }
                if card_button(ui, base.with("delete"), button(3.0), Icon::Trash, "Delete page", true) {
                    action = Some(GridAction::Delete(page.id));
                }
            }
            if hovered {
                let corner = pos2(rect.right() - 9.0, rect.bottom() - 46.0);
                let full = Rect::from_min_size(corner - vec2(32.0, 32.0), Vec2::splat(27.0));
                ui.painter().rect(full, CornerRadius::same(8), p.surface, Stroke::new(1.0, p.accent_text.gamma_multiply(0.45)), StrokeKind::Inside);
                if card_button(ui, base.with("preview"), full.shrink(2.0), Icon::Maximize, "Open full-page viewer", true) {
                    action = Some(GridAction::Preview(page.id));
                }
            }

            if response.clicked() {
                let mods = ctx.input(|i| i.modifiers);
                action = Some(GridAction::Select(page.id, mods.command, mods.shift));
            }
            if response.double_clicked() {
                action = Some(GridAction::Preview(page.id));
            }
            if response.drag_started_by(egui::PointerButton::Primary) && !searching {
                // The grabbed page leads the stack, the other selected pages follow in document order.
                let mut ids = vec![page.id];
                if selected {
                    ids.extend(app.ws.pages.iter().map(|pg| pg.id).filter(|other| *other != page.id && app.ws.selected.contains(other)));
                }
                let press = ctx.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
                app.drag = Some(super::app::DragPages { ids, insert_at: None, grab: press - rect.min, gap: None });
            }
            response.context_menu(|ui| {
                widgets::menu_setup(ui, 280.0);
                if !selected {
                    action = Some(GridAction::Select(page.id, false, false));
                }
                if widgets::command(ui, Icon::Eye, "Preview page", "", true) {
                    action = Some(GridAction::Preview(page.id));
                }
                if widgets::command(ui, Icon::RotateCw, "Rotate right", "R", true) {
                    action = Some(GridAction::Rotate(page.id, 90));
                }
                if widgets::command(ui, Icon::RotateCcw, "Rotate left", "Shift+R", true) {
                    action = Some(GridAction::Rotate(page.id, -90));
                }
                if widgets::command(ui, Icon::Copy, "Duplicate", "Ctrl+D", true) {
                    action = Some(GridAction::Duplicate(page.id));
                }
                widgets::menu_line(ui);
                if widgets::command(ui, Icon::ChevronLeft, "Move to start", "", true) {
                    action = Some(GridAction::MoveTo(page.id, 0));
                }
                if widgets::command(ui, Icon::ChevronRight, "Move to end", "", true) {
                    action = Some(GridAction::MoveTo(page.id, usize::MAX));
                }
                if widgets::command(ui, Icon::Grid, "Select all pages", "Ctrl+A", true) {
                    action = Some(GridAction::SelectAll);
                }
                if widgets::command(ui, Icon::Download, "Export selected pages…", "Ctrl+Shift+S", true) {
                    action = Some(GridAction::ExportSelected);
                }
                if page.source_id().and_then(|s| app.ws.source(s)).is_some_and(|s| s.kind == SourceKind::Pdf) && widgets::command(ui, Icon::FilePen, "Open file in Edit PDF", "", true) {
                    action = Some(GridAction::Edit(page.id));
                }
                if !page.overlays.is_empty() && widgets::command(ui, Icon::Eraser, "Remove added text and blocks", "", true) {
                    action = Some(GridAction::ClearOverlays(page.id));
                }
                widgets::menu_line(ui);
                if widgets::command(ui, Icon::Trash, "Delete", "Del", true) {
                    action = Some(GridAction::Delete(page.id));
                }
            });
        }

        // Trailing tile to add more files.
        if !searching {
            let mut at = app.add_tile.unwrap_or(slot(filtered.len()));
            moving |= anim::follow(&mut at, slot(filtered.len()), dt, 15.0);
            app.add_tile = Some(at);
            let rect = on_screen(at);
            let response = ui.interact(rect, egui::Id::unique("add-pages"), Sense::click());
            let t = anim::toggle(&ctx, response.id, response.hovered());
            ui.painter().rect_filled(rect, CornerRadius::same(11), theme::mix(p.surface, p.accent_soft, t).gamma_multiply(0.7 + 0.3 * t));
            widgets::dashed_rect(ui, rect, theme::mix(p.btn_border, p.accent_text, t));
            let center = rect.center() - vec2(0.0, 18.0 + 2.0 * t);
            ui.painter().rect_filled(Rect::from_center_size(center, Vec2::splat(42.0 + 4.0 * t)), CornerRadius::same(13), p.accent_soft);
            icons::paint(ui.painter(), Rect::from_center_size(center, Vec2::splat(20.0)), Icon::Plus, p.accent_text);
            ui.painter().text(rect.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, "Add pages", theme::bold(12.5), p.text);
            ui.painter().text(rect.center() + vec2(0.0, 41.0), Align2::CENTER_CENTER, "PDF, images or Word", egui::FontId::proportional(11.0), p.weak);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                action = Some(GridAction::AddFiles);
            }
        }

        // The dragged pages float above everything as a stack that trails the pointer.
        if let (Some(drag), Some(pointer)) = (&app.drag, pointer) {
            let lead = (pointer - drag.grab - area.min.to_vec2()).to_vec2().to_pos2();
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("page-drag")));
            for (n, id) in held.iter().enumerate().rev() {
                let Some(index) = app.ws.index_of(*id) else { continue };
                let page = app.ws.pages[index].clone();
                let target = lead + Vec2::splat(n.min(2) as f32 * 8.0);
                let Some(card) = app.cards.get_mut(id) else { continue };
                if n == 0 {
                    card.at = target;
                } else {
                    anim::follow(&mut card.at, target, dt, 20.0 - n.min(8) as f32);
                }
                // Deeper pages disappear into the stack once they have arrived.
                if n > 2 && card.at.distance(target) < 6.0 {
                    continue;
                }
                let rect = on_screen(card.at);
                let lift = anim::toggle(&ctx, egui::Id::unique(("page-card", *id)).with("lift"), true);
                let selected = app.ws.selected.contains(id);
                let ahead = held.iter().filter(|other| app.ws.index_of(**other).is_some_and(|i| i < index)).count();
                let number = opening.map(|k| k + ahead).unwrap_or(index);
                paint_card(app, &painter, rect.expand(3.0 * lift), &page, number, selected, n == 0, 0.0, if n == 0 { lift } else { lift * 0.4 }, 0.0);
            }
            if held.len() > 1 {
                let corner = on_screen(lead).right_top() + vec2(-4.0, 4.0);
                let text = painter.layout_no_wrap(held.len().to_string(), theme::heavy(13.0), p.on_accent);
                let pill = Rect::from_center_size(corner, vec2((text.size().x + 16.0).max(28.0), 28.0));
                painter.rect(pill, CornerRadius::same(14), p.accent, Stroke::new(2.0, p.surface), StrokeKind::Outside);
                painter.galley(pill.center() - text.size() / 2.0, text, p.on_accent);
            }
            // Scroll when dragging near the top or bottom edge, faster the closer the pointer gets.
            let edge = 72.0;
            let push = ((view.top() + edge - pointer.y) / edge).clamp(0.0, 1.0) - ((pointer.y - view.bottom() + edge) / edge).clamp(0.0, 1.0);
            if push != 0.0 {
                ui.scroll_with_delta_animation(vec2(0.0, push * 1100.0 * dt), egui::style::ScrollAnimation::none());
            }
            moving = true;
        }
        if moving {
            ctx.request_repaint();
        }
    });
    if app.drag.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.drag = None;
    }
    if released {
        if let Some(drag) = app.drag.take() {
            if let Some(at) = drag.insert_at {
                app.ws.move_pages(&drag.ids, at);
            }
        }
    }
    if app.drag.is_some() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    match action {
        Some(GridAction::Select(id, ctrl, shift)) => app.ws.select_click(id, ctrl, shift),
        Some(GridAction::SelectAll) => app.ws.select_all(),
        Some(GridAction::AddFiles) => app.pick_files(&ctx, PickKind::Any),
        Some(GridAction::Preview(id)) => {
            app.ws.select_click(id, false, false);
            app.modal = Some(Modal::Preview(modals::PreviewState { page_id: id, zoom: 1.0, texture: None }));
        }
        Some(GridAction::Rotate(id, deg)) => {
            if !app.ws.selected.contains(&id) {
                app.ws.select_click(id, false, false);
            }
            app.ws.rotate_selected(deg);
        }
        Some(GridAction::Duplicate(id)) => {
            if !app.ws.selected.contains(&id) {
                app.ws.select_click(id, false, false);
            }
            app.ws.duplicate_selected();
        }
        Some(GridAction::MoveTo(id, at)) => {
            let at = at.min(app.ws.pages.len());
            app.ws.move_pages(&[id], at);
        }
        Some(GridAction::ExportSelected) => app.modal = Some(Modal::Export(modals::ExportState::new(&app.export, true))),
        Some(GridAction::Edit(id)) => {
            if let Some(source) = app.ws.pages.iter().find(|p| p.id == id).and_then(|p| p.source_id()).and_then(|s| app.ws.source(s)).cloned() {
                app.open_in_editor(&ctx, source.name, source.path, source.bytes, source.password);
            }
        }
        Some(GridAction::ClearOverlays(id)) => {
            app.ws.checkpoint();
            if let Some(page) = app.ws.pages.iter_mut().find(|p| p.id == id) {
                page.overlays.clear();
            }
        }
        Some(GridAction::Delete(id)) => {
            if !app.ws.selected.contains(&id) {
                app.ws.select_click(id, false, false);
            }
            app.request_delete();
        }
        None => {}
    }
}

enum GridAction {
    Select(u64, bool, bool),
    Preview(u64),
    Rotate(u64, i32),
    Duplicate(u64),
    MoveTo(u64, usize),
    ExportSelected,
    Edit(u64),
    ClearOverlays(u64),
    Delete(u64),
    SelectAll,
    AddFiles,
}

// -------------------------------------------------------------------------------------------------------
// Convert

/// Large conversion card: an art panel beside the description and its call to action.
fn conversion_card(ui: &mut Ui, tool: Tool, tag: &str, action: &str, width: f32) -> bool {
    let p = pal();
    let (icon, title, description) = tool.info();
    let (tone, ink) = tool.tone();
    let art_w = 104.0;
    let text_w = width - art_w - 36.0;
    let desc = ui.painter().layout(description.to_string(), egui::FontId::proportional(12.0), p.weak, text_w);
    let height = (desc.size().y + 100.0).max(140.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hovered = response.hovered();
    let t = ui.ctx().animate_bool_responsive(response.id, hovered);
    let rect = rect.translate(vec2(0.0, -2.0 * t));
    if t > 0.0 {
        let shadow = egui::Shadow { offset: [0, 9], blur: 24, spread: 0, color: p.accent.gamma_multiply(0.15 * t) };
        ui.painter().add(shadow.as_shape(rect, CornerRadius::same(15)));
    }
    ui.painter().rect(rect, CornerRadius::same(15), p.surface, Stroke::new(1.0, theme::mix(p.border, p.accent_text, 0.45 * t)), StrokeKind::Inside);
    let art = Rect::from_min_max(rect.min + vec2(1.0, 1.0), pos2(rect.left() + art_w, rect.bottom() - 1.0));
    ui.painter().rect_filled(art, CornerRadius { nw: 14, sw: 14, ne: 0, se: 0 }, tone);
    ui.painter().circle_filled(art.center(), 34.0, ink.gamma_multiply(0.10));
    icons::paint(ui.painter(), Rect::from_center_size(art.center(), Vec2::splat(38.0 + 3.0 * t)), icon, ink);
    let x = art.right() + 18.0;
    ui.painter().text(pos2(x, rect.top() + 18.0), Align2::LEFT_CENTER, tag, theme::bold(10.5), ink);
    ui.painter().text(pos2(x, rect.top() + 40.0), Align2::LEFT_CENTER, title, theme::heavy(15.5), p.text);
    ui.painter().galley(pos2(x, rect.top() + 56.0), desc, p.weak);
    let link = ui.painter().layout_no_wrap(action.to_string(), theme::bold(12.0), p.accent_text);
    let at = pos2(x, rect.bottom() - 28.0);
    let link_w = link.size().x;
    ui.painter().galley(at, link, p.accent_text);
    icons::paint(ui.painter(), Rect::from_min_size(at + vec2(link_w + 7.0 + 3.0 * t, 1.0), Vec2::splat(14.0)), Icon::ArrowRight, p.accent_text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn convert(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    scroll_page(ui, |ui| {
        page_header(ui, "Conversion studio", "Make your files work harder.", "Convert your current workspace or open a file to get started. Conversion runs locally on your device.", |ui| {
            if widgets::secondary(ui, Icon::FolderOpen, "Add files").clicked() {
                app.pick_files(&ctx, PickKind::Any);
            }
        });
        let cards = [
            (Tool::PdfToWord, "Adaptive Word conversion", "Convert to .docx"),
            (Tool::PdfToImages, "High-resolution export", "Export images"),
            (Tool::Compress, "Smaller files", "Compress a PDF"),
            (Tool::Split, "Separate documents", "Split a PDF"),
            (Tool::WordToPdf, "From Microsoft Word", "Create a PDF"),
            (Tool::ImagesToPdf, "Photos and scans", "Add images"),
            (Tool::FormatConverter, "Image formats", "Convert images"),
            (Tool::ImageToText, "Text recognition", "Extract text"),
            (Tool::PhotoEditing, "Dedicated tab", "Open the editor"),
        ];
        let gap = 14.0;
        let columns = match ui.available_width() {
            w if w >= 1060.0 => 3,
            w if w >= 700.0 => 2,
            _ => 1,
        };
        let (top, avail) = (ui.cursor().min, ui.available_width());
        let width = (ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32;
        for row in cards.chunks(columns) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (tool, tag, action) in row {
                    if conversion_card(ui, *tool, tag, action, width) {
                        start_tool(app, &ctx, *tool);
                    }
                }
            });
            ui.add_space((gap - ui.spacing().item_spacing.y).max(0.0));
        }
        tour::mark(ui, "conversions", Rect::from_min_max(top, pos2(top.x + avail, ui.cursor().top() - gap)));
        let ocr = crate::ocr::available();
        let gs = crate::pdf::compress::ghostscript_path().is_some();
        let lo = crate::pdf::word_import::libreoffice_path().is_some();
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_label(ui, "Optional helpers detected on this computer");
            helper_row(ui, ocr, "Text recognition (OCR)", "Windows built-in recognizer, or Tesseract when installed.");
            helper_row(ui, gs, "Ghostscript", "An extra compression engine; PDF Studio's built-in optimizer works without it.");
            helper_row(ui, lo || cfg!(windows), "Microsoft Word / LibreOffice", "Highest-fidelity Word to PDF. Without them the built-in renderer is used.");
        });
    });
}

fn helper_row(ui: &mut Ui, ok: bool, name: &str, hint: &str) {
    let p = pal();
    ui.horizontal(|ui| {
        icons::icon(ui, if ok { Icon::Check } else { Icon::Info }, 16.0, if ok { p.success } else { p.weak });
        ui.label(RichText::new(name).font(theme::bold(12.5)));
        widgets::small(ui, if ok { format!("Available · {hint}") } else { format!("Not found · {hint}") });
    });
}

// -------------------------------------------------------------------------------------------------------
// Recent sources

/// Columns of a file list. The name takes whatever the others leave.
const LIST_COLUMNS: [f32; 4] = [132.0, 84.0, 64.0, 104.0];

/// One line of a file list: name, four fixed columns, then buttons on the right.
fn list_row(ui: &mut Ui, head: bool, name: (&str, Color32), cells: [&str; 4], buttons: impl FnOnce(&mut Ui)) -> egui::Response {
    const PAD: f32 = 10.0;
    const BUTTONS: f32 = 76.0;
    let p = pal();
    let height = if head { 26.0 } else { 40.0 };
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !head {
        ui.painter().hline(row.x_range(), row.top(), Stroke::new(1.0, p.border));
        if ui.rect_contains_pointer(row) {
            ui.painter().rect_filled(row.shrink2(vec2(0.0, 2.0)), CornerRadius::same(8), p.surface2);
        }
    }
    let scale = ui.text_style_height(&egui::TextStyle::Body) / 18.0;
    let columns = LIST_COLUMNS.map(|w| w * scale.max(1.0));
    let mut x = row.right() - PAD - BUTTONS;
    let put = |left: f32, right: f32, text: &str, font: egui::FontId, color: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - left - 12.0).max(10.0));
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(pos2(left, row.center().y - galley.size().y / 2.0), galley, color);
    };
    for (text, width) in cells.iter().zip(columns).rev() {
        put(x - width, x, text, if head { theme::bold(12.0) } else { egui::FontId::proportional(12.5) }, if head { p.weak } else { p.soft });
        x -= width;
    }
    put(row.left() + PAD, x, name.0, theme::bold(if head { 12.0 } else { 13.0 }), name.1);
    let area = Rect::from_min_max(pos2(row.right() - PAD - BUTTONS, row.top()), pos2(row.right() - PAD, row.bottom()));
    // A child of its own, so the row keeps the height it was given.
    buttons(&mut ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::right_to_left(egui::Align::Center))));
    response
}

pub fn history(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let ctx = ui.ctx().clone();
    let local = |at: i64, format: &str| chrono::DateTime::from_timestamp_millis(at).map(|d| d.with_timezone(&chrono::Local).format(format).to_string()).unwrap_or_default();
    scroll_page(ui, |ui| {
        page_header(ui, "Your local session", "Recent sources", "Files loaded in this session and documents PDF Studio saved for you.", |ui| {
            if widgets::secondary(ui, Icon::FolderOpen, "Add files").clicked() {
                app.pick_files(&ctx, PickKind::Any);
            }
        });
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::section_label(ui, "Loaded in this session");
            if app.ws.sources.is_empty() {
                widgets::weak(ui, "Nothing is loaded yet. Open documents to see them here.");
                return;
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            list_row(ui, true, ("Name", p.weak), ["Type", "Size", "Pages", "Added"], |_| {});
            let mut remove = None;
            for source in app.ws.sources.clone() {
                let cells = [source.type_label().to_string(), crate::util::format_bytes(source.size_bytes()), source.page_count.to_string(), local(source.added_at, "%H:%M")];
                ui.push_id(source.id, |ui| {
                    list_row(ui, false, (&source.name, p.text), cells.each_ref().map(|c| c.as_str()), |ui| {
                        if widgets::icon_button(ui, Icon::Trash, "Remove from the workspace", true).clicked() {
                            remove = Some(source.id);
                        }
                        if widgets::icon_button(ui, Icon::Eye, "Show its pages", true).clicked() {
                            if let Some(first) = app.ws.pages.iter().find(|pg| pg.source_id() == Some(source.id)).map(|pg| pg.id) {
                                app.ws.select_click(first, false, false);
                            }
                            app.set_mode(Mode::Workspace);
                        }
                    });
                });
            }
            if let Some(id) = remove {
                app.ws.remove_source(id);
            }
        });
        ui.add_space(12.0);
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::section_label(ui, "Saved by PDF Studio");
                widgets::right_row(ui, |ui| {
                    if !app.history.entries.is_empty() && widgets::button_ex(ui, Some(Icon::Trash), "Clear list", Kind::Secondary, true).clicked() {
                        app.history.clear();
                    }
                });
            });
            if app.history.entries.is_empty() {
                widgets::weak(ui, "Exports, conversions and compressed files will be listed here.");
                return;
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            list_row(ui, true, ("Name", p.weak), ["Made with", "Size", "", "Saved"], |_| {});
            for (i, entry) in app.history.entries.iter().take(40).enumerate() {
                let path = std::path::PathBuf::from(&entry.path);
                let exists = path.exists();
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let (size, when) = (crate::util::format_bytes(entry.size), local(entry.at, "%b %d, %H:%M"));
                ui.push_id(i, |ui| {
                    list_row(ui, false, (&name, if exists { p.text } else { p.weak }), [&entry.action, &size, "", &when], |ui| {
                        let missing = "This file was moved or deleted";
                        if widgets::icon_button(ui, Icon::FolderOpen, if exists { "Show in folder" } else { missing }, exists).clicked() {
                            crate::util::reveal(&path);
                        }
                        if widgets::icon_button(ui, Icon::Eye, if exists { "Open" } else { missing }, exists).clicked() {
                            crate::util::open_path(&path);
                        }
                    })
                    .on_hover_text(&entry.path);
                });
            }
        });
    });
}

// -------------------------------------------------------------------------------------------------------
// Settings

pub fn settings(app: &mut App, ui: &mut Ui) {
    page_header(ui, "Preferences", "Settings", "Personalize PDF Studio. Changes are saved automatically on this computer.", |_| {});
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(200.0);
            for (tab, icon, label) in [
                (SettingsTab::Appearance, Icon::Palette, "Appearance"),
                (SettingsTab::Workspace, Icon::Layers, "Workspace"),
                (SettingsTab::Export, Icon::Download, "Export"),
                (SettingsTab::Privacy, Icon::Shield, "Privacy"),
                (SettingsTab::Updates, Icon::Refresh, "Updates"),
            ] {
                let active = app.settings_tab == tab;
                let p = pal();
                let (rect, response) = ui.allocate_exact_size(vec2(200.0, 36.0), Sense::click());
                let t = anim::toggle(ui.ctx(), response.id, response.hovered());
                let on = anim::toggle(ui.ctx(), response.id.with("on"), active);
                ui.painter().rect_filled(rect, CornerRadius::same(9), anim::blend(p.surface2.gamma_multiply(t), p.accent_soft, on));
                let color = theme::mix(theme::mix(p.soft, p.text, t), p.accent_text, on);
                icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(16.0)), icon, color);
                ui.painter().text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, label, theme::bold(13.0), color);
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.clicked() {
                    app.settings_tab = tab;
                }
            }
            ui.add_space(10.0);
            if widgets::button_wide(ui, Some(Icon::Undo), "Restore defaults", Kind::Secondary, true, 200.0).clicked() {
                let keep_guide = app.prefs.hide_guide;
                app.prefs = crate::prefs::Prefs::default();
                app.prefs.hide_guide = keep_guide;
                app.save_prefs();
                app.settings_tab = SettingsTab::Appearance;
                app.notify("Settings restored to their defaults.", ToastKind::Success);
            }
        });
        ui.add_space(16.0);
        theme::bar_in_margin(ui, 10.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Ends where the content of the other pages does.
            ui.set_max_width(ui.available_width() - 12.0);
            ui.vertical(|ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(ui.available_width().min(760.0));
                    let before = app.prefs.clone();
                    match app.settings_tab {
                        SettingsTab::Appearance => appearance_tab(app, ui),
                        SettingsTab::Workspace => workspace_tab(app, ui),
                        SettingsTab::Export => export_tab(app, ui),
                        SettingsTab::Privacy => privacy_tab(app, ui),
                        SettingsTab::Updates => updates_tab(app, ui),
                    }
                    if serde_json::to_string(&before).ok() != serde_json::to_string(&app.prefs).ok() {
                        app.save_prefs();
                    }
                })
            });
        });
    });
}

/// Choices as equal tiles in as many columns as fit. `paint` draws the inside of one. Returns the one that was clicked.
fn tiles(ui: &mut Ui, count: usize, least: f32, height: f32, selected: Option<usize>, mut paint: impl FnMut(&Ui, usize, Rect)) -> Option<usize> {
    const GAP: f32 = 8.0;
    let p = pal();
    let width = ui.available_width();
    let columns = (((width + GAP) / (least + GAP)).floor() as usize).clamp(1, count);
    let tile = vec2((width - GAP * (columns - 1) as f32) / columns as f32, height);
    let rows = count.div_ceil(columns);
    let (area, whole) = ui.allocate_exact_size(vec2(width, rows as f32 * (height + GAP) - GAP), Sense::hover());
    let mut clicked = None;
    for i in 0..count {
        let at = area.min + vec2((i % columns) as f32 * (tile.x + GAP), (i / columns) as f32 * (height + GAP));
        let rect = Rect::from_min_size(at, tile);
        let response = ui.interact(rect, whole.id.with(i), Sense::click());
        let t = anim::toggle(ui.ctx(), response.id, response.hovered() || response.has_focus());
        let on = anim::toggle(ui.ctx(), response.id.with("on"), selected == Some(i));
        ui.painter().rect(
            rect,
            CornerRadius::same(9),
            theme::mix(theme::mix(p.btn, p.btn_hover, t), p.accent_soft, on),
            Stroke::new(1.0 + 0.5 * on, theme::mix(theme::mix(p.btn_border, p.accent_text, 0.45 * t), p.accent_text, on)),
            StrokeKind::Inside,
        );
        paint(ui, i, rect);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Picker for an own colour, and the colours that were kept for later.
fn own_color(ui: &mut Ui, id: &str, color: &mut [u8; 3], kept: &mut Vec<[u8; 3]>) {
    let p = pal();
    ui.add_space(4.0);
    ui.push_id(id, |ui| {
        widgets::subtle_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::color_edit(ui, color);
                widgets::hex_input(ui, color);
                let new = !kept.contains(color) && kept.len() < crate::prefs::MAX_COLORS;
                if widgets::button_ex(ui, Some(Icon::Plus), "Keep this colour", Kind::Secondary, new).clicked() {
                    kept.push(*color);
                }
            });
            if kept.is_empty() {
                widgets::small(ui, "Pick any colour or type its code. Text and icons on it stay readable automatically.");
                return;
            }
            ui.add_space(2.0);
            widgets::small(ui, "My colours (right-click removes one)");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let mut remove = None;
                for (i, saved) in kept.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
                    ui.painter().circle(rect.center(), 10.0 + t, theme::rgb(*saved), Stroke::new(1.0, p.btn_border));
                    if saved == color {
                        ui.painter().circle_stroke(rect.center(), 13.0, Stroke::new(1.5, p.accent_text));
                    }
                    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("#{:02X}{:02X}{:02X}", saved[0], saved[1], saved[2]));
                    if response.clicked() {
                        *color = *saved;
                    }
                    response.context_menu(|ui| {
                        widgets::menu_setup(ui, 130.0);
                        if widgets::command(ui, Icon::Trash, "Remove", "", true) {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    kept.remove(i);
                }
            });
        });
    });
}

fn appearance_tab(app: &mut App, ui: &mut Ui) {
    let p = pal();
    widgets::title(ui, "Appearance", 17.0);
    widgets::weak(ui, "Theme, colours, text size and motion.");
    ui.add_space(10.0);
    widgets::field(ui, "Theme", |ui| widgets::segmented(ui, &mut app.prefs.theme, &[(ThemeMode::System, "System"), (ThemeMode::Light, "Light"), (ThemeMode::Dark, "Dark")]));
    ui.add_space(10.0);
    widgets::field(ui, "Accent colour", |ui| {
        let accents: Vec<Accent> = Accent::ALL.into_iter().chain([Accent::Custom]).collect();
        let selected = accents.iter().position(|a| *a == app.prefs.accent);
        let clicked = tiles(ui, accents.len(), 132.0, 36.0, selected, |ui, i, rect| {
            let accent = accents[i];
            let color = if accent == Accent::Custom { app.prefs.custom_accent } else { accent.rgb() };
            let dot = pos2(rect.left() + 20.0, rect.center().y);
            ui.painter().circle(dot, 9.0, theme::rgb(color), Stroke::new(1.0, p.btn_border));
            if selected == Some(i) {
                icons::paint(ui.painter(), Rect::from_center_size(dot, Vec2::splat(11.0)), Icon::Check, theme::ink_on(theme::rgb(color)));
            }
            let name = widgets::elided(ui, accent.label(), theme::bold(12.0), p.text, rect.right() - dot.x - 24.0);
            ui.painter().galley(pos2(dot.x + 16.0, rect.center().y - name.size().y / 2.0), name, p.text);
        });
        if let Some(i) = clicked {
            app.prefs.accent = accents[i];
        }
        if app.prefs.accent == Accent::Custom {
            let mut color = app.prefs.custom_accent;
            own_color(ui, "accent", &mut color, &mut app.prefs.my_colors);
            app.prefs.custom_accent = color;
        }
    });
    ui.add_space(14.0);
    widgets::field(ui, "Colour theme", |ui| {
        widgets::small(ui, "Tints windows, panels and cards. Works with the light and the dark theme.");
        let tones: Vec<Tone> = Tone::ALL.into_iter().chain([Tone::Custom]).collect();
        let selected = tones.iter().position(|t| *t == app.prefs.tone);
        let clicked = tiles(ui, tones.len(), 124.0, 92.0, selected, |ui, i, rect| {
            // A small window in the colours of this theme.
            let look = theme::palette(&crate::prefs::Prefs { tone: tones[i], ..app.prefs.clone() }, app.dark);
            let window = Rect::from_min_max(rect.min + vec2(6.0, 6.0), pos2(rect.right() - 6.0, rect.bottom() - 28.0));
            let painter = ui.painter();
            painter.rect(window, CornerRadius::same(6), look.bg, Stroke::new(1.0, look.btn_border), StrokeKind::Inside);
            let side = Rect::from_min_size(window.min + vec2(1.0, 1.0), vec2(26.0, window.height() - 2.0));
            painter.rect_filled(side, CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 }, look.panel);
            painter.vline(side.right(), side.y_range(), Stroke::new(1.0, look.border));
            for (n, ink) in [look.accent, look.surface2, look.surface2].into_iter().enumerate() {
                painter.rect_filled(Rect::from_min_size(side.min + vec2(5.0, 8.0 + 11.0 * n as f32), vec2(16.0, 5.0)), CornerRadius::same(2), ink);
            }
            let card = Rect::from_min_max(pos2(side.right() + 8.0, window.top() + 9.0), window.max - vec2(8.0, 9.0));
            painter.rect(card, CornerRadius::same(4), look.surface, Stroke::new(1.0, look.border), StrokeKind::Inside);
            painter.rect_filled(Rect::from_min_size(card.min + vec2(6.0, 7.0), vec2(card.width() * 0.55, 4.0)), CornerRadius::same(2), look.text.gamma_multiply(0.75));
            painter.rect_filled(Rect::from_min_size(card.min + vec2(6.0, 15.0), vec2(card.width() * 0.75, 3.0)), CornerRadius::same(1), look.weak.gamma_multiply(0.6));
            painter.rect_filled(Rect::from_min_size(pos2(card.left() + 6.0, card.bottom() - 11.0), vec2(20.0, 6.0)), CornerRadius::same(2), look.accent);
            let name = widgets::elided(ui, tones[i].label(), theme::bold(12.0), if selected == Some(i) { p.accent_text } else { p.text }, rect.width() - 16.0);
            ui.painter().galley(pos2(rect.center().x - name.size().x / 2.0, rect.bottom() - 14.0 - name.size().y / 2.0), name, p.text);
        });
        if let Some(i) = clicked {
            app.prefs.tone = tones[i];
        }
        if app.prefs.tone == Tone::Custom {
            let mut color = app.prefs.custom_tone;
            own_color(ui, "tone", &mut color, &mut app.prefs.my_colors);
            app.prefs.custom_tone = color;
        }
    });
    ui.add_space(14.0);
    widgets::field(ui, "Text size", |ui| {
        widgets::segmented(
            ui,
            &mut app.prefs.font_scale,
            &[(FontScale::Standard, FontScale::Standard.label()), (FontScale::Large, FontScale::Large.label()), (FontScale::XLarge, FontScale::XLarge.label())],
        )
    });
    ui.add_space(10.0);
    widgets::field(ui, "Density", |ui| widgets::segmented(ui, &mut app.prefs.density, &[(Density::Comfortable, "Comfortable"), (Density::Compact, "Compact")]));
    ui.add_space(12.0);
    widgets::toggle_row(ui, &mut app.prefs.high_contrast, "High contrast", "Stronger borders and text for easier reading.");
    widgets::toggle_row(ui, &mut app.prefs.reduce_motion, "Reduce motion", "Turns off interface animations.");
    widgets::toggle_row(ui, &mut app.prefs.show_splash, "Show the startup splash", "Turn this off to go straight to the workspace.");
}

fn workspace_tab(app: &mut App, ui: &mut Ui) {
    widgets::title(ui, "Workspace", 17.0);
    widgets::weak(ui, "How the page workspace and editors behave.");
    ui.add_space(10.0);
    widgets::toggle_row(ui, &mut app.prefs.confirm_delete, "Confirm before deleting pages", "Ask before removing pages from the workspace (you can always undo).");
    let mut show_guide = !app.prefs.hide_guide;
    if widgets::toggle_row(ui, &mut show_guide, "Show the quick tour at startup", "The tour points at the main buttons and panels.").changed() {
        app.prefs.hide_guide = !show_guide;
    }
    widgets::toggle_row(ui, &mut app.prefs.editor_snap, "Snap while moving items in Edit PDF", "Align to page edges, centre and other items. Hold Alt to move freely.");
    widgets::toggle_row(ui, &mut app.prefs.editor_rulers, "Show rulers in Edit PDF", "Rulers in millimetres along the page.");
    widgets::toggle_row(ui, &mut app.prefs.open_after_export, "Show files when exports finish", "Open the folder that contains split pages and exported images.");
}

fn export_tab(app: &mut App, ui: &mut Ui) {
    widgets::title(ui, "Export", 17.0);
    widgets::weak(ui, "Defaults for PDF to images.");
    ui.add_space(10.0);
    widgets::field(ui, "Image format", |ui| {
        widgets::segmented(ui, &mut app.prefs.image_format, &[(crate::pdf::images::ImageFormatChoice::Png, "PNG"), (crate::pdf::images::ImageFormatChoice::Jpeg, "JPG")])
    });
    ui.add_space(8.0);
    widgets::field(ui, "JPG quality", |ui| widgets::quality(ui, &mut app.prefs.image_quality, 40..=100));
    ui.add_space(8.0);
    let options: Vec<(u32, String)> = crate::pdf::images::DPI_OPTIONS.iter().map(|(d, l, h)| (*d, format!("{l} · {d} DPI — {h}"))).collect();
    widgets::field(ui, "Resolution", |ui| widgets::select(ui, "dpi-default", &mut app.prefs.image_dpi, &options, 280.0));
    ui.add_space(8.0);
    widgets::field(ui, "OCR language", |ui| {
        let langs = crate::ocr::languages();
        if langs.is_empty() {
            widgets::small(ui, "No recognizer found. Add an OCR language in Windows settings or install Tesseract.");
        } else {
            let options: Vec<(String, String)> = langs.iter().map(|l| (l.clone(), crate::ocr::language_label(l))).collect();
            app.prefs.ocr_language = crate::ocr::preferred(&app.prefs.ocr_language);
            widgets::select(ui, "ocr-default", &mut app.prefs.ocr_language, &options, 280.0);
        }
    });
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(96.0, 18.0), Sense::hover());
        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, egui::FontId::proportional(12.0), pal().weak);
        ui.add(egui::Label::new(RichText::new(value).size(12.5)).wrap());
    });
}

fn privacy_tab(app: &mut App, ui: &mut Ui) {
    let p = pal();
    widgets::title(ui, "Privacy", 17.0);
    widgets::weak(ui, "Your documents are processed only on this computer.");
    ui.add_space(10.0);
    widgets::note(ui, Icon::Shield, "PDF Studio never uploads documents, images, page text or file names. Conversions, OCR, compression and editing all run locally.", p.success);
    ui.add_space(8.0);
    widgets::section_label(ui, "Usage reporting (Universal App Monitor)");
    widgets::weak(
        ui,
        "To keep the store fleet up to date, PDF Studio reports anonymous app sessions to the IT Monitor: app version, Windows, computer name, local IP address, session start and duration. Usage reporting is always on.",
    );
    ui.add_space(6.0);
    let snapshot = app.monitor.snapshot();
    info_row(ui, "Computer", &snapshot.hostname);
    info_row(ui, "Install ID", &snapshot.install_id);
    info_row(
        ui,
        "Monitor",
        match snapshot.online {
            Some(true) => "Reachable",
            Some(false) => "Offline — events are queued",
            None => "Not contacted yet",
        },
    );
    ui.add_space(6.0);
    if ui.link("Open the local data folder").clicked() {
        crate::util::open_path(&crate::paths::data_dir());
    }
}

fn updates_tab(app: &mut App, ui: &mut Ui) {
    let p = pal();
    widgets::title(ui, "Updates", 17.0);
    widgets::weak(ui, format!("Installed version {}. Updates come from the PDF Studio Monitor and are verified with SHA-256 before installing.", env!("CARGO_PKG_VERSION")));
    ui.add_space(10.0);
    let snapshot = app.monitor.snapshot();
    let (icon, color, text) = match &snapshot.update {
        UpdateStatus::Idle => (Icon::Info, p.weak, "Automatic update checks are on.".to_string()),
        UpdateStatus::Checking => (Icon::Refresh, p.accent_text, "Checking for updates…".to_string()),
        UpdateStatus::UpToDate(m) => (Icon::Check, p.success, m.clone()),
        UpdateStatus::Downloading { version, fraction } => (Icon::Download, p.accent_text, format!("Downloading PDF Studio {version}: {:.0}%", fraction * 100.0)),
        UpdateStatus::Ready { version, .. } => (Icon::Check, p.success, format!("PDF Studio {version} is downloaded and verified.")),
        UpdateStatus::Applying => (Icon::Refresh, p.accent_text, "Installing the update…".to_string()),
        UpdateStatus::Error(e) => (Icon::Alert, p.warning, e.clone()),
    };
    widgets::subtle_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icons::icon(ui, icon, 18.0, color);
            ui.add(egui::Label::new(RichText::new(text)).wrap());
        });
        if let UpdateStatus::Downloading { fraction, .. } = snapshot.update {
            ui.add_space(6.0);
            widgets::progress_bar(ui, fraction, ui.available_width());
        }
        if let Some(when) = snapshot.last_check {
            widgets::small(ui, format!("Last checked {}", when.format("%b %d, %H:%M")));
        }
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let checking = matches!(snapshot.update, UpdateStatus::Checking | UpdateStatus::Downloading { .. });
        if widgets::button_ex(ui, Some(Icon::Refresh), "Check for updates", Kind::Secondary, !checking).clicked() {
            app.monitor.send(Command::CheckUpdates);
        }
        if snapshot.ready.is_some() && widgets::primary(ui, Icon::Download, "Update now").clicked() {
            app.modal = Some(Modal::UpdateReady);
        }
    });
}
