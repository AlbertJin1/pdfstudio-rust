//! Dialogs: export, split, images, compress, Word, OCR, format converter, preview, prompts and info.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use egui::{Color32, CornerRadius, Frame, Id, Margin, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};

use super::app::{App, ExportSettings, Mode, PendingPassword, PickKind, ToastKind};
use super::icons::{self, Icon};
use super::jobs::Apply;
use super::theme::{self, pal};
use super::widgets::{self, Kind};
use crate::pdf::compose::{ComposeOptions, PaperSize};
use crate::pdf::compress::{ColorMode, CompressOptions, CompressResult, Preset, Target};
use crate::pdf::images::ImageFormatChoice;
use crate::pdf::word_export::{WordMode, WordOptions};
use crate::prefs::Prefs;
use crate::services::monitor::{self, Command};
use crate::util::SplitMode;
use crate::workspace::{PageOverlay, SourceKind};

// -------------------------------------------------------------------------------------------------------
// Shared pieces

#[derive(Clone)]
pub struct PickedPdf {
    pub name: String,
    pub path: Option<PathBuf>,
    pub bytes: Arc<Vec<u8>>,
    pub pages: usize,
    pub password: Option<String>,
    pub locked: bool,
}

impl PickedPdf {
    pub fn load(path: &Path) -> Result<PickedPdf, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Could not read the file: {e}"))?;
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "document.pdf".into());
        if !bytes.starts_with(b"%PDF") && crate::util::extension(&name) != "pdf" {
            return Err(format!("{name} is not a PDF."));
        }
        match crate::pdf::probe(&bytes, None) {
            Ok(info) => Ok(PickedPdf { name, path: Some(path.to_path_buf()), bytes: Arc::new(bytes), pages: info.pages, password: None, locked: false }),
            Err(e) if crate::engine::is_password_error(&e) => Ok(PickedPdf { name, path: Some(path.to_path_buf()), bytes: Arc::new(bytes), pages: 0, password: None, locked: true }),
            Err(_) => Err(format!("{name} couldn't be read. It may be damaged — choose a different file.")),
        }
    }

    pub fn unlock(&mut self, password: &str) -> Result<(), String> {
        match crate::pdf::probe(&self.bytes, Some(password)) {
            Ok(info) => {
                self.pages = info.pages;
                self.password = Some(password.to_string());
                self.locked = false;
                Ok(())
            }
            Err(_) => Err("That password is not correct.".into()),
        }
    }

    pub fn stem(&self) -> String {
        crate::util::clean_stem(&crate::util::file_stem(&self.name), "document")
    }
}

/// Choose-or-drop PDF picker with an optional "use the workspace" fallback.
#[derive(Default)]
pub struct PdfPicker {
    pub file: Option<PickedPdf>,
    pub error: String,
    pub unlock_password: String,
}

impl PdfPicker {
    pub fn accept(&mut self, paths: &[PathBuf]) -> bool {
        if let Some(pdf) = paths.iter().find(|p| crate::util::extension(&p.to_string_lossy()) == "pdf") {
            match PickedPdf::load(pdf) {
                Ok(f) => {
                    self.file = Some(f);
                    self.error.clear();
                }
                Err(e) => self.error = e,
            }
            true
        } else if !paths.is_empty() {
            self.error = "Drop a PDF file here.".into();
            true
        } else {
            false
        }
    }

    pub fn ready(&self) -> bool {
        self.file.as_ref().map(|f| !f.locked && f.pages > 0).unwrap_or(false)
    }

    /// Returns true when the selection changed.
    pub fn show(&mut self, ui: &mut Ui, workspace: Option<(String, usize)>, empty_title: &str) -> bool {
        let p = pal();
        let mut changed = false;
        match &mut self.file {
            Some(file) => {
                let mut clear = false;
                Frame::new().fill(p.surface2).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        icons::icon(ui, Icon::Pdf, 26.0, p.accent_text);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&file.name).font(theme::bold(13.5)));
                            widgets::small(
                                ui,
                                if file.locked {
                                    format!("{} · password protected", crate::util::format_bytes(file.bytes.len() as u64))
                                } else {
                                    format!("{} page{} · {}", file.pages, if file.pages == 1 { "" } else { "s" }, crate::util::format_bytes(file.bytes.len() as u64))
                                },
                            );
                        });
                        widgets::right_row(ui, |ui| {
                            if widgets::icon_button(ui, Icon::Close, "Use a different file", true).clicked() {
                                clear = true;
                            }
                        });
                    });
                    if file.locked {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let r = widgets::password_input(ui, &mut self.unlock_password, "PDF password", 220.0);
                            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if widgets::button_ex(ui, Some(Icon::Lock), "Unlock", Kind::Secondary, !self.unlock_password.is_empty()).clicked() || enter {
                                match file.unlock(&self.unlock_password) {
                                    Ok(()) => {
                                        self.error.clear();
                                        changed = true;
                                    }
                                    Err(e) => self.error = e,
                                }
                            }
                        });
                    }
                });
                if clear {
                    self.file = None;
                    self.unlock_password.clear();
                    changed = true;
                }
            }
            None => {
                let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
                if widgets::drop_zone(ui, Icon::Pdf, empty_title, "or click to choose a PDF", 110.0, hovering).clicked() {
                    if let Some(path) = crate::ui::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                        self.accept(&[path]);
                        changed = true;
                    }
                }
                if let Some((title, pages)) = workspace {
                    ui.add_space(4.0);
                    widgets::note(ui, Icon::Layers, &format!("Or leave this empty to use the page workspace: {title} · {pages} page{}.", if pages == 1 { "" } else { "s" }), p.accent);
                }
            }
        }
        if !self.error.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(&self.error).color(p.danger).size(12.5));
        }
        changed
    }
}

/// Output folder chooser: "<parent>/<name>" where parent defaults to the source's folder.
pub struct FolderChoice {
    pub parent: PathBuf,
    pub custom: bool,
}

impl FolderChoice {
    pub fn new(source: Option<&Path>, prefs: &Prefs) -> Self {
        let parent = source
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .filter(|d| d.exists())
            .or_else(|| Some(PathBuf::from(&prefs.last_export_folder)).filter(|d| !prefs.last_export_folder.is_empty() && d.exists()))
            .unwrap_or_else(crate::paths::documents_dir);
        Self { parent, custom: false }
    }

    pub fn show(&mut self, ui: &mut Ui, folder_name: &str) {
        let p = pal();
        widgets::section_label(ui, "Save to");
        Frame::new().fill(p.surface2).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icons::icon(ui, Icon::FolderOpen, 20.0, p.accent_text);
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("New folder “{folder_name}”")).font(theme::bold(12.5)));
                    widgets::small(ui, format!("inside {}", self.parent.display()));
                });
                widgets::right_row(ui, |ui| {
                    if widgets::button_ex(ui, None, "Change…", Kind::Secondary, true).clicked() {
                        if let Some(dir) = crate::ui::FileDialog::new().set_directory(&self.parent).pick_folder() {
                            self.parent = dir;
                            self.custom = true;
                        }
                    }
                });
            });
        });
    }
}

fn save_dialog(name: &str, ext: &str, label: &str, near: Option<&Path>, prefs: &Prefs) -> Option<PathBuf> {
    let dir = near
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .filter(|d| d.exists())
        .or_else(|| Some(PathBuf::from(&prefs.last_export_folder)).filter(|d| !prefs.last_export_folder.is_empty() && d.exists()))
        .unwrap_or_else(crate::paths::documents_dir);
    crate::ui::FileDialog::new().set_directory(dir).set_file_name(name).add_filter(label, &[ext]).save_file().map(|p| if p.extension().is_none() { p.with_extension(ext) } else { p })
}

fn remember_folder(app: &mut App, path: &Path) {
    if let Some(dir) = path.parent() {
        app.prefs.last_export_folder = dir.display().to_string();
        app.save_prefs();
    }
}

/// Standard dialog frame. Returns (inner, close_requested).
fn dialog<R>(ctx: &egui::Context, id: &str, eyebrow: &str, title: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let p = pal();
    let frame = Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(22)).shadow(egui::Shadow {
        offset: [0, 14],
        blur: 40,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 140 } else { 50 }),
    });
    let mut close = false;
    let modal_id = Id::unique(id);
    let response = egui::Modal::new(modal_id).area(modal_area(ctx, modal_id)).frame(frame).backdrop_color(Color32::from_black_alpha(if p.dark { 150 } else { 90 })).show(ctx, |ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if !eyebrow.is_empty() {
                    widgets::eyebrow(ui, eyebrow);
                }
                ui.label(RichText::new(title).font(theme::bold(19.0)));
            });
            widgets::right_row(ui, |ui| {
                if widgets::icon_button(ui, Icon::Close, "Close (Esc)", true).clicked() {
                    close = true;
                }
            });
        });
        ui.add_space(10.0);
        let max_h = (ctx.content_rect().height() - 190.0).max(240.0);
        // The modal area does not grow by itself, so ask for last frame's content height explicitly.
        let key = modal_id.with("content");
        let wanted: f32 = ctx.data(|d| d.get_temp(key)).unwrap_or(0.0);
        let out = ScrollArea::vertical().max_height(max_h).min_scrolled_height(wanted.min(max_h)).auto_shrink([false, true]).show(ui, add);
        if (out.content_size.y - wanted).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(key, out.content_size.y));
            ctx.request_repaint();
        }
        out.inner
    });
    remember_height(ctx, modal_id, &response.response);
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && response.is_top_modal {
        close = true;
    }
    (response.inner, close)
}

/// Modal area anchored from the top at a centring offset computed from last frame's height. (Anchoring at
/// the centre lets the available height shrink with the dialog and can freeze it in a clipped size.)
pub fn modal_area(ctx: &egui::Context, id: Id) -> egui::Area {
    let screen = ctx.content_rect();
    let last: f32 = ctx.data(|d| d.get_temp(id.with("height"))).unwrap_or(screen.height() * 0.6);
    let top = ((screen.height() - last) / 2.0).max(24.0);
    egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, vec2(0.0, top))
}

pub fn remember_height(ctx: &egui::Context, id: Id, response: &egui::Response) {
    let h = response.rect.height();
    let previous: Option<f32> = ctx.data(|d| d.get_temp(id.with("height")));
    ctx.data_mut(|d| d.insert_temp(id.with("height"), h));
    // Scroll areas size themselves from the previous frame: keep painting until the dialog settles.
    if previous.map(|p| (p - h).abs() > 0.5).unwrap_or(true) {
        ctx.request_repaint();
    }
}

fn finish_note(app: &App) -> bool {
    app.prefs.open_after_export
}

// -------------------------------------------------------------------------------------------------------
// The modal enum

pub enum Modal {
    Export(ExportState),
    Split(SplitState),
    Images(ImagesState),
    Compress(Box<CompressState>),
    Word(WordState),
    WordToPdf(WordToPdfState),
    ImageConvert(Box<ConvertState>),
    ImageText(Box<OcrState>),
    TextOverlay(TextOverlayState),
    CoverOverlay([u8; 3]),
    Preview(PreviewState),
    Password(PasswordState),
    ConfirmDelete(usize),
    Confirm(ConfirmState),
    Review(ReviewState),
    Guide(usize),
    About,
    Shortcuts,
    UpdateReady,
}

impl Modal {
    /// Files dropped while a dialog is open go to that dialog when it accepts them.
    pub fn accept_files(&mut self, paths: &[PathBuf]) -> bool {
        match self {
            Modal::Split(s) => s.picker.accept(paths),
            Modal::Images(s) => s.picker.accept(paths),
            Modal::Word(s) => s.picker.accept(paths),
            Modal::Compress(s) => {
                let accepted = s.picker.accept(paths);
                if accepted {
                    s.reset_result();
                }
                accepted
            }
            Modal::WordToPdf(s) => {
                let docs: Vec<PathBuf> = paths.iter().filter(|p| crate::util::extension(&p.to_string_lossy()) == "docx").cloned().collect();
                s.files.extend(docs);
                true
            }
            Modal::ImageConvert(s) => {
                s.add(paths);
                true
            }
            Modal::ImageText(s) => {
                if let Some(path) = paths.first() {
                    s.load(path);
                }
                true
            }
            _ => false,
        }
    }

