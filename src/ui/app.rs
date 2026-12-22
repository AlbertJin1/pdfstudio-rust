//! Application shell: state, layout (title tabs, sidebar, views), file import, jobs, toasts and shortcuts.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Align, Align2, Color32, CornerRadius, Frame, Key, Layout, Margin, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};

use super::editor::Editor;
use super::icons::{self, Icon};
use super::jobs::{Apply, Job};
use super::modals::{self, Modal};
use super::photo::PhotoEditor;
use super::theme::{self, pal};
use super::thumbs::Thumbs;
use super::{shell, views, widgets};
use crate::prefs::Prefs;
use crate::services::history::History;
use crate::services::monitor::{Command, Monitor};
use crate::workspace::{Page, Source, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Home,
    Workspace,
    Convert,
    History,
    Settings,
    Edit,
    Photo,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Home => "Overview",
            Mode::Workspace => "Page workspace",
            Mode::Convert => "Convert files",
            Mode::History => "Recent sources",
            Mode::Settings => "Settings",
            Mode::Edit => "Edit PDF",
            Mode::Photo => "Photo Editing",
        }
    }
    pub fn icon(self) -> Icon {
        match self {
            Mode::Home => Icon::Home,
            Mode::Workspace => Icon::Layers,
            Mode::Convert => Icon::Wand,
            Mode::History => Icon::History,
            Mode::Settings => Icon::Settings,
            Mode::Edit => Icon::FilePen,
            Mode::Photo => Icon::Crop,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub until: Instant,
    pub action: Option<(String, PathBuf)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Workspace,
    Export,
    Privacy,
    Updates,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickKind {
    Any,
    Pdf,
    Images,
    Word,
}

pub struct PendingPassword {
    pub name: String,
    pub path: Option<PathBuf>,
    pub bytes: Vec<u8>,
}

/// Remembered "Merge & export" choices for this session.
#[derive(Clone)]
pub struct ExportSettings {
    pub title: String,
    pub author: String,
    pub page_numbers: bool,
    pub watermark_mode: usize,
    pub watermark_custom: String,
    pub watermark_opacity: f32,
    pub watermark_angle: f32,
    pub watermark_color: [u8; 3],
    pub paper: crate::pdf::compose::PaperSize,
    pub compression: usize,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            title: String::new(),
            author: "PDF Studio".into(),
            page_numbers: false,
            watermark_mode: 0,
            watermark_custom: String::new(),
            watermark_opacity: 32.0,
            watermark_angle: 35.0,
            watermark_color: [0x62, 0x6b, 0x7c],
            paper: crate::pdf::compose::PaperSize::Original,
            compression: 1,
        }
    }
}

pub struct DragPages {
    pub ids: Vec<u64>,
    pub insert_at: Option<usize>,
}

pub struct Logos {
    pub app: TextureHandle,
    pub rsc_light: TextureHandle,
    pub rsc_dark: TextureHandle,
    pub itrs_light: TextureHandle,
    pub itrs_dark: TextureHandle,
}

fn texture_from_png(ctx: &egui::Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let image = image::load_from_memory(bytes).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let color = egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw());
    ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
}

