//! Main views: Overview, Page workspace, Convert, Recent sources and Settings.

use egui::{Align2, Color32, CornerRadius, Frame, Margin, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::app::{App, Mode, PickKind, SettingsTab, ToastKind};
use super::icons::{self, Icon};
use super::modals::{self, Modal};
use super::theme::{self, pal};
use super::widgets::{self, Kind};
use crate::prefs::{Accent, Density, FontScale, ThemeMode};
use crate::services::monitor::{Command, UpdateStatus};
use crate::workspace::{PageOverlay, SourceKind};

#[derive(Clone, Copy)]
pub enum Tool {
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
    fn info(self) -> (Icon, &'static str, &'static str) {
        match self {
            Tool::EditPdf => (Icon::FilePen, "Edit PDF", "Edit text and images, add signatures, highlights, stamps and shapes"),
            Tool::Organize => (Icon::Layers, "Merge & organize", "Reorder, rotate, duplicate and combine pages from many files"),
            Tool::PdfToWord => (Icon::FileText, "PDF to Word", "Editable Word paragraphs, native tables and pictures"),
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

    fn tone(self) -> (Color32, Color32) {
        let p = pal();
        match self {
            Tool::EditPdf | Tool::Organize | Tool::ImageToText | Tool::Split => (p.tone_lavender, p.ink_lavender),
            Tool::PdfToWord | Tool::Compress | Tool::WordToPdf => (p.tone_blue, p.ink_blue),
            Tool::PdfToImages | Tool::PhotoEditing => (p.tone_orange, p.ink_orange),
            Tool::ImagesToPdf | Tool::FormatConverter => (p.tone_green, p.ink_green),
        }
    }
}

pub fn start_tool(app: &mut App, ctx: &egui::Context, tool: Tool) {
    if app.locked() {
        return;
    }
    match tool {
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

const HOME_TOOLS: [Tool; 9] = [Tool::EditPdf, Tool::Organize, Tool::PdfToWord, Tool::PdfToImages, Tool::Compress, Tool::ImagesToPdf, Tool::ImageToText, Tool::FormatConverter, Tool::PhotoEditing];

fn tool_grid(app: &mut App, ui: &mut Ui, tools: &[Tool]) {
    let ctx = ui.ctx().clone();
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
    for (radius, alpha) in [(150.0, 0.05), (105.0, 0.07), (66.0, 0.09)] {
        painter.circle_filled(center, radius, p.accent.gamma_multiply(alpha));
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
                    if widgets::button_large(ui, Some(Icon::Plus), "Open documents", Kind::Primary, !app.busy(), Some("Ctrl O")).clicked() {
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
                        app.modal = Some(Modal::About);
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
    Frame::new().inner_margin(Margin { right: 12, ..Margin::ZERO }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        page_header(ui, "Page management", "Page workspace", "Arrange your pages exactly how you want them. Drag to reorder, select multiple pages, then export a clean PDF.", |ui| {
            if widgets::button_ex(ui, Some(Icon::Download), "Merge & export PDF", Kind::Primary, has).on_hover_text("Ctrl+S").clicked() {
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
            widgets::small(ui, if app.ws.search.trim().is_empty() { "Drag tiles to reorder" } else { "Clear the search to reorder pages" });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::Reverse, "Reverse page order", app.ws.pages.len() > 1).clicked() {
                app.ws.reverse();
            }
            if !app.ws.search.is_empty() && widgets::icon_button(ui, Icon::Close, "Clear search", true).clicked() {
                app.ws.search.clear();
            }
            let search = ui.add(egui::TextEdit::singleline(&mut app.ws.search).hint_text("Find a page  (Ctrl+F)").desired_width(200.0).margin(Margin::symmetric(9, 6)));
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
    let view = ui.max_rect();
    let mut card_rects: Vec<(usize, Rect)> = Vec::new();
    let mut action: Option<GridAction> = None;
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let gap = 16.0;
        let avail = ui.available_width() - gap * 2.0;
        let columns = ((avail + gap) / (CARD_W + gap)).floor().max(1.0) as usize;
        app.grid_columns = columns;
        // The "add pages" tile takes one more slot.
        let rows = (filtered.len() + usize::from(!searching)).div_ceil(columns);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * (CARD_H + gap) + gap), Sense::hover());
        let slot = |n: usize| Rect::from_min_size(area.min + vec2(gap + (n % columns) as f32 * (CARD_W + gap), gap + (n / columns) as f32 * (CARD_H + gap)), vec2(CARD_W, CARD_H));
        for (n, id) in filtered.iter().enumerate() {
            let rect = slot(n);
            let Some(index) = app.ws.index_of(*id) else { continue };
            card_rects.push((index, rect));
            let page = app.ws.pages[index].clone();
            if !ui.is_rect_visible(rect) {
                if app.scroll_to_page == Some(page.id) {
                    ui.scroll_to_rect(rect, None);
                    app.scroll_to_page = None;
                }
                continue;
            }
            let base = egui::Id::unique(("page-card", page.id));
            let response = ui.interact(rect, base, Sense::click_and_drag());
            let selected = app.ws.selected.contains(&page.id);
            let active = app.ws.active == Some(page.id);
            let dragging_this = app.drag.as_ref().map(|d| d.ids.contains(&page.id)).unwrap_or(false);
            let hovered = app.drag.is_none() && ui.rect_contains_pointer(rect);
            let fill = if selected { theme::mix(p.surface, p.accent_soft, 0.55) } else { p.surface };
            let stroke = if active && selected {
                Stroke::new(2.0, p.accent_text)
            } else if selected {
                Stroke::new(1.5, p.accent_text.gamma_multiply(0.7))
            } else if hovered {
                Stroke::new(1.0, p.accent_text.gamma_multiply(0.5))
            } else {
                Stroke::new(1.0, p.border)
            };
            if hovered {
                let shadow = egui::Shadow { offset: [0, 7], blur: 18, spread: 0, color: p.accent.gamma_multiply(0.16) };
                ui.painter().add(shadow.as_shape(rect, CornerRadius::same(11)));
            }
            ui.painter().rect(rect, CornerRadius::same(11), fill, stroke, StrokeKind::Inside);

            // Header: page number and quick actions.
            let number = format!("{:02}", index + 1);
            let badge = Rect::from_min_size(rect.min + vec2(9.0, 8.0), vec2(12.0 + number.len() as f32 * 7.0, 19.0));
            ui.painter().rect_filled(badge, CornerRadius::same(6), if selected { p.accent } else { p.surface2 });
            ui.painter().text(badge.center(), Align2::CENTER_CENTER, &number, theme::heavy(10.5), if selected { Color32::WHITE } else { p.soft });
            if hovered || active {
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

            // Thumbnail.
            let zone = Rect::from_min_max(rect.min + vec2(9.0, 33.0), pos2(rect.right() - 9.0, rect.bottom() - 46.0));
            ui.painter().rect_filled(zone, CornerRadius::same(8), p.canvas);
            let thumb_area = zone.shrink(8.0);
            let source = page.source_id().and_then(|s| app.ws.source(s)).cloned();
            let painter = ui.painter();
            match app.thumbs.get(source.as_ref(), &page.content, page.rotation, THUMB) {
                Some(texture) => {
                    let size = texture.size_vec2();
                    let k = (thumb_area.width() / size.x).min(thumb_area.height() / size.y);
                    let image_rect = Rect::from_center_size(thumb_area.center(), size * k);
                    painter.rect_filled(image_rect.translate(vec2(0.0, 2.0)).expand(1.0), CornerRadius::same(3), Color32::from_black_alpha(if p.dark { 80 } else { 22 }));
                    painter.image(texture.id(), image_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), if dragging_this { Color32::from_white_alpha(70) } else { Color32::WHITE });
                    // Workspace overlays preview.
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
                                let scale = image_rect.width() / app.ws.page_size(&page).0.max(1.0);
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
                None => {
                    if app.thumbs.is_failed(&page.content, page.rotation, THUMB) {
                        icons::paint(painter, Rect::from_center_size(thumb_area.center(), Vec2::splat(22.0)), Icon::Alert, p.warning);
                    } else {
                        let t = ctx.input(|i| i.time) as f32;
                        painter.circle_filled(thumb_area.center(), 4.0 + (t * 4.0).sin().abs() * 3.0, p.accent.gamma_multiply(0.4));
                    }
                }
            }
            if hovered {
                let full = Rect::from_min_size(zone.right_bottom() - vec2(32.0, 32.0), Vec2::splat(27.0));
                ui.painter().rect(full, CornerRadius::same(8), p.surface, Stroke::new(1.0, p.accent_text.gamma_multiply(0.45)), StrokeKind::Inside);
                if card_button(ui, base.with("preview"), full.shrink(2.0), Icon::Maximize, "Open full-page viewer", true) {
                    action = Some(GridAction::Preview(page.id));
                }
            }

            // Footer: label, details and the selection mark.
            let painter = ui.painter();
            painter.hline(rect.x_range().shrink(1.0), rect.bottom() - 40.0, Stroke::new(1.0, p.border));
            let label: String = if page.label.chars().count() > 22 { format!("{}…", page.label.chars().take(21).collect::<String>()) } else { page.label.clone() };
            painter.text(pos2(rect.left() + 11.0, rect.bottom() - 34.0), Align2::LEFT_TOP, label, theme::bold(11.5), p.text);
            let (w, h) = app.ws.page_size(&page);
            let mut meta = format!("{} × {} mm", (w / 72.0 * 25.4).round(), (h / 72.0 * 25.4).round());
            if page.rotation != 0 {
                meta.push_str(&format!(" · {}°", page.rotation));
            }
            if !page.overlays.is_empty() {
                meta.push_str(&format!(" · {} mark{}", page.overlays.len(), if page.overlays.len() == 1 { "" } else { "s" }));
            }
            painter.text(pos2(rect.left() + 11.0, rect.bottom() - 18.0), Align2::LEFT_TOP, meta, egui::FontId::proportional(10.0), p.weak);
            let check = pos2(rect.right() - 17.0, rect.bottom() - 20.0);
            if selected {
                painter.circle_filled(check, 8.5, p.accent);
                icons::paint(painter, Rect::from_center_size(check, Vec2::splat(11.0)), Icon::Check, Color32::WHITE);
            } else if hovered {
                painter.circle_stroke(check, 8.0, Stroke::new(1.0, p.btn_border));
            }
            if app.scroll_to_page == Some(page.id) {
                ui.scroll_to_rect(rect, None);
                app.scroll_to_page = None;
            }

            if response.clicked() {
                let mods = ctx.input(|i| i.modifiers);
                action = Some(GridAction::Select(page.id, mods.command, mods.shift));
            }
            if response.double_clicked() {
                action = Some(GridAction::Preview(page.id));
            }
            if response.drag_started() && !searching {
                let ids = if selected { app.ws.pages.iter().filter(|pg| app.ws.selected.contains(&pg.id)).map(|pg| pg.id).collect() } else { vec![page.id] };
                app.drag = Some(super::app::DragPages { ids, insert_at: None });
            }
            response.context_menu(|ui| {
                ui.set_min_width(210.0);
                if !selected {
                    action = Some(GridAction::Select(page.id, false, false));
                }
                if ui.button("Preview page").clicked() {
                    action = Some(GridAction::Preview(page.id));
                    ui.close();
                }
                if ui.button("Rotate right").clicked() {
                    action = Some(GridAction::Rotate(page.id, 90));
                    ui.close();
                }
                if ui.button("Rotate left").clicked() {
                    action = Some(GridAction::Rotate(page.id, -90));
                    ui.close();
                }
                if ui.button("Duplicate").clicked() {
                    action = Some(GridAction::Duplicate(page.id));
                    ui.close();
                }
                ui.separator();
                if ui.button("Move to start").clicked() {
                    action = Some(GridAction::MoveTo(page.id, 0));
                    ui.close();
                }
                if ui.button("Move to end").clicked() {
                    action = Some(GridAction::MoveTo(page.id, usize::MAX));
                    ui.close();
                }
                if ui.button("Select all pages").clicked() {
                    action = Some(GridAction::SelectAll);
                    ui.close();
                }
                if ui.button("Export selected pages…").clicked() {
                    action = Some(GridAction::ExportSelected);
                    ui.close();
                }
                if source.as_ref().map(|s| s.kind == SourceKind::Pdf).unwrap_or(false) && ui.button("Open file in Edit PDF").clicked() {
                    action = Some(GridAction::Edit(page.id));
                    ui.close();
                }
                if !page.overlays.is_empty() && ui.button("Remove added text and blocks").clicked() {
                    action = Some(GridAction::ClearOverlays(page.id));
                    ui.close();
                }
                ui.separator();
                if ui.button(RichText::new("Delete").color(pal().danger)).clicked() {
                    action = Some(GridAction::Delete(page.id));
                    ui.close();
                }
            });
        }

        // Trailing tile to add more files.
        if !searching {
            let rect = slot(filtered.len());
            let response = ui.interact(rect, egui::Id::unique("add-pages"), Sense::click());
            let hovered = response.hovered();
            ui.painter().rect_filled(rect, CornerRadius::same(11), if hovered { p.accent_soft } else { p.surface.gamma_multiply(0.7) });
            widgets::dashed_rect(ui, rect, if hovered { p.accent_text } else { p.btn_border });
            let center = rect.center() - vec2(0.0, 18.0);
            ui.painter().rect_filled(Rect::from_center_size(center, Vec2::splat(42.0)), CornerRadius::same(13), p.accent_soft);
            icons::paint(ui.painter(), Rect::from_center_size(center, Vec2::splat(20.0)), Icon::Plus, p.accent_text);
            ui.painter().text(rect.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, "Add pages", theme::bold(12.5), p.text);
            ui.painter().text(rect.center() + vec2(0.0, 41.0), Align2::CENTER_CENTER, "PDF, images or Word", egui::FontId::proportional(11.0), p.weak);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                action = Some(GridAction::AddFiles);
            }
        }

        // Drag-to-reorder: find the insertion gap under the pointer and draw a marker.
        if let (Some(drag), Some(pointer)) = (app.drag.as_mut(), pointer) {
            let mut best: Option<(f32, usize, Rect, bool)> = None;
            for (index, rect) in &card_rects {
                let before = pointer.x < rect.center().x;
                let dist = rect.center().distance(pointer);
                if best.map(|b| dist < b.0).unwrap_or(true) {
                    best = Some((dist, if before { *index } else { index + 1 }, *rect, before));
                }
            }
            if let Some((_, at, rect, before)) = best {
                drag.insert_at = Some(at);
                let x = if before { rect.left() - 8.0 } else { rect.right() + 8.0 };
                ui.painter().rect_filled(Rect::from_min_max(pos2(x - 2.0, rect.top() + 6.0), pos2(x + 2.0, rect.bottom() - 6.0)), CornerRadius::same(2), p.accent_text);
            }
            let label = format!("Moving {} page{}", drag.ids.len(), if drag.ids.len() == 1 { "" } else { "s" });
            let tip = Rect::from_min_size(pointer + vec2(14.0, 10.0), vec2(130.0, 26.0));
            ui.painter().rect_filled(tip, CornerRadius::same(13), p.accent);
            ui.painter().text(tip.center(), Align2::CENTER_CENTER, label, theme::bold(12.0), Color32::WHITE);
            // Scroll when dragging near the top or bottom edge.
            let edge = 56.0;
            let delta = if pointer.y < view.top() + edge { 14.0 } else if pointer.y > view.bottom() - edge { -14.0 } else { 0.0 };
            if delta != 0.0 {
                ui.scroll_with_delta(vec2(0.0, delta));
                ctx.request_repaint();
            }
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
        let columns = if ui.available_width() >= 760.0 { 2 } else { 1 };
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

pub fn history(app: &mut App, ui: &mut Ui) {
    let p = pal();
    let ctx = ui.ctx().clone();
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
            }
            let mut remove = None;
            // The name column takes whatever the fixed columns leave.
            let name_width = (ui.available_width() - 470.0).max(160.0);
            egui::Grid::new("sources").num_columns(6).striped(true).spacing(vec2(24.0, 8.0)).show(ui, |ui| {
                if !app.ws.sources.is_empty() {
                    for h in ["Name", "Type", "Size", "Pages", "Added", ""] {
                        ui.label(RichText::new(h).font(theme::bold(12.0)).color(p.weak));
                    }
                    ui.end_row();
                }
                for source in app.ws.sources.clone() {
                    ui.allocate_ui_with_layout(vec2(name_width, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(name_width);
                        ui.add(egui::Label::new(RichText::new(&source.name).font(theme::bold(12.5))).truncate());
                    });
                    ui.label(source.type_label());
                    ui.label(crate::util::format_bytes(source.size_bytes()));
                    ui.label(source.page_count.to_string());
                    ui.label(chrono::DateTime::from_timestamp_millis(source.added_at).map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default());
                    ui.horizontal(|ui| {
                        if ui.link("Show pages").clicked() {
                            if let Some(first) = app.ws.pages.iter().find(|pg| pg.source_id() == Some(source.id)).map(|pg| pg.id) {
                                app.ws.select_click(first, false, false);
                            }
                            app.set_mode(Mode::Workspace);
                        }
                        if ui.link("Remove").clicked() {
                            remove = Some(source.id);
                        }
                    });
                    ui.end_row();
                }
            });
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
                    if !app.history.entries.is_empty() && widgets::button_ex(ui, None, "Clear list", Kind::Ghost, true).clicked() {
                        app.history.clear();
                    }
                });
            });
            if app.history.entries.is_empty() {
                widgets::weak(ui, "Exports, conversions and compressed files will be listed here.");
            }
            for entry in app.history.entries.clone().iter().take(40) {
                ui.horizontal(|ui| {
                    let when = chrono::DateTime::from_timestamp_millis(entry.at).map(|d| d.with_timezone(&chrono::Local).format("%b %d, %H:%M").to_string()).unwrap_or_default();
                    ui.add_sized(vec2(100.0, 18.0), egui::Label::new(RichText::new(when).size(12.0).color(p.weak)));
                    widgets::badge(ui, &entry.action, p.accent_text);
                    let path = std::path::PathBuf::from(&entry.path);
                    let exists = path.exists();
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    ui.label(RichText::new(name).font(theme::bold(12.5)).color(if exists { p.text } else { p.weak })).on_hover_text(&entry.path);
                    widgets::small(ui, crate::util::format_bytes(entry.size));
                    widgets::right_row(ui, |ui| {
                        if exists {
                            if ui.link("Show in folder").clicked() {
                                crate::util::reveal(&path);
                            }
                            if ui.link("Open").clicked() {
                                crate::util::open_path(&path);
                            }
                        } else {
                            widgets::small(ui, "Moved or deleted");
                        }
                    });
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
                (SettingsTab::Appearance, Icon::Sun, "Appearance"),
                (SettingsTab::Workspace, Icon::Layers, "Workspace"),
                (SettingsTab::Export, Icon::Download, "Export"),
                (SettingsTab::Privacy, Icon::Shield, "Privacy"),
                (SettingsTab::Updates, Icon::Refresh, "Updates"),
            ] {
                let active = app.settings_tab == tab;
                let p = pal();
                let (rect, response) = ui.allocate_exact_size(vec2(200.0, 34.0), Sense::click());
                if active {
                    ui.painter().rect_filled(rect, CornerRadius::same(9), p.accent_soft);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(9), p.surface2);
                }
                let color = if active { p.accent_text } else { p.text };
                icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0)), icon, color);
                ui.painter().text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, label, theme::bold(13.0), color);
                if response.clicked() {
                    app.settings_tab = tab;
                }
            }
            ui.add_space(10.0);
            if widgets::button_ex(ui, None, "Restore defaults", Kind::Ghost, true).clicked() {
                let keep_guide = app.prefs.hide_guide;
                app.prefs = crate::prefs::Prefs::default();
                app.prefs.hide_guide = keep_guide;
                app.save_prefs();
                app.settings_tab = SettingsTab::Appearance;
                app.notify("Settings restored to their defaults.", ToastKind::Success);
            }
        });
        ui.add_space(16.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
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

fn appearance_tab(app: &mut App, ui: &mut Ui) {
    let p = pal();
    widgets::title(ui, "Appearance", 17.0);
    widgets::weak(ui, "Theme, accent colour, text size and motion.");
    ui.add_space(10.0);
    widgets::field(ui, "Theme", |ui| widgets::segmented(ui, &mut app.prefs.theme, &[(ThemeMode::System, "System"), (ThemeMode::Light, "Light"), (ThemeMode::Dark, "Dark")]));
    ui.add_space(10.0);
    widgets::field(ui, "Accent colour", |ui| {
        ui.horizontal_wrapped(|ui| {
            for accent in Accent::ALL {
                let [r, g, b] = accent.rgb();
                let color = Color32::from_rgb(r, g, b);
                let selected = app.prefs.accent == accent;
                let (rect, response) = ui.allocate_exact_size(vec2(118.0, 36.0), Sense::click());
                ui.painter().rect(
                    rect,
                    CornerRadius::same(9),
                    if selected { p.accent_soft } else { p.surface2 },
                    Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { color } else { p.border }),
                    StrokeKind::Inside,
                );
                ui.painter().circle_filled(pos2(rect.left() + 18.0, rect.center().y), 8.0, color);
                ui.painter().text(pos2(rect.left() + 32.0, rect.center().y), Align2::LEFT_CENTER, accent.label(), theme::bold(12.0), p.text);
                if response.clicked() {
                    app.prefs.accent = accent;
                }
            }
        });
    });
    ui.add_space(10.0);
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
    ui.add_space(6.0);
    widgets::toggle_row(ui, &mut app.prefs.reduce_motion, "Reduce motion", "Turns off interface animations.");
}

fn workspace_tab(app: &mut App, ui: &mut Ui) {
    widgets::title(ui, "Workspace", 17.0);
    widgets::weak(ui, "How the page workspace and editors behave.");
    ui.add_space(10.0);
    widgets::toggle_row(ui, &mut app.prefs.confirm_delete, "Confirm before deleting pages", "Ask before removing pages from the workspace (you can always undo).");
    ui.add_space(6.0);
    let mut show_guide = !app.prefs.hide_guide;
    if widgets::toggle_row(ui, &mut show_guide, "Show the quick tour at startup", "The tour points at the main buttons and panels.").changed() {
        app.prefs.hide_guide = !show_guide;
    }
    ui.add_space(6.0);
    widgets::toggle_row(ui, &mut app.prefs.editor_snap, "Snap while moving items in Edit PDF", "Align to page edges, centre and other items. Hold Alt to move freely.");
    ui.add_space(6.0);
    widgets::toggle_row(ui, &mut app.prefs.editor_rulers, "Show rulers in Edit PDF", "Rulers in millimetres along the page.");
    ui.add_space(6.0);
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
    widgets::field(ui, "JPG quality", |ui| ui.add(egui::Slider::new(&mut app.prefs.image_quality, 40..=100).suffix("%")));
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
        UpdateStatus::Checking => (Icon::Refresh, p.accent, "Checking for updates…".to_string()),
        UpdateStatus::UpToDate(m) => (Icon::Check, p.success, m.clone()),
        UpdateStatus::Downloading { version, fraction } => (Icon::Download, p.accent, format!("Downloading PDF Studio {version}: {:.0}%", fraction * 100.0)),
        UpdateStatus::Ready { version, .. } => (Icon::Check, p.success, format!("PDF Studio {version} is downloaded and verified.")),
        UpdateStatus::Applying => (Icon::Refresh, p.accent, "Installing the update…".to_string()),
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