    /// Draws the dialog; returns false when it should close.
    pub fn show(&mut self, ctx: &egui::Context, app: &mut App) -> bool {
        match self {
            Modal::Export(s) => export_dialog(ctx, app, s),
            Modal::Split(s) => split_dialog(ctx, app, s),
            Modal::Images(s) => images_dialog(ctx, app, s),
            Modal::Compress(s) => compress_dialog(ctx, app, s),
            Modal::Word(s) => word_dialog(ctx, app, s),
            Modal::WordToPdf(s) => word_to_pdf_dialog(ctx, app, s),
            Modal::ImageConvert(s) => convert_dialog(ctx, app, s),
            Modal::ImageText(s) => ocr_dialog(ctx, app, s),
            Modal::TextOverlay(s) => text_overlay_dialog(ctx, app, s),
            Modal::CoverOverlay(c) => cover_dialog(ctx, app, c),
            Modal::Preview(s) => preview_dialog(ctx, app, s),
            Modal::Password(s) => password_dialog(ctx, app, s),
            Modal::ConfirmDelete(n) => confirm_delete(ctx, app, *n),
            Modal::Confirm(s) => confirm_dialog(ctx, app, s),
            Modal::Review(s) => review_dialog(ctx, app, s),
            Modal::Guide(step) => guide_dialog(ctx, app, step),
            Modal::About => about_dialog(ctx, app),
            Modal::Shortcuts => shortcuts_dialog(ctx),
            Modal::UpdateReady => update_dialog(ctx, app),
        }
    }
}

// -------------------------------------------------------------------------------------------------------
// Merge & export

pub struct ExportState {
    pub settings: ExportSettings,
    pub only_selected: bool,
    pub password: String,
    pub confirm: String,
    pub error: String,
}

impl ExportState {
    pub fn new(settings: &ExportSettings, only_selected: bool) -> Self {
        Self { settings: settings.clone(), only_selected, password: String::new(), confirm: String::new(), error: String::new() }
    }
}

const WATERMARKS: [&str; 5] = ["No watermark", "DRAFT", "CONFIDENTIAL", "INTERNAL USE ONLY", "Custom label…"];
const COMPRESSION: [(&str, &str); 4] =
    [("No extra compression", ""), ("Lossless optimize", "Preserves text and vectors"), ("Compact", "Smaller JPEG page images"), ("Smallest file", "Stronger image compression")];

fn watermark_text(s: &ExportSettings) -> String {
    match s.watermark_mode {
        1..=3 => WATERMARKS[s.watermark_mode].to_string(),
        4 => s.watermark_custom.trim().to_string(),
        _ => String::new(),
    }
}

fn export_dialog(ctx: &egui::Context, app: &mut App, s: &mut ExportState) -> bool {
    let p = pal();
    let pages = if s.only_selected { app.ws.selected_pages() } else { app.ws.pages.clone() };
    if s.settings.title.is_empty() {
        s.settings.title = app.ws.document_title();
    }
    let mut run = false;
    let (_, close) = dialog(ctx, "export", "Finalize your document", if s.only_selected { "Export selected pages" } else { "Merge & export PDF" }, 720.0, |ui| {
        widgets::dialog_intro(
            ui,
            Icon::Download,
            "Build a single PDF from your page workspace.",
            "Pages export in their current order with optional paper sizing, a diagonal label, page numbers, optimization and AES-256 password protection.",
        );
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            widgets::section_label(ui, "Document & page size");
            widgets::field(ui, "Document title", |ui| widgets::text_input(ui, &mut s.settings.title, "My final document", ui.available_width()));
            widgets::field(ui, "Author", |ui| widgets::text_input(ui, &mut s.settings.author, "PDF Studio", ui.available_width()));
            let papers: Vec<(PaperSize, String)> = PaperSize::ALL.iter().map(|ps| (*ps, ps.label().to_string())).collect();
            widgets::field(ui, "Page size", |ui| widgets::select(ui, "paper", &mut s.settings.paper, &papers, ui.available_width() - 8.0));
            ui.add_space(4.0);
            widgets::check_row(ui, &mut s.settings.page_numbers, "Add page numbers", "A small number at the bottom of every page.");
            ui.add_space(8.0);
            widgets::section_label(ui, "File size");
            let modes: Vec<(usize, String)> = COMPRESSION.iter().enumerate().map(|(i, (l, h))| (i, if h.is_empty() { l.to_string() } else { format!("{l} — {h}") })).collect();
            widgets::select(ui, "export-compression", &mut s.settings.compression, &modes, ui.available_width() - 8.0);
            if s.settings.compression >= 2 {
                widgets::note(ui, Icon::Alert, "Compact modes rasterize every page: text, links and vector art become pixels. Use Compress PDF to keep text selectable.", p.warning);
            }

            let ui = &mut cols[1];
            widgets::section_label(ui, "Diagonal watermark");
            let marks: Vec<(usize, String)> = WATERMARKS.iter().enumerate().map(|(i, l)| (i, l.to_string())).collect();
            widgets::select(ui, "watermark", &mut s.settings.watermark_mode, &marks, ui.available_width() - 8.0);
            if s.settings.watermark_mode == 4 {
                widgets::text_input(ui, &mut s.settings.watermark_custom, "e.g. FOR REVIEW ONLY", ui.available_width());
            }
            if s.settings.watermark_mode != 0 {
                ui.horizontal(|ui| {
                    ui.label("Colour");
                    widgets::color_edit(ui, &mut s.settings.watermark_color);
                    ui.label("Opacity");
                    ui.add(egui::Slider::new(&mut s.settings.watermark_opacity, 10.0..=80.0).suffix("%").show_value(true));
                });
                ui.horizontal(|ui| {
                    ui.label("Angle");
                    widgets::segmented(ui, &mut s.settings.watermark_angle, &[(35.0, "35° rising"), (45.0, "45° rising"), (-35.0, "35° falling")]);
                });
                // Live preview.
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(10), p.canvas);
                let paper = Rect::from_center_size(rect.center(), vec2(80.0, 108.0));
                ui.painter().rect(paper, CornerRadius::same(2), Color32::WHITE, Stroke::new(1.0, p.border), StrokeKind::Inside);
                for i in 0..6 {
                    let y = paper.top() + 14.0 + i as f32 * 12.0;
                    ui.painter().line_segment([pos2(paper.left() + 10.0, y), pos2(paper.right() - 10.0 - (i % 3) as f32 * 8.0, y)], Stroke::new(2.0, Color32::from_gray(225)));
                }
                let text = watermark_text(&s.settings);
                let text = if text.is_empty() { "ENTER LABEL".into() } else { text.to_uppercase() };
                let [r, g, b] = s.settings.watermark_color;
                let color = Color32::from_rgba_unmultiplied(r, g, b, (s.settings.watermark_opacity / 100.0 * 255.0) as u8);
                let galley = ui.painter().layout_no_wrap(text, theme::bold(11.0), color);
                let angle = -s.settings.watermark_angle.to_radians();
                let size = galley.size();
                let center = paper.center();
                let rot = egui::emath::Rot2::from_angle(angle);
                let pos = center - rot * (size / 2.0);
                ui.painter().add(egui::epaint::TextShape::new(pos, galley, color).with_angle(angle));
            }
            ui.add_space(8.0);
            widgets::section_label(ui, "Password protection (optional)");
            widgets::password_input(ui, &mut s.password, "Open password — leave blank for none", ui.available_width());
            widgets::password_input(ui, &mut s.confirm, "Confirm password", ui.available_width());
            widgets::small(ui, "AES-256. PDF Studio does not store the password.");
            if !s.error.is_empty() {
                ui.label(RichText::new(&s.error).color(p.danger));
            }
        });
        widgets::footer(ui, |ui| {
            let label = format!("Export {} page{}", pages.len(), if pages.len() == 1 { "" } else { "s" });
            if widgets::button_ex(ui, Some(Icon::Download), &label, Kind::Primary, !pages.is_empty()).clicked() {
                run = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                s.error = "__close".into();
            }
        });
    });
    if close || s.error == "__close" {
        return false;
    }
    if !run {
        return true;
    }
    if !s.password.is_empty() && s.password.chars().count() < 8 {
        s.error = "Use at least 8 characters for the open password.".into();
        return true;
    }
    if s.password != s.confirm {
        s.error = "The passwords do not match.".into();
        return true;
    }
    app.export = s.settings.clone();
    let title = if s.settings.title.trim().is_empty() { "PDF-Studio-document".to_string() } else { s.settings.title.trim().to_string() };
    let name = format!("{}.pdf", crate::util::clean_stem(&title, "PDF-Studio-document"));
    let Some(target) = save_dialog(&name, "pdf", "PDF document", app.ws.single_source_path().as_deref(), &app.prefs) else { return true };
    remember_folder(app, &target);
    let sources = app.ws.sources.clone();
    let settings = s.settings.clone();
    let password = s.password.clone();
    let options = ComposeOptions {
        page_numbers: settings.page_numbers,
        watermark: watermark_text(&settings),
        watermark_opacity: settings.watermark_opacity / 100.0,
        watermark_angle: settings.watermark_angle,
        watermark_color: settings.watermark_color,
        paper: settings.paper,
    };
    app.spawn(ctx, "Building your PDF", move |progress| {
        let mut bytes = crate::pdf::compose::compose(&pages, &sources, &options, |i, n| progress.step(format!("Adding page {} of {n}", (i + 1).min(n)), i, n))?;
        if settings.compression >= 2 {
            progress.fraction(None);
            progress.set(if settings.compression == 2 { "Creating compact page images" } else { "Creating smallest-size page images" });
            let (side, q) = if settings.compression == 2 { (1800, 78) } else { (1200, 64) };
            bytes = crate::pdf::compress::rasterize(&bytes, side, q, ColorMode::Color)?;
        }
        progress.set(if password.is_empty() { "Optimizing and saving" } else { "Encrypting with AES-256" });
        let finished = crate::pdf::secure::finalize(
            &bytes,
            &crate::pdf::secure::FinalizeOptions {
                title: Some(title.clone()),
                author: Some(settings.author.clone()),
                optimize: settings.compression >= 1,
                password: password.clone(),
                strip_metadata: false,
            },
        )?;
        std::fs::write(&target, &finished).map_err(|e| anyhow::anyhow!("Could not save {}: {e}", target.display()))?;
        Ok(Box::new(move |app: &mut App| {
            app.history.add("Merged PDF", &target);
            app.notify_saved(format!("PDF exported to {} ({}).", target.display(), crate::util::format_bytes(finished.len() as u64)), target.clone());
        }) as Apply)
    });
    false
}

// -------------------------------------------------------------------------------------------------------
// Split

pub struct SplitState {
    pub picker: PdfPicker,
    pub mode: SplitMode,
    pub every: usize,
    pub ranges: String,
    pub folder: Option<FolderChoice>,
}

impl Default for SplitState {
    fn default() -> Self {
        Self { picker: PdfPicker::default(), mode: SplitMode::Each, every: 2, ranges: String::new(), folder: None }
    }
}

fn workspace_fallback(app: &App) -> Option<(String, usize)> {
    if app.ws.pages.is_empty() {
        None
    } else {
        let title = app.ws.document_title();
        Some((if title.is_empty() { "Current workspace".into() } else { title }, app.ws.pages.len()))
    }
}

/// Bytes for a dialog source: the picked file, or the composed workspace (built inside the job).
#[derive(Clone)]
enum SourceInput {
    File(PickedPdf),
    Workspace(Vec<crate::workspace::Page>, Vec<crate::workspace::Source>),
}

impl SourceInput {
    fn bytes(&self, progress: &super::jobs::Progress) -> anyhow::Result<(Arc<Vec<u8>>, Option<String>)> {
        match self {
            SourceInput::File(f) => Ok((f.bytes.clone(), f.password.clone())),
            SourceInput::Workspace(pages, sources) => {
                progress.set("Preparing the workspace pages");
                let bytes = crate::pdf::compose::compose(pages, sources, &ComposeOptions::default(), |i, n| progress.step("Preparing the workspace pages", i, n))?;
                progress.fraction(None);
                Ok((Arc::new(bytes), None))
            }
        }
    }
}