pub struct App {
    pub prefs: Prefs,
    pub dark: bool,
    pub ws: Workspace,
    pub mode: Mode,
    pub main_mode: Mode,
    pub editor: Option<Box<Editor>>,
    pub photo: Option<Box<PhotoEditor>>,
    pub modal: Option<Modal>,
    pub toasts: Vec<Toast>,
    pub job: Option<Job>,
    pub thumbs: Thumbs,
    pub monitor: Monitor,
    pub history: History,
    pub settings_tab: SettingsTab,
    pub passwords: VecDeque<PendingPassword>,
    pub drag: Option<DragPages>,
    pub logos: Logos,
    pub export: ExportSettings,
    pub search_focus: bool,
    /// Number of cards per row in the page grid, for keyboard navigation.
    pub grid_columns: usize,
    /// The moving end of a Shift+arrow range (the active page stays the anchor).
    range_cursor: Option<u64>,
    /// Page the grid should scroll into view (keyboard navigation, sidebar documents).
    pub scroll_to_page: Option<u64>,
    pub allow_close: bool,
    pub started: Instant,
    guide_checked: bool,
    review_prompted: bool,
    update_prompted: Option<String>,
    #[cfg(feature = "uidriver")]
    pub driver: Option<super::driver::Driver>,
    last_theme: Option<(bool, crate::prefs::Accent, crate::prefs::FontScale, crate::prefs::Density, bool, bool)>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        egui_extras::install_image_loaders(ctx);
        theme::install_fonts(ctx);
        let prefs = Prefs::load();
        let dark = theme::is_dark(&prefs, ctx);
        theme::apply(ctx, &prefs, dark);
        let logos = Logos {
            app: texture_from_png(ctx, "logo", include_bytes!("../../assets/pdf-studio-256.png")),
            rsc_light: texture_from_png(ctx, "rsc", include_bytes!("../../assets/rsc-logo.png")),
            rsc_dark: texture_from_png(ctx, "rsc-dark", include_bytes!("../../assets/rsc-logo-dark.png")),
            itrs_light: texture_from_png(ctx, "itrs", include_bytes!("../../assets/itrs-dark.png")),
            itrs_dark: texture_from_png(ctx, "itrs-dark", include_bytes!("../../assets/itrs-white.png")),
        };
        let mut app = Self {
            prefs,
            dark,
            ws: Workspace::default(),
            mode: Mode::Home,
            main_mode: Mode::Home,
            editor: None,
            photo: None,
            modal: None,
            toasts: Vec::new(),
            job: None,
            thumbs: Thumbs::new(ctx),
            monitor: Monitor::start(ctx.clone()),
            history: History::load(),
            settings_tab: SettingsTab::Appearance,
            passwords: VecDeque::new(),
            drag: None,
            logos,
            export: ExportSettings::default(),
            search_focus: false,
            grid_columns: 1,
            range_cursor: None,
            scroll_to_page: None,
            allow_close: false,
            started: Instant::now(),
            guide_checked: false,
            review_prompted: false,
            update_prompted: None,
            #[cfg(feature = "uidriver")]
            driver: super::driver::Driver::from_env().inspect(|_| super::driver::Driver::heartbeat(cc.egui_ctx.clone())),
            last_theme: None,
        };
        if !crate::engine::is_available() {
            let error = crate::engine::pdfium().err().map(|e| e.to_string()).unwrap_or_default();
            app.notify(format!("The PDF engine could not start: {error}"), ToastKind::Error);
        }
        // Files passed on the command line ("Open with PDF Studio"). `--photo` opens images in Photo Editing,
        // `--edit` opens a PDF in Edit PDF.
        let raw: Vec<String> = std::env::args().skip(1).collect();
        let photo_mode = raw.iter().any(|a| a == "--photo");
        let edit_mode = raw.iter().any(|a| a == "--edit");
        let args: Vec<PathBuf> = raw.iter().filter(|a| !a.starts_with("--")).map(PathBuf::from).filter(|p| p.is_file()).collect();
        if photo_mode {
            let mut photo = PhotoEditor::default();
            photo.add_paths(&args);
            app.photo = Some(Box::new(photo));
            app.mode = Mode::Photo;
        } else if edit_mode {
            if let Some(path) = args.first() {
                if let Ok(bytes) = std::fs::read(path) {
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    app.load_editor(ctx, name, Some(path.clone()), Arc::new(bytes), None);
                }
            }
        } else if !args.is_empty() {
            app.import_paths(ctx, args);
        }
        app
    }

    // ---------------------------------------------------------------------------------------------------
    // Notifications and jobs

    pub fn notify(&mut self, text: impl Into<String>, kind: ToastKind) {
        let text = text.into();
        let secs = match kind {
            ToastKind::Error => 8,
            _ => 4,
        };
        self.toasts.retain(|t| t.text != text);
        self.toasts.push(Toast { text, kind, until: Instant::now() + Duration::from_secs(secs), action: None });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    /// Success toast with an "Open" action for a produced file or folder.
    pub fn notify_saved(&mut self, text: impl Into<String>, path: PathBuf) {
        self.toasts.push(Toast { text: text.into(), kind: ToastKind::Success, until: Instant::now() + Duration::from_secs(7), action: Some(("Show".into(), path)) });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn locked(&self) -> bool {
        self.monitor.snapshot().access.locked
    }

    pub fn spawn<F>(&mut self, ctx: &egui::Context, title: &str, work: F)
    where
        F: FnOnce(&super::jobs::Progress) -> anyhow::Result<Apply> + Send + 'static,
    {
        if self.job.is_some() {
            self.notify("Please wait for the current task to finish.", ToastKind::Info);
            return;
        }
        self.job = Some(Job::spawn(ctx, title, work));
    }

    fn poll_job(&mut self) {
        let finished = self.job.as_ref().and_then(|j| j.poll());
        if let Some(result) = finished {
            self.job = None;
            match result {
                Ok(apply) => apply(self),
                Err(error) => {
                    let message = if error.contains(crate::engine::PASSWORD_REQUIRED) { "This PDF is password protected.".to_string() } else { error };
                    self.notify(message, ToastKind::Error);
                }
            }
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if self.locked() {
            return;
        }
        match mode {
            Mode::Edit => {
                if self.editor.is_none() {
                    self.editor = Some(Box::new(Editor::empty()));
                }
            }
            Mode::Photo => {
                if self.photo.is_none() {
                    self.photo = Some(Box::new(PhotoEditor::default()));
                }
            }
            other => self.main_mode = other,
        }
        self.mode = mode;
    }

    pub fn save_prefs(&mut self) {
        self.prefs.save();
    }

    // ---------------------------------------------------------------------------------------------------
    // File import

    pub fn pick_files(&mut self, ctx: &egui::Context, kind: PickKind) {
        if self.locked() || self.busy() {
            return;
        }
        let dialog = crate::ui::FileDialog::new().set_title("Open documents");
        let dialog = match kind {
            PickKind::Any => dialog
                .add_filter("Documents and images", &["pdf", "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "docx"])
                .add_filter("PDF", &["pdf"])
                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"])
                .add_filter("Word", &["docx"]),
            PickKind::Pdf => dialog.add_filter("PDF", &["pdf"]),
            PickKind::Images => dialog.add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"]),
            PickKind::Word => dialog.add_filter("Word document", &["docx"]),
        };
        if let Some(paths) = dialog.pick_files() {
            self.import_paths(ctx, paths);
        }
    }

    /// Reads, probes and (for Word files) converts the given files in the background, then adds them.
    pub fn import_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let count = paths.len();
        self.spawn(ctx, if count == 1 { "Opening document" } else { "Opening documents" }, move |progress| {
            let mut added: Vec<(Source, Vec<Page>)> = Vec::new();
            let mut needs_password: Vec<PendingPassword> = Vec::new();
            let mut errors: Vec<String> = Vec::new();
            for (i, path) in paths.iter().enumerate() {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "document".into());
                progress.step(format!("Reading {name}"), i, count);
                let bytes = match std::fs::read(path) {
                    Ok(b) => b,
                    Err(e) => {
                        errors.push(format!("{name}: {e}"));
                        continue;
                    }
                };
                let ext = crate::util::extension(&name);
                if ext == "docx" {
                    progress.set(format!("Converting {name} to PDF"));
                    match crate::pdf::word_import::convert_file(path, &bytes) {
                        Ok((pdf, engine)) => {
                            let pdf_name = format!("{}.pdf", crate::util::file_stem(&name));
                            match crate::workspace::import_bytes(&pdf_name, None, pdf, None) {
                                Ok((mut source, pages)) => {
                                    source.converted_from = Some(format!("{name} · {}", engine.label()));
                                    added.push((source, pages));
                                }
                                Err(e) => errors.push(format!("{name}: {e}")),
                            }
                        }
                        Err(e) => errors.push(format!("{name}: {e}")),
                    }
                    continue;
                }
                if !(ext == "pdf" || crate::imaging::INPUT_EXTENSIONS.contains(&ext.as_str()) || bytes.starts_with(b"%PDF")) {
                    errors.push(format!("{name}: this file type is not supported."));
                    continue;
                }
                match crate::workspace::import_bytes(&name, Some(path.clone()), bytes.clone(), None) {
                    Ok(result) => added.push(result),
                    Err(e) if crate::engine::is_password_error(&e) => needs_password.push(PendingPassword { name, path: Some(path.clone()), bytes }),
                    Err(e) => errors.push(format!("{name}: {e}")),
                }
            }
            Ok(Box::new(move |app: &mut App| {
                let pages: usize = added.iter().map(|(_, p)| p.len()).sum();
                let files = added.len();
                for (source, pages) in added {
                    app.ws.add(source, pages);
                }
                if files > 0 {
                    app.notify(format!("Added {files} file{} · {pages} page{}.", if files == 1 { "" } else { "s" }, if pages == 1 { "" } else { "s" }), ToastKind::Success);
                    if matches!(app.mode, Mode::Home | Mode::History | Mode::Convert | Mode::Settings) {
                        app.set_mode(Mode::Workspace);
                    }
                }
                for e in errors {
                    app.notify(e, ToastKind::Error);
                }
                app.passwords.extend(needs_password);
            }) as Apply)
        });
    }

    pub fn import_with_password(&mut self, ctx: &egui::Context, pending: PendingPassword, password: String) {
        self.spawn(ctx, "Unlocking PDF", move |_| {
            let result = crate::workspace::import_bytes(&pending.name, pending.path.clone(), pending.bytes.clone(), Some(password));
            Ok(Box::new(move |app: &mut App| match result {
                Ok((source, pages)) => {
                    let n = pages.len();
                    app.ws.add(source, pages);
                    app.notify(format!("Unlocked {} · {n} pages added.", pending.name), ToastKind::Success);
                    if app.mode == Mode::Home {
                        app.set_mode(Mode::Workspace);
                    }
                }
                Err(e) => {
                    let wrong = crate::engine::is_password_error(&e);
                    app.modal = Some(Modal::Password(modals::PasswordState { pending, password: String::new(), error: if wrong { "That password is not correct.".into() } else { e.to_string() } }));
                }
            }) as Apply)
        });
    }

    /// Opens a PDF in the Edit PDF tab (loads it in the background).
    pub fn open_in_editor(&mut self, ctx: &egui::Context, name: String, path: Option<PathBuf>, bytes: Arc<Vec<u8>>, password: Option<String>) {
        if let Some(editor) = &self.editor {
            if editor.dirty && editor.is_open() {
                self.modal = Some(Modal::Confirm(modals::ConfirmState::replace_editor(name, path, bytes, password)));
                return;
            }
        }
        self.load_editor(ctx, name, path, bytes, password);
    }

    pub fn load_editor(&mut self, ctx: &egui::Context, name: String, path: Option<PathBuf>, bytes: Arc<Vec<u8>>, password: Option<String>) {
        self.spawn(ctx, "Opening PDF in the editor", move |_| {
            let loaded = Editor::load(name, path, bytes, password);
            Ok(Box::new(move |app: &mut App| match loaded {
                Ok(editor) => {
                    app.editor = Some(Box::new(editor));
                    app.mode = Mode::Edit;
                }
                Err(e) => app.notify(format!("{e:#}"), ToastKind::Error),
            }) as Apply)
        });
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if dropped.is_empty() || self.locked() {
            return;
        }
        // Dialogs and editors that accept files take them first.
        if let Some(modal) = self.modal.as_mut() {
            if modal.accept_files(&dropped) {
                return;
            }
        }
        if self.mode == Mode::Photo {
            if let Some(photo) = self.photo.as_mut() {
                photo.add_paths(&dropped);
                return;
            }
        }
        if self.mode == Mode::Edit {
            if let Some(pdf) = dropped.iter().find(|p| crate::util::extension(&p.to_string_lossy()) == "pdf") {
                if let Ok(bytes) = std::fs::read(pdf) {
                    let name = pdf.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    self.open_in_editor(ctx, name, Some(pdf.clone()), Arc::new(bytes), None);
                }
                return;
            }
        }
        self.import_paths(ctx, dropped);
    }

    // ---------------------------------------------------------------------------------------------------
    // Shortcuts

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() || self.busy() || self.locked() {
            return;
        }
        let editing_text = ctx.memory(|m| m.focused().is_some()) && ctx.egui_wants_keyboard_input();
        let pressed = |key: Key, mods: Modifiers| ctx.input_mut(|i| i.consume_key(mods, key));
        if pressed(Key::O, Modifiers::COMMAND) {
            self.pick_files(ctx, PickKind::Any);
        }
        if pressed(Key::F1, Modifiers::NONE) {
            self.modal = Some(Modal::Guide(0));
        }
        if matches!(self.mode, Mode::Edit | Mode::Photo) {
            return;
        }
        for (key, mode) in [(Key::Num1, Mode::Home), (Key::Num2, Mode::Workspace), (Key::Num3, Mode::Convert), (Key::Num4, Mode::History), (Key::Num5, Mode::Settings)] {
            if pressed(key, Modifiers::COMMAND) {
                self.set_mode(mode);
            }
        }
        if !editing_text && pressed(Key::B, Modifiers::COMMAND) {
            self.prefs.sidebar_collapsed = !self.prefs.sidebar_collapsed;
            self.save_prefs();
        }
        // Save/export works from every page of the main tab.
        if pressed(Key::S, Modifiers::COMMAND | Modifiers::SHIFT) && !self.ws.selected.is_empty() {
            self.modal = Some(Modal::Export(modals::ExportState::new(&self.export, true)));
        }
        if pressed(Key::S, Modifiers::COMMAND) && !self.ws.pages.is_empty() {
            self.modal = Some(Modal::Export(modals::ExportState::new(&self.export, false)));
        }
        if self.mode != Mode::Workspace {
            return;
        }
        if pressed(Key::F, Modifiers::COMMAND) {
            self.search_focus = true;
        }
        if pressed(Key::Escape, Modifiers::NONE) {
            if editing_text {
                self.ws.search.clear();
            } else {
                self.ws.selected.clear();
            }
        }
        if editing_text {
            return;
        }
        // Shift combinations first: a plain Ctrl shortcut also matches when Shift is held.
        if pressed(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT) || pressed(Key::Y, Modifiers::COMMAND) {
            if self.ws.redo() {
                self.notify("Redone.", ToastKind::Info);
            }
        }
        if pressed(Key::Z, Modifiers::COMMAND) && self.ws.undo() {
            self.notify("Undone.", ToastKind::Info);
        }
        if pressed(Key::A, Modifiers::COMMAND | Modifiers::SHIFT) {
            self.ws.selected.clear();
        }
        if pressed(Key::A, Modifiers::COMMAND) {
            self.ws.select_all();
        }
        if pressed(Key::N, Modifiers::COMMAND | Modifiers::SHIFT) {
            self.ws.add_blank_page();
        }
        if pressed(Key::D, Modifiers::COMMAND) {
            self.ws.duplicate_selected();
        }
        if pressed(Key::I, Modifiers::COMMAND) {
            let inverted = self.ws.pages.iter().map(|p| p.id).filter(|id| !self.ws.selected.contains(id)).collect();
            self.ws.selected = inverted;
        }
        if pressed(Key::R, Modifiers::SHIFT) {
            self.ws.rotate_selected(-90);
        } else if pressed(Key::R, Modifiers::NONE) {
            self.ws.rotate_selected(90);
        }
        if pressed(Key::Delete, Modifiers::NONE) || pressed(Key::Backspace, Modifiers::NONE) {
            self.request_delete();
        }
        // Ctrl + arrows / Home / End move the selected pages.
        let searching = !self.ws.search.trim().is_empty();
        if !searching {
            if pressed(Key::ArrowLeft, Modifiers::COMMAND) || pressed(Key::ArrowUp, Modifiers::COMMAND) {
                self.ws.nudge_selected(-1);
            }
            if pressed(Key::ArrowRight, Modifiers::COMMAND) || pressed(Key::ArrowDown, Modifiers::COMMAND) {
                self.ws.nudge_selected(1);
            }
            for (key, at) in [(Key::Home, 0), (Key::End, self.ws.pages.len())] {
                if pressed(key, Modifiers::COMMAND) {
                    let ids: Vec<u64> = self.ws.pages.iter().filter(|p| self.ws.selected.contains(&p.id)).map(|p| p.id).collect();
                    self.ws.move_pages(&ids, at);
                }
            }
        }
        if pressed(Key::Space, Modifiers::NONE) {
            if let Some(active) = self.ws.active {
                self.ws.select_click(active, true, false);
            }
        }
        let filtered = self.ws.filtered_ids();
        if filtered.is_empty() {
            return;
        }
        let extending = ctx.input(|i| i.modifiers.shift);
        let from = if extending { self.range_cursor.or(self.ws.active) } else { self.ws.active };
        let current = from.and_then(|a| filtered.iter().position(|id| *id == a)).unwrap_or(0) as i64;
        let columns = self.grid_columns.max(1) as i64;
        let mut target = None;
        for (key, to) in [
            (Key::ArrowLeft, current - 1),
            (Key::ArrowRight, current + 1),
            (Key::ArrowUp, current - columns),
            (Key::ArrowDown, current + columns),
            (Key::Home, 0),
            (Key::End, filtered.len() as i64 - 1),
        ] {
            if pressed(key, Modifiers::SHIFT) {
                target = Some((to, true));
            } else if pressed(key, Modifiers::NONE) {
                target = Some((to, false));
            }
        }
        if let Some((to, extend)) = target {
            let id = filtered[to.clamp(0, filtered.len() as i64 - 1) as usize];
            self.ws.select_click(id, false, extend);
            self.range_cursor = extend.then_some(id);
            self.scroll_to_page = Some(id);
        }
        if pressed(Key::Enter, Modifiers::NONE) {
            if let Some(active) = self.ws.active {
                self.modal = Some(Modal::Preview(modals::PreviewState { page_id: active, zoom: 1.0, texture: None }));
            }
        }
    }

    pub fn request_delete(&mut self) {
        let count = if self.ws.selected.is_empty() { usize::from(self.ws.active.is_some()) } else { self.ws.selected.len() };
        if count == 0 {
            return;
        }
        if self.prefs.confirm_delete {
            self.modal = Some(Modal::ConfirmDelete(count));
        } else {
            let n = self.ws.delete_selected();
            self.notify(format!("Deleted {n} page{}. Press Ctrl+Z to undo.", if n == 1 { "" } else { "s" }), ToastKind::Info);
        }
    }

    // ---------------------------------------------------------------------------------------------------
    // Layout

    pub fn close_editor_tab(&mut self) {
        if self.editor.as_ref().map(|e| e.dirty).unwrap_or(false) {
            self.modal = Some(Modal::Confirm(modals::ConfirmState::close_editor()));
        } else {
            self.force_close_editor();
        }
    }

    pub fn force_close_editor(&mut self) {
        self.editor = None;
        if self.mode == Mode::Edit {
            self.mode = if self.photo.is_some() { Mode::Photo } else { self.main_mode };
        }
    }

    pub fn close_photo_tab(&mut self) {
        let has = self.photo.as_ref().map(|p| p.has_photos()).unwrap_or(false);
        if has {
            self.modal = Some(Modal::Confirm(modals::ConfirmState::close_photo()));
        } else {
            self.force_close_photo();
        }
    }

    pub fn force_close_photo(&mut self) {
        self.photo = None;
        if self.mode == Mode::Photo {
            self.mode = if self.editor.is_some() { Mode::Edit } else { self.main_mode };
        }
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.toasts.retain(|t| t.until > now);
        if self.toasts.is_empty() {
            return;
        }
        let p = pal();
        let mut dismiss = None;
        let mut reveal = None;
        egui::Area::new(egui::Id::unique("toasts")).anchor(Align2::RIGHT_BOTTOM, vec2(-18.0, -18.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
            ui.set_max_width(380.0);
            for (i, toast) in self.toasts.iter().enumerate() {
                let (icon, color) = match toast.kind {
                    ToastKind::Success => (Icon::Check, p.success),
                    ToastKind::Error => (Icon::Alert, p.danger),
                    ToastKind::Info => (Icon::Info, p.accent),
                };
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(if p.dark { 120 } else { 40 }) })
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(356.0);
                        ui.horizontal_top(|ui| {
                            icons::icon(ui, icon, 18.0, color);
                            ui.add(egui::Label::new(RichText::new(&toast.text).size(13.0)).wrap());
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                if widgets::icon_button_sized(ui, Icon::Close, "", true, false, 20.0).clicked() {
                                    dismiss = Some(i);
                                }
                                if let Some((label, path)) = &toast.action {
                                    if ui.link(label.as_str()).clicked() {
                                        reveal = Some(path.clone());
                                    }
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });
        if let Some(i) = dismiss {
            self.toasts.remove(i);
        }
        if let Some(path) = reveal {
            crate::util::reveal(&path);
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn loading_overlay(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let p = pal();
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("loading-overlay")).fixed_pos(screen.min).order(egui::Order::Foreground).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(if p.dark { 130 } else { 70 }));
            let card = Rect::from_center_size(rect.center(), vec2(360.0, 128.0));
            ui.painter().rect(card, CornerRadius::same(16), p.surface, Stroke::new(1.0, p.border), StrokeKind::Inside);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink(20.0)));
            child.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(26.0).color(p.accent));
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&job.title).font(theme::bold(14.5)));
                    ui.label(RichText::new(job.label()).color(p.weak).size(12.5));
                });
            });
            child.add_space(14.0);
            match job.fraction() {
                Some(f) => widgets::progress_bar(&mut child, f, card.width() - 40.0),
                None => {
                    let t = (job.started.elapsed().as_secs_f32() * 0.8).fract();
                    let (r, _) = child.allocate_exact_size(vec2(card.width() - 40.0, 6.0), Sense::hover());
                    child.painter().rect_filled(r, CornerRadius::same(3), p.surface2);
                    let seg = Rect::from_min_size(pos2(r.left() + (r.width() * 1.3) * t - r.width() * 0.3, r.top()), vec2(r.width() * 0.3, r.height())).intersect(r);
                    child.painter().rect_filled(seg, CornerRadius::same(3), p.accent);
                }
            }
            child.add_space(6.0);
            widgets::small(&mut child, format!("{:.0}s elapsed · files never leave this computer", job.started.elapsed().as_secs_f32()));
        });
        ctx.request_repaint_after(Duration::from_millis(60));
    }

    fn drop_hint(&mut self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering || self.modal.is_some() {
            return;
        }
        let p = pal();
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("drop-hint")).fixed_pos(screen.min).order(egui::Order::Foreground).interactable(false).show(ctx, |ui| {
            let rect = screen.shrink(14.0);
            ui.painter().rect_filled(screen, CornerRadius::ZERO, p.bg.gamma_multiply(0.75));
            ui.painter().rect_filled(rect, CornerRadius::same(18), p.accent_soft.gamma_multiply(0.92));
            widgets::dashed_rect(ui, rect, p.accent);
            let text = match self.mode {
                Mode::Photo => "Drop photos to edit them",
                Mode::Edit => "Drop a PDF to open it in the editor",
                _ => "Drop PDFs, images or Word files to add them",
            };
            icons::paint(ui.painter(), Rect::from_center_size(rect.center() - vec2(0.0, 30.0), Vec2::splat(44.0)), Icon::Download, p.accent_text);
            ui.painter().text(rect.center() + vec2(0.0, 18.0), Align2::CENTER_CENTER, text, theme::bold(20.0), p.text);
        });
    }

    fn lock_screen(&mut self, ctx: &egui::Context) {
        let snapshot = self.monitor.snapshot();
        if !snapshot.access.locked {
            return;
        }
        let p = pal();
        let mut screen = ctx.content_rect();
        screen.min.y += shell::TITLEBAR_HEIGHT;
        egui::Area::new(egui::Id::unique("lock-screen")).fixed_pos(screen.min).order(egui::Order::Foreground).show(ctx, |ui| {
            ui.painter().rect_filled(screen, CornerRadius::ZERO, p.bg);
            let card = Rect::from_center_size(screen.center(), vec2(460.0, 330.0));
            ui.painter().rect(card, CornerRadius::same(18), p.surface, Stroke::new(1.0, p.border), StrokeKind::Inside);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink(28.0)));
            child.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(16), p.danger.gamma_multiply(0.15));
                icons::paint(ui.painter(), r.shrink(15.0), Icon::Lock, p.danger);
                ui.add_space(8.0);
                ui.label(RichText::new("PDF Studio is disabled on this computer").font(theme::bold(18.0)));
                ui.add_space(4.0);
                let reason =
                    if snapshot.access.reason.is_empty() { "An administrator turned off PDF Studio for this device in Universal App Monitor.".to_string() } else { snapshot.access.reason.clone() };
                ui.add(egui::Label::new(RichText::new(reason).color(p.weak)).wrap());
                if !snapshot.access.updated_by.is_empty() {
                    widgets::small(ui, format!("Changed by {}", snapshot.access.updated_by));
                }
                widgets::small(ui, format!("Device: {} · ID {}", snapshot.hostname, &snapshot.install_id.chars().take(12).collect::<String>()));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 250.0).max(0.0) / 2.0);
                    if widgets::button_ex(ui, Some(Icon::Refresh), if snapshot.access.checking { "Checking…" } else { "Check again" }, widgets::Kind::Primary, !snapshot.access.checking).clicked() {
                        self.monitor.send(Command::RecheckAccess);
                    }
                    if widgets::plain(ui, "Quit").clicked() {
                        self.allow_close = true;
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                if !snapshot.access.last_message.is_empty() {
                    widgets::small(ui, format!("Last check: {}", snapshot.access.last_message));
                }
            });
        });
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            let unsaved = self.editor.as_ref().map(|e| e.dirty).unwrap_or(false);
            if unsaved {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.mode = Mode::Edit;
                self.modal = Some(Modal::Confirm(modals::ConfirmState::quit_unsaved()));
            } else {
                self.monitor.shutdown();
            }
        } else if ctx.input(|i| i.viewport().close_requested()) {
            self.monitor.shutdown();
        }
    }

    fn background_prompts(&mut self) {
        if self.modal.is_some() || self.busy() {
            return;
        }
        if !self.guide_checked && self.started.elapsed() > Duration::from_millis(900) {
            self.guide_checked = true;
            if !self.prefs.hide_guide {
                self.modal = Some(Modal::Guide(0));
                return;
            }
        }
        let snapshot = self.monitor.snapshot();
        if let Some(ready) = &snapshot.ready {
            if self.update_prompted.as_deref() != Some(ready.version.as_str()) {
                self.update_prompted = Some(ready.version.clone());
                self.modal = Some(Modal::UpdateReady);
                return;
            }
        }
        if snapshot.review_due && !self.review_prompted && self.started.elapsed() > Duration::from_secs(240) {
            self.review_prompted = true;
            self.monitor.send(Command::ReviewPromptShown);
            self.modal = Some(Modal::Review(modals::ReviewState::default()));
        }
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let dark = theme::is_dark(&self.prefs, ctx);
        let key = (dark, self.prefs.accent, self.prefs.font_scale, self.prefs.density, self.prefs.high_contrast, self.prefs.reduce_motion);
        if self.last_theme != Some(key) {
            self.dark = dark;
            theme::apply(ctx, &self.prefs, dark);
            self.last_theme = Some(key);
        }
    }
}