fn split_dialog(ctx: &egui::Context, app: &mut App, s: &mut SplitState) -> bool {
    let p = pal();
    let fallback = workspace_fallback(app);
    let mut run = false;
    let mut cancel = false;
    let (_, close) = dialog(ctx, "split", "Create separate PDFs", "Split PDF", 640.0, |ui| {
        widgets::dialog_intro(
            ui,
            Icon::Scissors,
            "Break a PDF into separate files",
            "Pick or drop a PDF, choose how to divide it, and PDF Studio saves every part into a new folder named after the document.",
        );
        ui.add_space(10.0);
        if s.picker.show(ui, fallback.clone(), "Drop a PDF here to split it") {
            s.folder = None;
        }
        let (total, base, source_path) = match &s.picker.file {
            Some(f) if !f.locked => (f.pages, f.stem(), f.path.clone()),
            Some(_) => (0, String::new(), None),
            None => {
                (fallback.as_ref().map(|f| f.1).unwrap_or(0), crate::util::clean_stem(&fallback.as_ref().map(|f| f.0.clone()).unwrap_or_default(), "PDF-Studio-document"), app.ws.single_source_path())
            }
        };
        if total == 0 {
            return;
        }
        if s.folder.is_none() {
            s.folder = Some(FolderChoice::new(source_path.as_deref(), &app.prefs));
        }
        ui.add_space(10.0);
        widgets::section_label(ui, "How to split");
        for (mode, title, hint) in [
            (SplitMode::Each, "Every page", "One PDF per page"),
            (SplitMode::Every, "Group pages", "A new PDF after every N pages"),
            (SplitMode::Ranges, "Custom ranges", "One PDF per range, e.g. 1-3, 4, 6-8"),
        ] {
            let selected = s.mode == mode;
            let frame = Frame::new()
                .fill(if selected { p.accent_soft } else { p.surface2 })
                .stroke(Stroke::new(1.0, if selected { p.accent.gamma_multiply(0.6) } else { p.border }))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8));
            let r = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.radio_value(&mut s.mode, mode, "");
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).font(theme::bold(13.0)));
                        widgets::small(ui, hint);
                    });
                    if mode == SplitMode::Every {
                        widgets::right_row(ui, |ui| {
                            if ui.add(egui::DragValue::new(&mut s.every).range(1..=total.max(1)).suffix(" pages")).changed() {
                                s.mode = SplitMode::Every;
                            }
                        });
                    }
                });
            });
            if r.response.interact(Sense::click()).clicked() {
                s.mode = mode;
            }
        }
        if s.mode == SplitMode::Ranges {
            widgets::text_input(ui, &mut s.ranges, &format!("1-3, 4, 6-{}", total.max(6)), ui.available_width());
        }
        let plan = crate::util::build_split_plan(s.mode, s.every, &s.ranges, total);
        match &plan {
            Ok(groups) => {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("{} PDF file{} will be created", groups.len(), if groups.len() == 1 { "" } else { "s" })).font(theme::bold(12.5)));
                for g in groups.iter().take(4) {
                    widgets::small(ui, format!("• {}", crate::util::split_file_name(&base, g, total)));
                }
                if groups.len() > 4 {
                    widgets::small(ui, format!("+ {} more", groups.len() - 4));
                }
            }
            Err(e) if s.mode != SplitMode::Ranges || !s.ranges.trim().is_empty() => {
                ui.label(RichText::new(e).color(p.danger));
            }
            _ => {}
        }
        ui.add_space(8.0);
        if let Some(folder) = s.folder.as_mut() {
            folder.show(ui, &format!("{base}-split"));
        }
        widgets::footer(ui, |ui| {
            let n = plan.as_ref().map(|g| g.len()).unwrap_or(0);
            if widgets::button_ex(
                ui,
                Some(Icon::Scissors),
                &if n > 0 { format!("Split into {n} file{}", if n == 1 { "" } else { "s" }) } else { "Split PDF".into() },
                Kind::Primary,
                plan.is_ok() && n > 0,
            )
            .clicked()
            {
                run = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
    });
    if close || cancel {
        return false;
    }
    if !run {
        return true;
    }
    let input = match &s.picker.file {
        Some(f) => SourceInput::File(f.clone()),
        None => SourceInput::Workspace(app.ws.pages.clone(), app.ws.sources.clone()),
    };
    let total = match &input {
        SourceInput::File(f) => f.pages,
        SourceInput::Workspace(pages, _) => pages.len(),
    };
    let base = match &input {
        SourceInput::File(f) => f.stem(),
        SourceInput::Workspace(..) => crate::util::clean_stem(&app.ws.document_title(), "PDF-Studio-document"),
    };
    let Ok(groups) = crate::util::build_split_plan(s.mode, s.every, &s.ranges, total) else { return true };
    let parent = s.folder.as_ref().map(|f| f.parent.clone()).unwrap_or_else(crate::paths::documents_dir);
    let folder = crate::util::unique_dir(&parent, &format!("{base}-split"));
    let reveal = finish_note(app);
    app.spawn(ctx, "Splitting PDF", move |progress| {
        let (bytes, password) = input.bytes(progress)?;
        let files = crate::pdf::split::split_to_folder(&bytes, password.as_deref(), &groups, &base, &folder, |i, n| progress.step(format!("Writing file {} of {n}", (i + 1).min(n)), i, n))?;
        Ok(Box::new(move |app: &mut App| {
            for f in files.iter().take(1) {
                app.history.add("Split PDF", f);
            }
            if reveal {
                crate::util::open_path(&folder);
            }
            app.notify_saved(format!("Created {} PDF file{} in {}.", files.len(), if files.len() == 1 { "" } else { "s" }, folder.display()), folder.clone());
        }) as Apply)
    });
    false
}

// -------------------------------------------------------------------------------------------------------
// PDF to images

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    All,
    Selected,
    Range,
}

pub struct ImagesState {
    pub picker: PdfPicker,
    pub scope: Scope,
    pub range: String,
    pub dpi: u32,
    pub format: ImageFormatChoice,
    pub quality: u8,
    pub folder: Option<FolderChoice>,
}

impl ImagesState {
    pub fn new(prefs: &Prefs, has_selection: bool) -> Self {
        Self {
            picker: PdfPicker::default(),
            scope: if has_selection { Scope::Selected } else { Scope::All },
            range: String::new(),
            dpi: prefs.image_dpi,
            format: prefs.image_format,
            quality: prefs.image_quality,
            folder: None,
        }
    }
}

fn images_dialog(ctx: &egui::Context, app: &mut App, s: &mut ImagesState) -> bool {
    let p = pal();
    let fallback = workspace_fallback(app);
    let selection = app.ws.selected.len();
    let mut run = false;
    let mut cancel = false;
    let (_, close) = dialog(ctx, "images", "Export pages", "PDF to images", 640.0, |ui| {
        widgets::dialog_intro(ui, Icon::Image, "Save pages as PNG or JPG", "Choose the pages, resolution and format. Every image is saved into a new folder.");
        ui.add_space(10.0);
        if s.picker.show(ui, fallback.clone(), "Drop a PDF here to export its pages") {
            s.folder = None;
            if s.picker.file.is_some() && s.scope == Scope::Selected {
                s.scope = Scope::All;
            }
        }
        let (total, base, source_path) = match &s.picker.file {
            Some(f) if !f.locked => (f.pages, f.stem(), f.path.clone()),
            Some(_) => (0, String::new(), None),
            None => {
                (fallback.as_ref().map(|f| f.1).unwrap_or(0), crate::util::clean_stem(&fallback.as_ref().map(|f| f.0.clone()).unwrap_or_default(), "PDF-Studio-pages"), app.ws.single_source_path())
            }
        };
        if total == 0 {
            return;
        }
        if s.folder.is_none() {
            s.folder = Some(FolderChoice::new(source_path.as_deref(), &app.prefs));
        }
        ui.add_space(8.0);
        widgets::section_label(ui, "Pages");
        let mut scopes = vec![(Scope::All, "All pages")];
        if s.picker.file.is_none() && selection > 0 {
            scopes.push((Scope::Selected, "Selected"));
        }
        scopes.push((Scope::Range, "Page range"));
        widgets::segmented(ui, &mut s.scope, &scopes);
        if s.scope == Scope::Range {
            widgets::text_input(ui, &mut s.range, "e.g. 1-3, 5", 260.0);
            if !s.range.trim().is_empty() {
                if let Err(e) = crate::util::parse_page_range(&s.range, total) {
                    ui.label(RichText::new(e).color(p.danger));
                }
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            widgets::field(ui, "Format", |ui| widgets::segmented(ui, &mut s.format, &[(ImageFormatChoice::Png, "PNG"), (ImageFormatChoice::Jpeg, "JPG")]));
            ui.add_space(16.0);
            let dpis: Vec<(u32, String)> = crate::pdf::images::DPI_OPTIONS.iter().map(|(d, l, _)| (*d, format!("{l} · {d} DPI"))).collect();
            widgets::field(ui, "Resolution", |ui| widgets::select(ui, "img-dpi", &mut s.dpi, &dpis, 200.0));
        });
        if s.format == ImageFormatChoice::Jpeg {
            widgets::field(ui, "JPG quality", |ui| ui.add(egui::Slider::new(&mut s.quality, 40..=100).suffix("%")));
        }
        ui.add_space(8.0);
        if let Some(folder) = s.folder.as_mut() {
            folder.show(ui, &format!("{base}-images"));
        }
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, Some(Icon::Image), "Export images", Kind::Primary, true).clicked() {
                run = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
    });
    if close || cancel {
        return false;
    }
    if !run {
        return true;
    }
    let (input, total, base) = match &s.picker.file {
        Some(f) => (SourceInput::File(f.clone()), f.pages, f.stem()),
        None => {
            let pages = if s.scope == Scope::Selected { app.ws.selected_pages() } else { app.ws.pages.clone() };
            let n = pages.len();
            (SourceInput::Workspace(pages, app.ws.sources.clone()), n, crate::util::clean_stem(&app.ws.document_title(), "PDF-Studio-pages"))
        }
    };
    let indexes: Vec<usize> = match s.scope {
        Scope::Range => match crate::util::parse_page_range(&s.range, total) {
            Ok(v) => v,
            Err(e) => {
                app.notify(e, ToastKind::Error);
                return true;
            }
        },
        _ => (0..total).collect(),
    };
    app.prefs.image_dpi = s.dpi;
    app.prefs.image_format = s.format;
    app.prefs.image_quality = s.quality;
    app.save_prefs();
    let parent = s.folder.as_ref().map(|f| f.parent.clone()).unwrap_or_else(crate::paths::documents_dir);
    let folder = crate::util::unique_dir(&parent, &format!("{base}-images"));
    let (dpi, format, quality) = (s.dpi, s.format, s.quality);
    let reveal = finish_note(app);
    app.spawn(ctx, "Exporting images", move |progress| {
        let (bytes, password) = input.bytes(progress)?;
        let files = crate::pdf::images::export_pages(&bytes, password.as_deref(), &indexes, dpi, format, quality, &base, &folder, |i, n| {
            progress.step(format!("Rendering page {} of {n}", (i + 1).min(n)), i, n)
        })?;
        Ok(Box::new(move |app: &mut App| {
            if let Some(f) = files.first() {
                app.history.add("PDF to images", f);
            }
            if reveal {
                crate::util::open_path(&folder);
            }
            app.notify_saved(format!("Saved {} image{} to {}.", files.len(), if files.len() == 1 { "" } else { "s" }, folder.display()), folder.clone());
        }) as Apply)
    });
    false
}

// -------------------------------------------------------------------------------------------------------
// Compress

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    Preset,
    Percent,
    Megabytes,
}

pub struct CompressState {
    pub picker: PdfPicker,
    pub analysis: Option<Result<crate::pdf::compress::Analysis, String>>,
    analysis_rx: Option<Receiver<Result<crate::pdf::compress::Analysis, String>>>,
    pub preset: Preset,
    pub target_mode: TargetMode,
    pub percent: f32,
    pub megabytes: f32,
    pub dpi: u32,
    pub quality: u8,
    pub color: ColorMode,
    pub preserve_metadata: bool,
    pub keep_annotations: bool,
    pub merge_duplicates: bool,
    pub raster_fallback: bool,
    pub use_gs: bool,
    pub output_password: String,
    pub advanced: bool,
    pub result: Option<(CompressResult, String)>,
    pub before: Option<TextureHandle>,
    pub after: Option<TextureHandle>,
}

impl Default for CompressState {
    fn default() -> Self {
        let (dpi, quality) = Preset::Balanced.defaults();
        Self {
            picker: PdfPicker::default(),
            analysis: None,
            analysis_rx: None,
            preset: Preset::Balanced,
            target_mode: TargetMode::Preset,
            percent: 50.0,
            megabytes: 1.0,
            dpi,
            quality,
            color: ColorMode::Color,
            preserve_metadata: true,
            keep_annotations: true,
            merge_duplicates: true,
            raster_fallback: false,
            use_gs: true,
            output_password: String::new(),
            advanced: false,
            result: None,
            before: None,
            after: None,
        }
    }
}

impl CompressState {
    pub fn reset_result(&mut self) {
        self.result = None;
        self.analysis = None;
        self.analysis_rx = None;
        self.before = None;
        self.after = None;
    }
}

fn texture_of(ctx: &egui::Context, name: &str, image: &image::RgbaImage) -> TextureHandle {
    let color = egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw());
    ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
}

fn compress_dialog(ctx: &egui::Context, app: &mut App, s: &mut CompressState) -> bool {
    let p = pal();
    let mut run = false;
    let mut save = false;
    let mut cancel = false;
    // Background analysis of the picked file.
    if s.picker.ready() && s.analysis.is_none() && s.analysis_rx.is_none() {
        let file = s.picker.file.clone().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::pdf::compress::analyze(&file.bytes, file.password.as_deref()).map_err(|e| e.to_string());
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        s.analysis_rx = Some(rx);
    }
    if let Some(rx) = &s.analysis_rx {
        if let Ok(result) = rx.try_recv() {
            s.analysis = Some(result);
            s.analysis_rx = None;
        }
    }
    let (_, close) = dialog(ctx, "compress", "Reduce file size", "Compress PDF", 760.0, |ui| {
        if let Some((result, _)) = &s.result {
            // Result view.
            let saved = result.saved_percent();
            widgets::dialog_intro(
                ui,
                if result.unchanged { Icon::Info } else { Icon::Check },
                &if result.unchanged {
                    "This PDF is already well optimized".to_string()
                } else {
                    format!("{} → {} ({:.0}% smaller)", crate::util::format_bytes(result.original_size), crate::util::format_bytes(result.bytes.len() as u64), saved)
                },
                &format!("Method: {}", result.method),
            );
            if let Some(target) = result.target_bytes {
                ui.add_space(4.0);
                if result.reached_target {
                    widgets::note(ui, Icon::Check, &format!("Target reached: under {}.", crate::util::format_bytes(target)), p.success);
                } else {
                    widgets::note(
                        ui,
                        Icon::Alert,
                        &format!(
                            "The target of {} could not be reached without rasterizing pages. Turn on “Allow page raster fallback” to go smaller, or keep this result.",
                            crate::util::format_bytes(target)
                        ),
                        p.warning,
                    );
                }
            }
            for warning in &result.integrity.warnings {
                widgets::note(ui, Icon::Alert, warning, p.warning);
            }
            if result.integrity.warnings.is_empty() && !result.unchanged {
                let links = if result.integrity.links_before > 0 { format!(", {} of {} links", result.integrity.links_after, result.integrity.links_before) } else { String::new() };
                widgets::note(ui, Icon::Shield, &format!("Verified: same page count and page sizes, {:.0}% of selectable text{links} preserved.", result.integrity.text_ratio * 100.0), p.success);
            }
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                for (i, (label, texture)) in [("Before", &s.before), ("After", &s.after)].into_iter().enumerate() {
                    let ui = &mut cols[i];
                    widgets::section_label(ui, label);
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 300.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(10), p.canvas);
                    if let Some(texture) = texture {
                        let size = texture.size_vec2();
                        let k = ((rect.width() - 16.0) / size.x).min((rect.height() - 16.0) / size.y);
                        ui.painter().image(texture.id(), Rect::from_center_size(rect.center(), size * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                }
            });
            egui::CollapsingHeader::new("What PDF Studio tried").show(ui, |ui| {
                for step in &result.steps {
                    widgets::small(ui, format!("• {step}"));
                }
            });
            widgets::footer(ui, |ui| {
                if widgets::primary(ui, Icon::Save, "Save compressed PDF").clicked() {
                    save = true;
                }
                if widgets::plain(ui, "Try different settings").clicked() {
                    s.result = None;
                    s.after = None;
                }
            });
            return;
        }

        widgets::dialog_intro(
            ui,
            Icon::Archive,
            "Make a PDF smaller while keeping text sharp",
            "PDF Studio optimizes embedded images for the size they are shown at, repacks streams and merges duplicates. Native text, vectors, links and forms are kept.",
        );
        ui.add_space(10.0);
        if s.picker.show(ui, None, "Drop a PDF here to compress it") {
            s.reset_result();
        }
        if !s.picker.ready() {
            return;
        }
        match &s.analysis {
            None => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    widgets::small(ui, "Analyzing images, fonts and streams…");
                });
            }
            Some(Ok(a)) => {
                widgets::subtle_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(format!("{} · {}", crate::util::format_bytes(a.file_size), a.summary())).font(theme::bold(12.5)));
                    let mut extra = Vec::new();
                    if a.annotations > 0 {
                        extra.push(format!("{} annotation{}", a.annotations, if a.annotations == 1 { "" } else { "s" }));
                    }
                    if a.links > 0 {
                        extra.push(format!("{} link{}", a.links, if a.links == 1 { "" } else { "s" }));
                    }
                    if a.form_fields > 0 {
                        extra.push(format!("{} form fields", a.form_fields));
                    }
                    if a.bookmarks {
                        extra.push("bookmarks".into());
                    }
                    if a.signed {
                        extra.push("digital signature (compression invalidates it)".into());
                    }
                    if a.scan_like {
                        extra.push("looks like a scanned document".into());
                    }
                    if !extra.is_empty() {
                        widgets::small(ui, extra.join(" · "));
                    }
                });
            }
            Some(Err(e)) => {
                ui.label(RichText::new(format!("Analysis failed: {e}")).color(p.danger));
            }
        }
        ui.add_space(10.0);
        widgets::section_label(ui, "Goal");
        widgets::segmented(ui, &mut s.target_mode, &[(TargetMode::Preset, "Quality preset"), (TargetMode::Percent, "% of original"), (TargetMode::Megabytes, "Target size (MB)")]);
        ui.add_space(6.0);
        let original = s.picker.file.as_ref().map(|f| f.bytes.len() as f32).unwrap_or(0.0);
        match s.target_mode {
            TargetMode::Preset => {
                ui.horizontal_wrapped(|ui| {
                    for preset in Preset::ALL {
                        let selected = s.preset == preset;
                        if ui.selectable_label(selected, RichText::new(preset.label()).font(theme::bold(12.5))).clicked() {
                            s.preset = preset;
                            let (dpi, q) = preset.defaults();
                            s.dpi = dpi;
                            s.quality = q;
                        }
                    }
                });
                widgets::small(ui, s.preset.description());
            }
            TargetMode::Percent => {
                ui.horizontal(|ui| {
                    ui.add(egui::Slider::new(&mut s.percent, 5.0..=95.0).suffix("% of original").integer());
                    widgets::small(ui, format!("≈ {}", crate::util::format_bytes((original * s.percent / 100.0) as u64)));
                });
            }
            TargetMode::Megabytes => {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut s.megabytes).range(0.05..=2000.0).speed(0.05).max_decimals(2).suffix(" MB"));
                    for mb in [0.5f32, 1.0, 2.0, 5.0, 10.0] {
                        if ui.small_button(format!("{mb} MB")).clicked() {
                            s.megabytes = mb;
                        }
                    }
                });
                if (s.megabytes * 1024.0 * 1024.0) >= original && original > 0.0 {
                    widgets::small(ui, "This target is larger than the file; PDF Studio will still optimize it.");
                }
            }
        }
        ui.add_space(6.0);
        egui::CollapsingHeader::new(RichText::new("Advanced options").font(theme::bold(12.5))).default_open(s.advanced).show(ui, |ui| {
            ui.horizontal(|ui| {
                let dpis: Vec<(u32, String)> = [50u32, 66, 72, 96, 110, 150, 200, 240, 300, 400]
                    .iter()
                    .map(|d| {
                        (
                            *d,
                            format!(
                                "{d} DPI{}",
                                match d {
                                    300 => " · print",
                                    150 => " · email",
                                    96 => " · screen",
                                    _ => "",
                                }
                            ),
                        )
                    })
                    .collect();
                widgets::field(ui, "Image resolution", |ui| widgets::select(ui, "c-dpi", &mut s.dpi, &dpis, 170.0));
                ui.add_space(10.0);
                widgets::field(ui, "JPEG quality", |ui| ui.add(egui::Slider::new(&mut s.quality, 15..=95)));
            });
            widgets::field(ui, "Colour", |ui| {
                widgets::segmented(ui, &mut s.color, &[(ColorMode::Color, "Keep colour"), (ColorMode::Grayscale, "Grayscale"), (ColorMode::Monochrome, "Black & white (raster)")])
            });
            ui.add_space(4.0);
            widgets::check_row(ui, &mut s.merge_duplicates, "Merge duplicate images", "Store repeated logos and backgrounds once.");
            widgets::check_row(ui, &mut s.preserve_metadata, "Keep document metadata", "Title, author and XMP. Turn off to remove them.");
            widgets::check_row(ui, &mut s.keep_annotations, "Keep comments and form fields", "Turn off to remove annotations and forms.");
            widgets::check_row(ui, &mut s.raster_fallback, "Allow page raster fallback", "If a size target can't be met, render pages as images (text becomes non-selectable).");
            let gs = crate::pdf::compress::ghostscript_path();
            if gs.is_some() {
                widgets::check_row(ui, &mut s.use_gs, "Also try Ghostscript", "Use the installed Ghostscript as a second engine and keep the smaller result.");
            }
            ui.add_space(4.0);
            widgets::field(ui, "Protect the output with a password (optional)", |ui| widgets::password_input(ui, &mut s.output_password, "Leave blank for none", 260.0));
        });
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, Some(Icon::Archive), "Compress", Kind::Primary, s.picker.ready()).clicked() {
                run = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
    });
    if close || cancel {
        return false;
    }
    if save {
        if let (Some((result, name)), Some(file)) = (&s.result, &s.picker.file) {
            if let Some(target) = save_dialog(name, "pdf", "PDF document", file.path.as_deref(), &app.prefs) {
                match std::fs::write(&target, &result.bytes) {
                    Ok(()) => {
                        remember_folder(app, &target);
                        app.history.add("Compressed PDF", &target);
                        app.notify_saved(format!("Saved {} ({}).", target.display(), crate::util::format_bytes(result.bytes.len() as u64)), target);
                        return false;
                    }
                    Err(e) => app.notify(format!("Could not save: {e}"), ToastKind::Error),
                }
            }
        }
        return true;
    }
    if run {
        let Some(file) = s.picker.file.clone() else { return true };
        if !s.output_password.is_empty() && s.output_password.chars().count() < 8 {
            app.notify("Use at least 8 characters for the output password.", ToastKind::Error);
            return true;
        }
        let options = CompressOptions {
            preset: s.preset,
            target: match s.target_mode {
                TargetMode::Preset => Target::None,
                TargetMode::Percent => Target::Percent(s.percent as f64),
                TargetMode::Megabytes => Target::Bytes((s.megabytes as f64 * 1024.0 * 1024.0) as u64),
            },
            dpi: s.dpi,
            quality: s.quality,
            color: s.color,
            preserve_metadata: s.preserve_metadata,
            keep_annotations: s.keep_annotations,
            merge_duplicates: s.merge_duplicates,
            allow_raster_fallback: s.raster_fallback,
            use_ghostscript: s.use_gs,
            input_password: file.password.clone(),
            output_password: s.output_password.clone(),
        };
        let name = format!("{}-compressed.pdf", file.stem());
        let ctx2 = ctx.clone();
        app.spawn(ctx, "Compressing PDF", move |progress| {
            let result = crate::pdf::compress::compress(&file.bytes, &options, |label| progress.set(label))?;
            progress.set("Rendering a before/after preview");
            let before = crate::pdf::render::render_bytes_page(&file.bytes, file.password.as_deref(), 0, 900).ok();
            let after = crate::pdf::render::render_bytes_page(&result.bytes, if options.output_password.is_empty() { None } else { Some(options.output_password.as_str()) }, 0, 900).ok();
            Ok(Box::new(move |app: &mut App| {
                if let Some(Modal::Compress(state)) = app.modal.as_mut() {
                    state.before = before.as_ref().map(|i| texture_of(&ctx2, "compress-before", i));
                    state.after = after.as_ref().map(|i| texture_of(&ctx2, "compress-after", i));
                    state.result = Some((result, name));
                }
            }) as Apply)
        });
        return true;
    }
    true
}

// -------------------------------------------------------------------------------------------------------
// PDF to Word

pub struct WordState {
    pub picker: PdfPicker,
    pub mode: WordMode,
    pub ocr: bool,
    pub language: String,
    pub languages: Vec<String>,
}

impl WordState {
    pub fn new(prefs: &Prefs) -> Self {
        Self { picker: PdfPicker::default(), mode: WordMode::Auto, ocr: true, language: prefs.ocr_language.clone(), languages: crate::ocr::languages() }
    }
}