impl eframe::App for App {
    // eframe stops running the UI for a covered or minimized window. A scripted test run asks for a
    // throwaway screenshot each tick, which keeps it painting in the background.
    #[cfg(feature = "uidriver")]
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.driver.is_some() && ctx.input(|i| i.viewport().visible()) == Some(false) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(|_| {})));
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        self.thumbs.poll(&ctx);
        self.poll_job();
        self.handle_close(&ctx);
        if self.locked() {
            shell::title_bar(self, ui);
            self.lock_screen(&ctx);
            shell::resize_edges(&ctx);
            self.toasts(&ctx);
            return;
        }
        self.handle_dropped_files(&ctx);
        if self.modal.is_none() {
            if let Some(pending) = self.passwords.pop_front() {
                self.modal = Some(Modal::Password(modals::PasswordState { pending, password: String::new(), error: String::new() }));
            }
        }
        self.background_prompts();
        self.shortcuts(&ctx);

        shell::title_bar(self, ui);
        let p = pal();
        match self.mode {
            Mode::Edit => {
                let mut editor = self.editor.take();
                if let Some(editor) = editor.as_mut() {
                    editor.show(ui, self);
                }
                if self.editor.is_none() && self.mode == Mode::Edit {
                    self.editor = editor;
                }
            }
            Mode::Photo => {
                let mut photo = self.photo.take();
                if let Some(photo) = photo.as_mut() {
                    photo.show(ui, self);
                }
                if self.photo.is_none() && self.mode == Mode::Photo {
                    self.photo = photo;
                }
            }
            _ => {
                shell::sidebar(self, ui);
                shell::top_bar(self, ui);
                egui::CentralPanel::default().frame(Frame::new().fill(p.bg).inner_margin(Margin { left: 28, right: 16, top: 22, bottom: 14 })).show(ui, |ui| match self.mode {
                    Mode::Home => views::home(self, ui),
                    Mode::Workspace => views::workspace(self, ui),
                    Mode::Convert => views::convert(self, ui),
                    Mode::History => views::history(self, ui),
                    Mode::Settings => views::settings(self, ui),
                    _ => {}
                });
            }
        }

        if let Some(mut modal) = self.modal.take() {
            let keep = modal.show(&ctx, self);
            if keep && self.modal.is_none() {
                self.modal = Some(modal);
            }
        }
        self.drop_hint(&ctx);
        self.loading_overlay(&ctx);
        self.toasts(&ctx);
        shell::resize_edges(&ctx);
    }

    #[cfg(feature = "uidriver")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        super::driver::input(self, ctx, raw_input);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.prefs.save();
    }
}