fn word_dialog(ctx: &egui::Context, app: &mut App, s: &mut WordState) -> bool {
    let p = pal();
    let fallback = workspace_fallback(app);
    let mut run = false;
    let mut cancel = false;
    let (_, close) = dialog(ctx, "word", "Convert to Word", "PDF to Word", 680.0, |ui| {
        widgets::dialog_intro(
            ui,
            Icon::FileText,
            "Create an editable .docx",
            "Paragraphs keep their fonts, sizes, colours and alignment; ruled grids become real Word tables; pictures stay in place.",
        );
        ui.add_space(10.0);
        s.picker.show(ui, fallback.clone(), "Drop a PDF here to convert it");
        if s.picker.file.as_ref().map(|f| f.locked).unwrap_or(false) || (s.picker.file.is_none() && fallback.is_none()) {
            return;
        }
        ui.add_space(8.0);
        widgets::section_label(ui, "Conversion style");
        for mode in WordMode::ALL {
            let selected = s.mode == mode;
            let r = Frame::new()
                .fill(if selected { p.accent_soft } else { p.surface2 })
                .stroke(Stroke::new(1.0, if selected { p.accent.gamma_multiply(0.6) } else { p.border }))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut s.mode, mode, "");
                        ui.vertical(|ui| {
                            ui.label(RichText::new(mode.label()).font(theme::bold(13.0)));
                            widgets::small(ui, mode.hint());
                        });
                    });
                });
            if r.response.interact(Sense::click()).clicked() {
                s.mode = mode;
            }
        }
        if matches!(s.mode, WordMode::Auto | WordMode::Editable) {
            ui.add_space(8.0);
            if s.languages.is_empty() {
                widgets::note(ui, Icon::Info, "Scanned pages need OCR, and this computer has no recognizer: they are inserted as pictures. Add an OCR language in Windows settings, or install Tesseract.", p.accent);
            } else {
                widgets::check_row(ui, &mut s.ocr, "Recognize text on scanned pages (OCR)", "Runs on this computer.");
                if s.ocr {
                    let options: Vec<(String, String)> = s.languages.iter().map(|l| (l.clone(), crate::ocr::language_label(l))).collect();
                    widgets::field(ui, "OCR language", |ui| widgets::select(ui, "word-ocr", &mut s.language, &options, 260.0));
                }
            }
        }
        widgets::footer(ui, |ui| {
            if widgets::primary(ui, Icon::FileText, "Convert to Word").clicked() {
                run = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
    });
    if close || cancel {
        return false;
    }
    if !run {
        return true;
    }
    let (input, base, near) = match &s.picker.file {
        Some(f) => (SourceInput::File(f.clone()), f.stem(), f.path.clone()),
        None => (SourceInput::Workspace(app.ws.pages.clone(), app.ws.sources.clone()), crate::util::clean_stem(&app.ws.document_title(), "PDF-Studio-converted"), app.ws.single_source_path()),
    };
    let Some(target) = save_dialog(&format!("{base}.docx"), "docx", "Word document", near.as_deref(), &app.prefs) else { return true };
    remember_folder(app, &target);
    let options = WordOptions { mode: s.mode, ocr: s.ocr, ocr_language: s.language.clone() };
    app.spawn(ctx, "Converting to Word", move |progress| {
        let (bytes, password) = input.bytes(progress)?;
        let plain = match password {
            Some(p) => crate::pdf::secure::decrypt_bytes(&bytes, &p)?,
            None => bytes.as_ref().clone(),
        };
        let (docx, report) = crate::pdf::word_export::convert(&plain, &options, |label| progress.set(label))?;
        std::fs::write(&target, &docx).map_err(|e| anyhow::anyhow!("Could not save {}: {e}", target.display()))?;
        Ok(Box::new(move |app: &mut App| {
            app.history.add("PDF to Word", &target);
            let mut message = format!("Saved {} · {} page{}", target.display(), report.pages, if report.pages == 1 { "" } else { "s" });
            if report.tables > 0 {
                message.push_str(&format!(", {} table{}", report.tables, if report.tables == 1 { "" } else { "s" }));
            }
            if report.ocr_pages > 0 {
                message.push_str(&format!(", {} page(s) via OCR", report.ocr_pages));
            }
            if report.picture_pages > 0 && options.mode != WordMode::Visual {
                message.push_str(&format!(", {} page(s) kept as pictures", report.picture_pages));
            }
            message.push('.');
            app.notify_saved(message, target.clone());
            for w in report.warnings {
                app.notify(w, ToastKind::Info);
            }
        }) as Apply)
    });
    false
}

// -------------------------------------------------------------------------------------------------------
// Word to PDF

#[derive(Default)]
pub struct WordToPdfState {
    pub files: Vec<PathBuf>,
    pub add_to_workspace: bool,
}

fn word_to_pdf_dialog(ctx: &egui::Context, app: &mut App, s: &mut WordToPdfState) -> bool {
    let p = pal();
    let mut run = false;
    let mut cancel = false;
    let (_, close) = dialog(ctx, "word-to-pdf", "Create PDFs", "Word to PDF", 600.0, |ui| {
        widgets::dialog_intro(ui, Icon::Pdf, "Turn Word documents into PDFs", "Uses Microsoft Word when installed (exact layout), then LibreOffice, then PDF Studio's built-in renderer.");
        ui.add_space(10.0);
        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        if widgets::drop_zone(ui, Icon::FileText, "Drop .docx files here", "or click to choose", 100.0, hovering).clicked() {
            if let Some(files) = crate::ui::FileDialog::new().add_filter("Word document", &["docx"]).pick_files() {
                s.files.extend(files);
            }
        }
        s.files.dedup();
        let mut remove = None;
        for (i, f) in s.files.iter().enumerate() {
            ui.horizontal(|ui| {
                icons::icon(ui, Icon::FileText, 16.0, p.accent_text);
                ui.label(f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                widgets::right_row(ui, |ui| {
                    if widgets::icon_button_sized(ui, Icon::Close, "Remove", true, false, 22.0).clicked() {
                        remove = Some(i);
                    }
                });
            });
        }
        if let Some(i) = remove {
            s.files.remove(i);
        }
        ui.add_space(6.0);
        widgets::check_row(ui, &mut s.add_to_workspace, "Add to the page workspace instead of saving", "Combine the converted pages with other files before exporting.");
        widgets::footer(ui, |ui| {
            let label = if s.add_to_workspace { "Convert and add" } else { "Convert and save" };
            if widgets::button_ex(ui, Some(Icon::Pdf), label, Kind::Primary, !s.files.is_empty()).clicked() {
                run = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
    });
    if close || cancel {
        return false;
    }
    if !run {
        return true;
    }
    if s.add_to_workspace {
        let files = std::mem::take(&mut s.files);
        app.import_paths(ctx, files);
        return false;
    }
    let files = s.files.clone();
    let folder = if files.len() == 1 {
        None
    } else {
        match crate::ui::FileDialog::new().set_title("Choose where to save the PDFs").set_directory(files[0].parent().unwrap_or(Path::new("."))).pick_folder() {
            Some(d) => Some(d),
            None => return true,
        }
    };
    let single_target = if files.len() == 1 {
        let name = format!("{}.pdf", crate::util::file_stem(&files[0].to_string_lossy()));
        match save_dialog(&name, "pdf", "PDF document", Some(&files[0]), &app.prefs) {
            Some(t) => Some(t),
            None => return true,
        }
    } else {
        None
    };
    app.spawn(ctx, "Converting Word to PDF", move |progress| {
        let mut saved = Vec::new();
        let mut engines = Vec::new();
        for (i, file) in files.iter().enumerate() {
            let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            progress.step(format!("Converting {name}"), i, files.len());
            let bytes = std::fs::read(file)?;
            let (pdf, engine) = crate::pdf::word_import::convert_file(file, &bytes)?;
            let target = match (&single_target, &folder) {
                (Some(t), _) => t.clone(),
                (None, Some(dir)) => crate::util::unique_path(dir, &format!("{}.pdf", crate::util::file_stem(&name))),
                _ => unreachable!(),
            };
            std::fs::write(&target, pdf)?;
            engines.push(engine.label());
            saved.push(target);
        }
        Ok(Box::new(move |app: &mut App| {
            for path in &saved {
                app.history.add("Word to PDF", path);
            }
            let engine = engines.first().copied().unwrap_or("");
            if let Some(first) = saved.first() {
                app.notify_saved(format!("Saved {} PDF file{} (converted with {engine}).", saved.len(), if saved.len() == 1 { "" } else { "s" }), first.clone());
            }
        }) as Apply)
    });
    false
}

// -------------------------------------------------------------------------------------------------------
// Format converter

pub struct ConvertItem {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub gps: bool,
    pub result: Option<Result<(PathBuf, u64, u32, u32), String>>,
}

pub struct ConvertState {
    pub items: Vec<ConvertItem>,
    pub format: crate::imaging::OutFormat,
    pub max_side: u32,
    pub target: u64,
    pub quality: u8,
}

impl Default for ConvertState {
    fn default() -> Self {
        Self { items: Vec::new(), format: crate::imaging::OutFormat::Jpg, max_side: 0, target: 0, quality: 88 }
    }
}

impl ConvertState {
    pub fn add(&mut self, paths: &[PathBuf]) {
        for path in paths {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let ext = crate::util::extension(&name);
            if !crate::imaging::INPUT_EXTENSIONS.contains(&ext.as_str()) && !matches!(ext.as_str(), "heic" | "heif") {
                continue;
            }
            if self.items.iter().any(|i| i.path == *path) {
                continue;
            }
            let bytes = std::fs::read(path).unwrap_or_default();
            self.items.push(ConvertItem { path: path.clone(), name, size: bytes.len() as u64, gps: crate::imaging::has_location(&bytes), result: None });
        }
    }
}

fn convert_dialog(ctx: &egui::Context, app: &mut App, s: &mut ConvertState) -> bool {
    use crate::imaging::OutFormat;
    let p = pal();
    let mut run = false;
    let mut cancel = false;
    let (_, close) = dialog(ctx, "convert", "Images", "Format converter", 700.0, |ui| {
        widgets::dialog_intro(
            ui,
            Icon::Refresh,
            "Convert, resize and shrink images",
            "Convert between JPG, PNG, WebP and BMP, cap the size in pixels or bytes, and strip hidden metadata such as GPS location.",
        );
        ui.add_space(10.0);
        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        if widgets::drop_zone(ui, Icon::Image, "Drop images here", "PNG, JPG, WebP, BMP, GIF, TIFF · or click to choose", 96.0, hovering).clicked() {
            if let Some(files) = crate::ui::FileDialog::new().add_filter("Images", &crate::imaging::INPUT_EXTENSIONS).pick_files() {
                s.add(&files);
            }
        }
        if !s.items.is_empty() {
            ui.add_space(6.0);
            let mut remove = None;
            egui::Grid::new("convert-items").num_columns(4).spacing(vec2(12.0, 6.0)).striped(true).show(ui, |ui| {
                for (i, item) in s.items.iter().enumerate() {
                    ui.label(RichText::new(&item.name).font(theme::bold(12.5)));
                    ui.label(crate::util::format_bytes(item.size));
                    match &item.result {
                        None if item.gps => {
                            widgets::badge(ui, "Location data · will be removed", p.warning);
                        }
                        None => {
                            widgets::small(ui, "Ready");
                        }
                        Some(Ok((path, size, w, h))) => {
                            ui.horizontal(|ui| {
                                widgets::badge(ui, &format!("{} · {w}×{h}", crate::util::format_bytes(*size)), p.success);
                                if ui.link("Show").clicked() {
                                    crate::util::reveal(path);
                                }
                            });
                        }
                        Some(Err(e)) => {
                            ui.label(RichText::new(e).color(p.danger).size(12.0));
                        }
                    }
                    if widgets::icon_button_sized(ui, Icon::Close, "Remove", true, false, 22.0).clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                s.items.remove(i);
            }
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            widgets::field(ui, "Convert to", |ui| widgets::segmented(ui, &mut s.format, &OutFormat::ALL.map(|f| (f, f.label()))));
            ui.add_space(12.0);
            let sizes: Vec<(u32, String)> = [(0, "Original size"), (4096, "Up to 4096 px"), (2560, "Up to 2560 px"), (1920, "Up to 1920 px (Full HD)"), (1280, "Up to 1280 px"), (800, "Up to 800 px")]
                .iter()
                .map(|(v, l)| (*v, l.to_string()))
                .collect();
            widgets::field(ui, "Dimensions", |ui| widgets::select(ui, "conv-size", &mut s.max_side, &sizes, 190.0));
            ui.add_space(12.0);
            let targets: Vec<(u64, String)> = [
                (0u64, "No limit"),
                (100 * 1024, "Under 100 KB"),
                (250 * 1024, "Under 250 KB"),
                (500 * 1024, "Under 500 KB"),
                (1024 * 1024, "Under 1 MB"),
                (2 * 1024 * 1024, "Under 2 MB"),
                (5 * 1024 * 1024, "Under 5 MB"),
            ]
            .iter()
            .map(|(v, l)| (*v, l.to_string()))
            .collect();
            widgets::field(ui, "File size", |ui| widgets::select(ui, "conv-target", &mut s.target, &targets, 150.0));
        });
        if s.format == OutFormat::Jpg {
            widgets::field(ui, "JPG quality", |ui| ui.add(egui::Slider::new(&mut s.quality, 40..=100)));
        }
        if s.format == OutFormat::Webp && s.target > 0 {
            widgets::small(ui, "WebP output is lossless; size limits are met by reducing dimensions.");
        }
        widgets::small(ui, s.format.hint());
        widgets::footer(ui, |ui| {
            let n = s.items.iter().filter(|i| i.result.is_none()).count();
            if widgets::button_ex(ui, Some(Icon::Refresh), &format!("Convert {n} image{}", if n == 1 { "" } else { "s" }), Kind::Primary, n > 0).clicked() {
                run = true;
            }
            if widgets::plain(ui, "Close").clicked() {
                cancel = true;
            }
        });
    });
    if close || cancel {
        return false;
    }
    if !run {
        return true;
    }
    let todo: Vec<(usize, PathBuf, String)> = s.items.iter().enumerate().filter(|(_, i)| i.result.is_none()).map(|(n, i)| (n, i.path.clone(), i.name.clone())).collect();
    let start_dir = todo.first().and_then(|t| t.1.parent().map(|d| d.to_path_buf())).unwrap_or_else(crate::paths::documents_dir);
    let Some(folder) = crate::ui::FileDialog::new().set_title("Choose where to save the converted images").set_directory(start_dir).pick_folder() else { return true };
    let options = crate::imaging::ConvertOptions { format: s.format, max_side: s.max_side, target_bytes: s.target, quality: s.quality };
    app.spawn(ctx, "Converting images", move |progress| {
        let mut results = Vec::new();
        for (k, (index, path, name)) in todo.iter().enumerate() {
            progress.step(format!("Converting {name}"), k, todo.len());
            let result = std::fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| crate::imaging::convert(&bytes, name, &options).map_err(|e| e.to_string())).and_then(|converted| {
                let out_name = format!("{}.{}", crate::util::clean_stem(&crate::util::file_stem(name), "image"), options.format.ext());
                let target = crate::util::unique_path(&folder, &out_name);
                std::fs::write(&target, &converted.bytes).map_err(|e| e.to_string())?;
                if !converted.met_target {
                    return Ok((target, converted.bytes.len() as u64, converted.width, converted.height));
                }
                Ok((target, converted.bytes.len() as u64, converted.width, converted.height))
            });
            results.push((*index, result));
        }
        Ok(Box::new(move |app: &mut App| {
            let ok = results.iter().filter(|r| r.1.is_ok()).count();
            if let Some(Modal::ImageConvert(state)) = app.modal.as_mut() {
                for (index, result) in results {
                    if let Some(item) = state.items.get_mut(index) {
                        if let Ok((path, ..)) = &result {
                            app.history.add("Image conversion", path);
                        }
                        item.result = Some(result);
                    }
                }
            }
            app.notify_saved(format!("Converted {ok} image{} into {}.", if ok == 1 { "" } else { "s" }, folder.display()), folder.clone());
        }) as Apply)
    });
    true
}

// -------------------------------------------------------------------------------------------------------
// Image to text (OCR)

pub struct OcrState {
    pub name: String,
    pub image: Option<image::DynamicImage>,
    pub texture: Option<TextureHandle>,
    pub language: String,
    pub languages: Vec<String>,
    pub text: String,
    pub error: String,
}

impl OcrState {
    pub fn new(prefs: &Prefs) -> Self {
        let languages = crate::ocr::languages();
        let language = if languages.contains(&prefs.ocr_language) { prefs.ocr_language.clone() } else { languages.first().cloned().unwrap_or_else(|| "eng".into()) };
        Self { name: String::new(), image: None, texture: None, language, languages, text: String::new(), error: String::new() }
    }

    pub fn load(&mut self, path: &Path) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| crate::imaging::decode(&b, &name).map_err(|e| e.to_string())) {
            Ok(img) => {
                self.name = name;
                self.image = Some(img);
                self.texture = None;
                self.text.clear();
                self.error.clear();
            }
            Err(e) => self.error = e,
        }
    }
}

fn ocr_dialog(ctx: &egui::Context, app: &mut App, s: &mut OcrState) -> bool {
    let p = pal();
    let mut run = false;
    let mut cancel = false;
    if s.texture.is_none() {
        if let Some(img) = &s.image {
            let thumb = img.thumbnail(900, 900).to_rgba8();
            s.texture = Some(texture_of(ctx, "ocr-preview", &thumb));
        }
    }
    let (_, close) = dialog(ctx, "ocr", "Optical character recognition", "Image to text", 760.0, |ui| {
        widgets::dialog_intro(ui, Icon::ScanText, "Extract text from photos, screenshots and scans", "Recognition runs on this computer. Copy the text or save it as a .txt file.");
        ui.add_space(10.0);
        if s.languages.is_empty() {
            widgets::note(
                ui,
                Icon::Alert,
                "No text recognizer is available. Add a language with OCR in Windows settings, or install Tesseract OCR, then reopen this dialog.",
                p.warning,
            );
            ui.add_space(6.0);
        }
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            match &s.texture {
                Some(texture) => {
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 300.0), Sense::click());
                    ui.painter().rect_filled(rect, CornerRadius::same(10), p.canvas);
                    let size = texture.size_vec2();
                    let k = ((rect.width() - 12.0) / size.x).min((rect.height() - 12.0) / size.y);
                    ui.painter().image(texture.id(), Rect::from_center_size(rect.center(), size * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    widgets::small(ui, &s.name);
                    if response.on_hover_text("Choose a different image").clicked() {
                        if let Some(path) = crate::ui::FileDialog::new().add_filter("Images", &crate::imaging::INPUT_EXTENSIONS).pick_file() {
                            s.load(&path);
                        }
                    }
                }
                None => {
                    let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
                    if widgets::drop_zone(ui, Icon::Image, "Drop an image", "or click to choose", 300.0, hovering).clicked() {
                        if let Some(path) = crate::ui::FileDialog::new().add_filter("Images", &crate::imaging::INPUT_EXTENSIONS).pick_file() {
                            s.load(&path);
                        }
                    }
                }
            }
            if !s.languages.is_empty() {
                let options: Vec<(String, String)> = s
                    .languages
                    .iter()
                    .map(|l| (l.clone(), crate::ocr::language_label(l)))
                    .chain(s.languages.iter().filter(|l| *l != "eng" && s.languages.contains(&"eng".to_string())).map(|l| (format!("eng+{l}"), format!("English + {}", crate::ocr::language_label(l)))))
                    .collect();
                widgets::field(ui, "Language", |ui| widgets::select(ui, "ocr-lang", &mut s.language, &options, ui.available_width() - 8.0));
            }
            let ui = &mut cols[1];
            widgets::section_label(ui, "Recognized text");
            // Long results scroll inside the box so Copy and Save stay in view.
            ScrollArea::vertical().id_salt("ocr-text").max_height(300.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut s.text).desired_rows(16).desired_width(ui.available_width()).hint_text("The text appears here after recognition. You can edit it before copying."));
            });
            ui.horizontal(|ui| {
                if widgets::button_ex(ui, Some(Icon::Copy), "Copy", Kind::Secondary, !s.text.is_empty()).clicked() {
                    ui.ctx().copy_text(s.text.clone());
                    app.notify("Text copied to the clipboard.", ToastKind::Success);
                }
                if widgets::button_ex(ui, Some(Icon::Save), "Save .txt", Kind::Secondary, !s.text.is_empty()).clicked() {
                    let name = format!("{}.txt", crate::util::clean_stem(&crate::util::file_stem(&s.name), "recognized-text"));
                    if let Some(target) = crate::ui::FileDialog::new().set_file_name(&name).add_filter("Text", &["txt"]).save_file() {
                        match std::fs::write(&target, s.text.as_bytes()) {
                            Ok(()) => {
                                app.history.add("Image to text", &target);
                                app.notify_saved(format!("Saved {}.", target.display()), target);
                            }
                            Err(e) => app.notify(format!("Could not save: {e}"), ToastKind::Error),
                        }
                    }
                }
                widgets::small(ui, format!("{} words", s.text.split_whitespace().count()));
            });
        });
        if !s.error.is_empty() {
            ui.label(RichText::new(&s.error).color(p.danger));
        }
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, Some(Icon::ScanText), "Recognize text", Kind::Primary, s.image.is_some() && !s.languages.is_empty()).clicked() {
                run = true;
            }
            if widgets::plain(ui, "Close").clicked() {
                cancel = true;
            }
        });
    });
    if close || cancel {
        return false;
    }
    if run {
        if let Some(image) = s.image.clone() {
            let lang = s.language.clone();
            app.prefs.ocr_language = lang.split('+').next_back().unwrap_or("eng").to_string();
            app.spawn(ctx, "Recognizing text", move |progress| {
                progress.set("Reading the image");
                let text = crate::ocr::recognize(&image, &lang)?;
                Ok(Box::new(move |app: &mut App| {
                    if let Some(Modal::ImageText(state)) = app.modal.as_mut() {
                        state.error = if text.trim().is_empty() { "No text was found. Try a sharper image or another language.".into() } else { String::new() };
                        state.text = text;
                    }
                }) as Apply)
            });
        }
    }
    true
}

// -------------------------------------------------------------------------------------------------------
// Workspace overlays

pub struct TextOverlayState {
    pub text: String,
    pub size: f32,
    pub color: [u8; 3],
    pub x: f32,
    pub y: f32,
}

impl Default for TextOverlayState {
    fn default() -> Self {
        Self { text: String::new(), size: 18.0, color: [0x1d, 0x21, 0x30], x: 9.0, y: 15.0 }
    }
}

fn text_overlay_dialog(ctx: &egui::Context, app: &mut App, s: &mut TextOverlayState) -> bool {
    let mut apply = false;
    let mut cancel = false;
    let n = app.ws.selected.len().max(1);
    let (_, close) = dialog(ctx, "text-overlay", "Selected pages", "Add text", 520.0, |ui| {
        widgets::dialog_intro(ui, Icon::Type, "Stamp a line of text onto the selected pages", "For detailed editing with any font and position, open the file in Edit PDF.");
        ui.add_space(8.0);
        ui.add(egui::TextEdit::multiline(&mut s.text).desired_rows(3).desired_width(f32::INFINITY).hint_text("Text to add"));
        ui.horizontal(|ui| {
            ui.label("Size");
            ui.add(egui::DragValue::new(&mut s.size).range(6.0..=96.0).suffix(" pt"));
            ui.label("Colour");
            widgets::color_edit(ui, &mut s.color);
        });
        ui.horizontal(|ui| {
            ui.label("From left");
            ui.add(egui::Slider::new(&mut s.x, 0.0..=90.0).suffix("%"));
        });
        ui.horizontal(|ui| {
            ui.label("From top ");
            ui.add(egui::Slider::new(&mut s.y, 0.0..=95.0).suffix("%"));
        });
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, Some(Icon::Check), &format!("Add to {n} page{}", if n == 1 { "" } else { "s" }), Kind::Primary, !s.text.trim().is_empty()).clicked() {
                apply = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
    });
    if close || cancel {
        return false;
    }
    if apply {
        let count = app.ws.add_overlay_to_selected(PageOverlay::Text { text: s.text.trim().to_string(), x: s.x, y: s.y, size: s.size, color: s.color });
        app.notify(format!("Text added to {count} page{}.", if count == 1 { "" } else { "s" }), ToastKind::Success);
        return false;
    }
    true
}

fn cover_dialog(ctx: &egui::Context, app: &mut App, color: &mut [u8; 3]) -> bool {
    let p = pal();
    let mut apply = false;
    let mut cancel = false;
    let id = Id::unique("cover-geometry");
    let mut geo: [f32; 4] = ctx.data_mut(|d| *d.get_temp_mut_or(id, [9.0, 16.0, 36.0, 7.0]));
    let (_, close) = dialog(ctx, "cover", "Selected pages", "Add a cover block", 520.0, |ui| {
        widgets::dialog_intro(ui, Icon::Square, "Place a solid block on the selected pages", "Useful to hide a header or stamp area visually.");
        ui.add_space(6.0);
        widgets::note(ui, Icon::Alert, "A cover block is visual only — the text underneath is still in the PDF. It is not secure redaction.", p.warning);
        ui.horizontal(|ui| {
            ui.label("Colour");
            widgets::color_edit(ui, color);
        });
        for (label, i, max) in [("Left", 0usize, 100.0f32), ("Top", 1, 100.0), ("Width", 2, 100.0), ("Height", 3, 100.0)] {
            ui.horizontal(|ui| {
                ui.add_sized(vec2(50.0, 18.0), egui::Label::new(label));
                ui.add(egui::Slider::new(&mut geo[i], 0.0..=max).suffix("%"));
            });
        }
        widgets::footer(ui, |ui| {
            if widgets::primary(ui, Icon::Check, "Add block").clicked() {
                apply = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
    });
    ctx.data_mut(|d| d.insert_temp(id, geo));
    if close || cancel {
        return false;
    }
    if apply {
        let count = app.ws.add_overlay_to_selected(PageOverlay::Rect { x: geo[0], y: geo[1], w: geo[2], h: geo[3], color: *color });
        app.notify(format!("Cover block added to {count} page{}.", if count == 1 { "" } else { "s" }), ToastKind::Success);
        return false;
    }
    true
}

// -------------------------------------------------------------------------------------------------------
// Page preview

pub struct PreviewState {
    pub page_id: u64,
    pub zoom: f32,
    pub texture: Option<(u64, i32, TextureHandle)>,
}

fn preview_dialog(ctx: &egui::Context, app: &mut App, s: &mut PreviewState) -> bool {
    let p = pal();
    let Some(index) = app.ws.index_of(s.page_id) else { return false };
    let page = app.ws.pages[index].clone();
    let fresh = s.texture.as_ref().map(|(id, rot, _)| *id == page.id && *rot == page.rotation).unwrap_or(false);
    if !fresh {
        let source = page.source_id().and_then(|id| app.ws.source(id));
        if let Ok(img) = crate::pdf::render::workspace_thumbnail(source, &page.content, page.rotation, 1800) {
            s.texture = Some((page.id, page.rotation, texture_of(ctx, "preview", &img)));
        }
    }
    let screen = ctx.content_rect();
    let mut close = false;
    let mut nav: i64 = 0;
    egui::Modal::new(Id::unique("preview"))
        .frame(Frame::new().fill(p.canvas).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(12)))
        .backdrop_color(Color32::from_black_alpha(190))
        .show(ctx, |ui| {
            ui.set_width(screen.width() - 120.0);
            ui.set_height(screen.height() - 110.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Page {} of {} · {}", index + 1, app.ws.pages.len(), page.label)).font(theme::bold(14.0)));
                widgets::right_row(ui, |ui| {
                    if widgets::icon_button(ui, Icon::Close, "Close (Esc)", true).clicked() {
                        close = true;
                    }
                    if widgets::icon_button(ui, Icon::ZoomIn, "Zoom in", true).clicked() {
                        s.zoom = (s.zoom * 1.25).min(5.0);
                    }
                    ui.label(format!("{:.0}%", s.zoom * 100.0));
                    if widgets::icon_button(ui, Icon::ZoomOut, "Zoom out", true).clicked() {
                        s.zoom = (s.zoom / 1.25).max(0.25);
                    }
                    if widgets::icon_button(ui, Icon::Fit, "Fit", true).clicked() {
                        s.zoom = 1.0;
                    }
                    if widgets::icon_button(ui, Icon::RotateCw, "Rotate this page", true).clicked() {
                        app.ws.select_click(page.id, false, false);
                        app.ws.rotate_selected(90);
                    }
                    if widgets::icon_button(ui, Icon::ChevronRight, "Next page (→)", index + 1 < app.ws.pages.len()).clicked() {
                        nav = 1;
                    }
                    if widgets::icon_button(ui, Icon::ChevronLeft, "Previous page (←)", index > 0).clicked() {
                        nav = -1;
                    }
                });
            });
            ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                if let Some((_, _, texture)) = &s.texture {
                    let avail = ui.available_size();
                    let size = texture.size_vec2();
                    let fit = (avail.x / size.x).min(avail.y / size.y);
                    let display = size * fit * s.zoom;
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Image::new(texture).fit_to_exact_size(display));
                    });
                }
            });
        });
    ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) {
            close = true;
        }
        if i.key_pressed(egui::Key::ArrowRight) {
            nav = 1;
        }
        if i.key_pressed(egui::Key::ArrowLeft) {
            nav = -1;
        }
        let z = i.zoom_delta();
        if (z - 1.0).abs() > 0.001 {
            s.zoom = (s.zoom * z).clamp(0.25, 5.0);
        }
    });
    if nav != 0 {
        let next = (index as i64 + nav).clamp(0, app.ws.pages.len() as i64 - 1) as usize;
        s.page_id = app.ws.pages[next].id;
        app.ws.select_click(s.page_id, false, false);
        s.texture = None;
    }
    !close
}

// -------------------------------------------------------------------------------------------------------
// Prompts

pub struct PasswordState {
    pub pending: PendingPassword,
    pub password: String,
    pub error: String,
}

fn password_dialog(ctx: &egui::Context, app: &mut App, s: &mut PasswordState) -> bool {
    let p = pal();
    let mut unlock = false;
    let mut skip = false;
    let (_, close) = dialog(ctx, "password", "Protected document", "Enter the PDF password", 440.0, |ui| {
        widgets::dialog_intro(ui, Icon::Lock, &s.pending.name, "This PDF needs its open password before PDF Studio can read it. The password is only used on this computer.");
        ui.add_space(8.0);
        let r = widgets::password_input(ui, &mut s.password, "Password", ui.available_width());
        // Read Enter before re-focusing: asking for focus again hides that the field just gave it up.
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            unlock = true;
        }
        r.request_focus();
        if !s.error.is_empty() {
            ui.label(RichText::new(&s.error).color(p.danger));
        }
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, Some(Icon::Lock), "Unlock", Kind::Primary, !s.password.is_empty()).clicked() {
                unlock = true;
            }
            if widgets::plain(ui, "Skip this file").clicked() {
                skip = true;
            }
        });
    });
    if close || skip {
        return false;
    }
    if unlock && !s.password.is_empty() {
        let pending = PendingPassword { name: s.pending.name.clone(), path: s.pending.path.clone(), bytes: std::mem::take(&mut s.pending.bytes) };
        app.import_with_password(ctx, pending, s.password.clone());
        return false;
    }
    true
}

fn confirm_delete(ctx: &egui::Context, app: &mut App, count: usize) -> bool {
    let p = pal();
    let mut delete = false;
    let mut cancel = false;
    let mut dont_ask = false;
    let (_, close) = dialog(ctx, "confirm-delete", "", &format!("Delete {count} page{}?", if count == 1 { "" } else { "s" }), 420.0, |ui| {
        widgets::weak(ui, "The pages are removed from the workspace only — your original files are not changed. You can undo with Ctrl+Z.");
        ui.add_space(6.0);
        widgets::check_row(ui, &mut dont_ask, "Don't ask again", "");
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, Some(Icon::Trash), "Delete", Kind::Danger, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                delete = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
        let _ = p;
    });
    if dont_ask {
        app.prefs.confirm_delete = false;
        app.save_prefs();
    }
    if delete {
        let n = app.ws.delete_selected();
        app.notify(format!("Deleted {n} page{}. Press Ctrl+Z to undo.", if n == 1 { "" } else { "s" }), ToastKind::Info);
        return false;
    }
    !(close || cancel)
}

pub enum ConfirmAction {
    CloseEditor,
    ClosePhoto,
    Quit,
    ReplaceEditor { name: String, path: Option<PathBuf>, bytes: Arc<Vec<u8>>, password: Option<String> },
}

pub struct ConfirmState {
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub action: ConfirmAction,
}

impl ConfirmState {
    pub fn close_editor() -> Self {
        Self {
            title: "Discard unsaved PDF edits?".into(),
            body: "You have unsaved changes in Edit PDF. Close the tab and discard them?".into(),
            confirm: "Discard and close".into(),
            action: ConfirmAction::CloseEditor,
        }
    }
    pub fn close_photo() -> Self {
        Self {
            title: "Close Photo Editing?".into(),
            body: "The loaded photos and current edits will be discarded. Your original files stay unchanged.".into(),
            confirm: "Close".into(),
            action: ConfirmAction::ClosePhoto,
        }
    }
    pub fn quit_unsaved() -> Self {
        Self {
            title: "Quit with unsaved edits?".into(),
            body: "You have unsaved changes in Edit PDF. Quit PDF Studio and discard them?".into(),
            confirm: "Discard and quit".into(),
            action: ConfirmAction::Quit,
        }
    }
    pub fn replace_editor(name: String, path: Option<PathBuf>, bytes: Arc<Vec<u8>>, password: Option<String>) -> Self {
        Self {
            title: "Open another PDF in the editor?".into(),
            body: "The current document has unsaved edits. Open the new PDF and discard them?".into(),
            confirm: "Discard and open".into(),
            action: ConfirmAction::ReplaceEditor { name, path, bytes, password },
        }
    }
}

fn confirm_dialog(ctx: &egui::Context, app: &mut App, s: &mut ConfirmState) -> bool {
    let mut ok = false;
    let mut cancel = false;
    let (_, close) = dialog(ctx, "confirm", "", &s.title, 440.0, |ui| {
        widgets::weak(ui, &s.body);
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, None, &s.confirm, Kind::Danger, true).clicked() {
                ok = true;
            }
            if widgets::plain(ui, "Cancel").clicked() {
                cancel = true;
            }
        });
    });
    if ok {
        match std::mem::replace(&mut s.action, ConfirmAction::ClosePhoto) {
            ConfirmAction::CloseEditor => app.force_close_editor(),
            ConfirmAction::ClosePhoto => app.force_close_photo(),
            ConfirmAction::Quit => {
                app.allow_close = true;
                app.monitor.shutdown();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ConfirmAction::ReplaceEditor { name, path, bytes, password } => app.load_editor(ctx, name, path, bytes, password),
        }
        return false;
    }
    !(close || cancel)
}

// -------------------------------------------------------------------------------------------------------
// Review

#[derive(Default)]
pub struct ReviewState {
    pub rating: u8,
    pub hover: u8,
    pub name: String,
    pub message: String,
    pub status: String,
    pub reply: Option<Receiver<Result<String, String>>>,
    pub sent: bool,
}

fn review_dialog(ctx: &egui::Context, app: &mut App, s: &mut ReviewState) -> bool {
    let p = pal();
    let mut submit = false;
    let mut later = false;
    let mut never = false;
    if let Some(rx) = &s.reply {
        if let Ok(result) = rx.try_recv() {
            s.status = result.unwrap_or_else(|e| e);
            s.sent = true;
            s.reply = None;
        }
    }
    let (_, close) = dialog(ctx, "review", "Your feedback", "Rate PDF Studio", 480.0, |ui| {
        if s.sent {
            ui.vertical_centered(|ui| {
                icons::icon(ui, Icon::StarFilled, 44.0, p.warning);
                ui.label(RichText::new(&s.status).font(theme::bold(15.0)));
                widgets::weak(ui, "It helps the IT team decide what to improve next.");
            });
            widgets::footer(ui, |ui| {
                if widgets::primary(ui, Icon::Check, "Done").clicked() {
                    later = true;
                }
            });
            return;
        }
        widgets::weak(ui, "How is PDF Studio working for you? Your rating and comment go to the IT team through the Monitor.");
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 5.0 * 46.0) / 2.0);
            let mut hover = 0;
            for star in 1..=5u8 {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
                if response.hovered() {
                    hover = star;
                }
                let lit = star <= if s.hover > 0 { s.hover } else { s.rating };
                icons::paint(ui.painter(), rect.shrink(4.0), if lit { Icon::StarFilled } else { Icon::Star }, if lit { Color32::from_rgb(0xf2, 0xb1, 0x2c) } else { p.weak.gamma_multiply(0.6) });
                if response.clicked() {
                    s.rating = star;
                }
            }
            s.hover = hover;
        });
        let caption = ["Tap a star to rate", "Needs a lot of work", "Could be better", "It's okay", "Works well", "Love it!"][(if s.hover > 0 { s.hover } else { s.rating }) as usize];
        ui.vertical_centered(|ui| widgets::small(ui, caption));
        ui.add_space(8.0);
        widgets::field(ui, "Your name (optional)", |ui| widgets::text_input(ui, &mut s.name, &format!("Defaults to this computer's name ({})", monitor::hostname()), ui.available_width()));
        widgets::field(ui, "Comments (optional)", |ui| {
            ui.add(egui::TextEdit::multiline(&mut s.message).desired_rows(4).desired_width(f32::INFINITY).char_limit(1500).hint_text("What do you like? What should be improved?"))
        });
        if !s.status.is_empty() {
            widgets::small(ui, &s.status);
        }
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, Some(Icon::Check), if s.reply.is_some() { "Sending…" } else { "Submit review" }, Kind::Primary, s.rating > 0 && s.reply.is_none()).clicked() {
                submit = true;
            }
            if widgets::plain(ui, "Not now").clicked() {
                later = true;
            }
            if widgets::button_ex(ui, None, "Don't ask again", Kind::Ghost, true).clicked() {
                never = true;
            }
        });
    });
    if submit {
        let (tx, rx) = std::sync::mpsc::channel();
        app.monitor.send(Command::SubmitReview { rating: s.rating, name: s.name.clone(), message: s.message.clone(), reply: tx });
        s.reply = Some(rx);
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
    if s.reply.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
    if never {
        app.monitor.send(Command::ReviewDecline { never: true });
        return false;
    }
    if later || close {
        if !s.sent {
            app.monitor.send(Command::ReviewDecline { never: false });
        }
        return false;
    }
    true
}

// -------------------------------------------------------------------------------------------------------
// Guide, about, shortcuts, update

const GUIDE: [(Icon, &str, &str, Mode); 8] = [
    (Icon::Wand, "Welcome to PDF Studio", "This quick tour shows where everything is. Use Next or the arrow keys to move along; press F1 any time to see it again.", Mode::Home),
    (Icon::Menu, "Move around with the sidebar", "Overview, Page workspace, Edit PDF, Convert files, Recent sources and Settings live in the sidebar. Ctrl+1 … Ctrl+5 jump between them.", Mode::Home),
    (
        Icon::FolderOpen,
        "Open your files",
        "Choose Open documents (Ctrl+O) or drag files anywhere into the window. PDFs, images (PNG, JPG, WebP, BMP, GIF, TIFF) and Word files are supported, and you can mix several.",
        Mode::Home,
    ),
    (Icon::Grid, "Pick a common task", "The cards on Overview start the most common jobs: editing, merging, converting, compressing and photo tools.", Mode::Home),
    (
        Icon::Layers,
        "Arrange pages",
        "In the page workspace click a page to select it, Ctrl-click for several, Shift-click for a range, and drag to reorder. The toolbar rotates, duplicates, deletes and adds text or blank pages.",
        Mode::Workspace,
    ),
    (
        Icon::FilePen,
        "Edit PDF content",
        "Edit PDF opens in its own tab. Click existing text to change it, move or delete existing images, add text, images and signatures, highlight, draw and stamp — then Save As.",
        Mode::Workspace,
    ),
    (
        Icon::Download,
        "Export when you're ready",
        "Merge & export PDF (Ctrl+S) saves the pages in order with paper size, watermark, page numbers, optimization and optional AES-256 password protection.",
        Mode::Workspace,
    ),
    (Icon::Wand, "Convert and split", "Convert files turns PDFs into Word or images, Word and images into PDFs, splits documents and converts photo formats.", Mode::Convert),
];

fn guide_dialog(ctx: &egui::Context, app: &mut App, step: &mut usize) -> bool {
    let p = pal();
    let (icon, title, body, mode) = GUIDE[*step];
    if app.mode != mode && !matches!(app.mode, Mode::Edit | Mode::Photo) {
        app.set_mode(mode);
    }
    let mut finish = false;
    let mut hide = app.prefs.hide_guide;
    let (_, close) = dialog(ctx, "guide", &format!("Step {} of {}", *step + 1, GUIDE.len()), title, 500.0, |ui| {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(16), p.accent_soft);
            icons::paint(ui.painter(), rect.shrink(14.0), icon, p.accent_text);
            ui.add(egui::Label::new(RichText::new(body).size(13.5)).wrap());
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            for i in 0..GUIDE.len() {
                let (r, _) = ui.allocate_exact_size(vec2(if i == *step { 22.0 } else { 8.0 }, 8.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(4), if i == *step { p.accent } else { p.border });
            }
        });
        ui.add_space(6.0);
        widgets::check_row(ui, &mut hide, "Don't show the tour at startup", "");
        widgets::footer(ui, |ui| {
            let last = *step + 1 == GUIDE.len();
            if widgets::primary(ui, if last { Icon::Check } else { Icon::ChevronRight }, if last { "Finish" } else { "Next" }).clicked() || ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                if last {
                    finish = true;
                } else {
                    *step += 1;
                }
            }
            if *step > 0 && (widgets::plain(ui, "Back").clicked() || ui.input(|i| i.key_pressed(egui::Key::ArrowLeft))) {
                *step -= 1;
            }
            if widgets::button_ex(ui, None, "Skip tour", Kind::Ghost, true).clicked() {
                finish = true;
            }
        });
    });
    if hide != app.prefs.hide_guide {
        app.prefs.hide_guide = hide;
        app.save_prefs();
    }
    if finish || close {
        if app.mode != Mode::Edit && app.mode != Mode::Photo {
            app.set_mode(Mode::Home);
        }
        return false;
    }
    true
}

fn about_dialog(ctx: &egui::Context, app: &mut App) -> bool {
    let p = pal();
    let mut rate = false;
    let (_, close) = dialog(ctx, "about", "", "About PDF Studio", 560.0, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&app.logos.app).fit_to_exact_size(Vec2::splat(64.0)));
            ui.vertical(|ui| {
                ui.label(RichText::new("PDF Studio").font(theme::bold(22.0)));
                widgets::weak(ui, format!("Version {} · Rust edition for Windows", env!("CARGO_PKG_VERSION")));
                widgets::small(ui, "Native Rust app · egui interface · PDFium engine");
            });
        });
        ui.add_space(10.0);
        widgets::weak(
            ui,
            "A local-first PDF workspace for store operations: organize and merge pages, edit PDF content, convert between PDF, Word and images, compress files, and edit photos — all on this computer, without uploading documents.",
        );
        ui.add_space(8.0);
        for (icon, text) in [
            (Icon::Layers, "Merge, reorder, rotate, split and export with watermarks, page numbers and AES-256 passwords"),
            (Icon::FilePen, "Edit existing text and images, add text, signatures, highlights, shapes, stamps and notes"),
            (Icon::FileText, "PDF to Word with native tables, Word to PDF, PDF to images, OCR"),
            (Icon::Archive, "Image-aware compression to a % or MB target, verified after every run"),
            (Icon::Shield, "Local processing only · verified updates from the IT Monitor"),
        ] {
            ui.horizontal(|ui| {
                icons::icon(ui, icon, 16.0, p.accent_text);
                ui.add(egui::Label::new(RichText::new(text).size(12.5)).wrap());
            });
        }
        ui.add_space(12.0);
        Frame::new().fill(p.surface2).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::small(ui, "Designed & developed by");
                    ui.label(RichText::new("Jessie Albert Regualos").font(egui::FontId::new(20.0, egui::FontFamily::Name(theme::PDF_SERIF.into()))).italics().color(p.accent_text));
                    widgets::small(ui, "IT · Robinsons Supermarket Corporation, Cagayan de Oro");
                });
                widgets::right_row(ui, |ui| {
                    let logo = if app.dark { &app.logos.itrs_dark } else { &app.logos.itrs_light };
                    let size = logo.size_vec2();
                    ui.add(egui::Image::new(logo).fit_to_exact_size(vec2(90.0, 90.0 * size.y / size.x.max(1.0))));
                });
            });
        });
        widgets::footer(ui, |ui| {
            if widgets::secondary(ui, Icon::Star, "Rate PDF Studio").clicked() {
                rate = true;
            }
        });
    });
    if rate {
        app.modal = Some(Modal::Review(ReviewState::default()));
        return false;
    }
    !close
}

fn shortcuts_dialog(ctx: &egui::Context) -> bool {
    let groups: [(&str, &[(&str, &str)]); 3] = [
        (
            "Everywhere",
            &[("Ctrl+O", "Open documents"), ("Ctrl+1 – 5", "Overview, Workspace, Convert, Recent, Settings"), ("Ctrl+B", "Show or collapse the sidebar"), ("F1", "Quick tour"), ("Esc", "Close dialog / clear selection")],
        ),
        (
            "Page workspace",
            &[
                ("Ctrl+S", "Merge & export PDF"),
                ("Ctrl+Shift+S", "Export selected pages"),
                ("Ctrl+Z / Ctrl+Y", "Undo / redo"),
                ("R / Shift+R", "Rotate right / left"),
                ("Ctrl+D", "Duplicate"),
                ("Delete", "Delete pages"),
                ("Ctrl+A / Ctrl+Shift+A", "Select all / none"),
                ("Ctrl+I", "Invert selection"),
                ("Ctrl+Shift+N", "Insert blank page"),
                ("Ctrl+F", "Search pages"),
                ("Ctrl+Arrows", "Move selected pages"),
                ("Ctrl+Home / Ctrl+End", "Move to start / end"),
                ("Arrows / Shift+Arrows", "Change / extend selection"),
                ("Space / Enter", "Toggle / preview page"),
            ],
        ),
        (
            "Edit PDF",
            &[
                ("V / T / I", "Edit, Add text, Add image"),
                ("Ctrl+Z / Ctrl+Y", "Undo / redo"),
                ("Ctrl+S", "Save as"),
                ("Ctrl+D", "Duplicate item"),
                ("Delete", "Delete item"),
                ("Arrows", "Nudge (Shift = 10 pt)"),
                ("Ctrl+Plus / Ctrl+Minus", "Zoom"),
                ("PgUp / PgDn", "Previous / next page"),
            ],
        ),
    ];
    let (_, close) = dialog(ctx, "shortcuts", "", "Keyboard shortcuts", 560.0, |ui| {
        for (title, rows) in groups {
            widgets::section_label(ui, title);
            egui::Grid::new(title).num_columns(2).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                for (keys, what) in rows {
                    widgets::keycap(ui, keys);
                    ui.label(*what);
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
        }
    });
    !close
}

fn update_dialog(ctx: &egui::Context, app: &mut App) -> bool {
    let p = pal();
    let snapshot = app.monitor.snapshot();
    let Some(ready) = snapshot.ready.clone() else { return false };
    let mut now = false;
    let mut later = false;
    let (_, close) = dialog(ctx, "update", "Update ready", &format!("PDF Studio {} is ready to install", ready.version), 520.0, |ui| {
        widgets::dialog_intro(
            ui,
            Icon::Download,
            "Downloaded and verified",
            &format!("You're on {}. The new version was verified with its SHA-256 checksum. Installing restarts PDF Studio.", env!("CARGO_PKG_VERSION")),
        );
        if !ready.notes.trim().is_empty() {
            ui.add_space(8.0);
            widgets::section_label(ui, "What's new");
            Frame::new().fill(p.surface2).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(10)).show(ui, |ui| {
                ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    ui.label(RichText::new(ready.notes.trim()).size(12.5));
                });
            });
        }
        if app.editor.as_ref().map(|e| e.dirty).unwrap_or(false) {
            widgets::note(ui, Icon::Alert, "Save your Edit PDF changes first — installing closes the app.", p.warning);
        }
        widgets::footer(ui, |ui| {
            if widgets::primary(ui, Icon::Refresh, "Update now").clicked() {
                now = true;
            }
            if widgets::plain(ui, "Later").clicked() {
                later = true;
            }
        });
    });
    if now {
        match monitor::apply_update(&ready) {
            Ok(()) => {
                app.allow_close = true;
                app.monitor.shutdown();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => app.notify(e, ToastKind::Error),
        }
        return false;
    }
    !(close || later)
}

pub fn pick_kind_label(kind: PickKind) -> &'static str {
    match kind {
        PickKind::Any => "documents",
        PickKind::Pdf => "PDF",
        PickKind::Images => "images",
        PickKind::Word => "Word files",
    }
}

#[allow(dead_code)]
fn source_is_pdf(app: &App, id: u64) -> bool {
    app.ws.source(id).map(|s| s.kind == SourceKind::Pdf).unwrap_or(false)
}
