//! Developer-only UI driver (`--features uidriver`): replays a script of clicks, keys and typing against the real
//! app and saves screenshots. Never compiled into release builds.
//!
//! `PDFSTUDIO_SCRIPT` names the script file, `PDFSTUDIO_SHOTS` the folder for screenshots and `ui.log`.
//! Coordinates are screenshot pixels. One command per line:
//! `wait ms` · `shot name` · `move x y` · `click x y` · `rclick x y` · `dclick x y` · `ctrlclick x y` ·
//! `shiftclick x y` · `drag x1 y1 x2 y2` · `down x y` · `glide x1 y1 x2 y2` · `up x y` · `quick name` (screenshot without a pause) · `scroll x y dy` · `key ctrl+shift+a` · `type text` · `open path` ·
//! `edit path` · `photo path` · `mode name` · `theme light|dark` · `modal name` · `answer path|path` (next file dialog) · `size w h` · `update path version` · `state` · `quit`

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};

use super::app::{App, Mode};

pub struct Driver {
    commands: VecDeque<String>,
    events: VecDeque<(Vec<Event>, Modifiers)>,
    out: PathBuf,
    until: Instant,
}

impl Driver {
    /// Repaints on a timer. A repaint requested from `raw_input_hook` precedes the pass it belongs to,
    /// so eframe treats it as already served and the script would stall.
    pub fn heartbeat(ctx: egui::Context) {
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(30));
            ctx.request_repaint();
        });
    }

    pub fn from_env() -> Option<Driver> {
        let script = std::fs::read_to_string(std::env::var_os("PDFSTUDIO_SCRIPT")?).ok()?;
        let out = PathBuf::from(std::env::var_os("PDFSTUDIO_SHOTS")?);
        let _ = std::fs::create_dir_all(&out);
        let commands = script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
        Some(Driver { commands, events: VecDeque::new(), out, until: Instant::now() + Duration::from_millis(1200) })
    }

    pub fn log(&self, line: &str) {
        let path = self.out.join("ui.log");
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| std::io::Write::write_all(&mut f, format!("{line}\n").as_bytes()));
    }
}

static ANSWERS: std::sync::Mutex<VecDeque<String>> = std::sync::Mutex::new(VecDeque::new());

/// Stand-in for `rfd::FileDialog`: returns the next scripted `answer`, or "cancelled" when there is none.
pub struct FileDialog;

impl FileDialog {
    pub fn new() -> Self {
        Self
    }
    pub fn set_title(self, _: impl Into<String>) -> Self {
        self
    }
    pub fn set_directory(self, _: impl AsRef<std::path::Path>) -> Self {
        self
    }
    pub fn set_file_name(self, _: impl Into<String>) -> Self {
        self
    }
    pub fn add_filter(self, _: impl Into<String>, _: &[impl ToString]) -> Self {
        self
    }
    fn next() -> Option<Vec<PathBuf>> {
        ANSWERS.lock().ok()?.pop_front().map(|a| a.split('|').map(PathBuf::from).collect())
    }
    pub fn pick_file(self) -> Option<PathBuf> {
        Self::next().and_then(|v| v.into_iter().next())
    }
    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        Self::next()
    }
    pub fn pick_folder(self) -> Option<PathBuf> {
        self.pick_file()
    }
    pub fn save_file(self) -> Option<PathBuf> {
        self.pick_file()
    }
}

fn parse_key(spec: &str) -> Option<(Key, Modifiers)> {
    let mut mods = Modifiers::NONE;
    let mut key = None;
    for part in spec.split('+') {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" => {
                mods.ctrl = true;
                mods.command = true;
            }
            "shift" => mods.shift = true,
            "alt" => mods.alt = true,
            _ => key = Key::from_name(part),
        }
    }
    key.map(|k| (k, mods))
}

fn button(pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton { pos, button, pressed, modifiers }
}

fn click_frames(pos: Pos2, b: PointerButton, mods: Modifiers) -> Vec<(Vec<Event>, Modifiers)> {
    vec![(vec![Event::PointerMoved(pos)], mods), (vec![button(pos, b, true, mods)], mods), (vec![button(pos, b, false, mods)], mods)]
}

/// Feeds the next scripted input into egui. Called from `raw_input_hook`.
pub fn input(app: &mut App, ctx: &egui::Context, raw: &mut egui::RawInput) {
    let Some(mut driver) = app.driver.take() else { return };
    if let Some((events, mods)) = driver.events.pop_front() {
        raw.events.push(Event::ModifiersChanged(mods));
        raw.events.extend(events);
    } else if Instant::now() >= driver.until {
        if let Some(line) = driver.commands.pop_front() {
            driver.log(&format!("> {line}"));
            run(app, ctx, &mut driver, &line);
        }
    }
    app.driver = Some(driver);
}

fn run(app: &mut App, ctx: &egui::Context, d: &mut Driver, line: &str) {
    let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
    let ppp = ctx.pixels_per_point();
    let numbers: Vec<f32> = rest.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    let at = |i: usize| pos2(numbers.get(i).copied().unwrap_or(0.0) / ppp, numbers.get(i + 1).copied().unwrap_or(0.0) / ppp);
    let none = Modifiers::NONE;
    let ctrl = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    let shift = Modifiers { shift: true, ..Modifiers::NONE };
    let mut settle = 120;
    match name {
        "wait" => settle = numbers.first().copied().unwrap_or(500.0) as u64,
        "move" => d.events.push_back((vec![Event::PointerMoved(at(0))], none)),
        "click" => d.events.extend(click_frames(at(0), PointerButton::Primary, none)),
        "rclick" => d.events.extend(click_frames(at(0), PointerButton::Secondary, none)),
        "ctrlclick" => d.events.extend(click_frames(at(0), PointerButton::Primary, ctrl)),
        "shiftclick" => d.events.extend(click_frames(at(0), PointerButton::Primary, shift)),
        "dclick" => {
            d.events.extend(click_frames(at(0), PointerButton::Primary, none));
            d.events.extend(click_frames(at(0), PointerButton::Primary, none));
        }
        "drag" => {
            let (from, to) = (at(0), at(2));
            d.events.push_back((vec![Event::PointerMoved(from)], none));
            d.events.push_back((vec![button(from, PointerButton::Primary, true, none)], none));
            for step in 1..=10 {
                d.events.push_back((vec![Event::PointerMoved(from + (to - from) * (step as f32 / 10.0))], none));
            }
            d.events.push_back((vec![button(to, PointerButton::Primary, false, none)], none));
        }
        "down" => {
            d.events.push_back((vec![Event::PointerMoved(at(0))], none));
            d.events.push_back((vec![button(at(0), PointerButton::Primary, true, none)], none));
        }
        "glide" => {
            for step in 1..=10 {
                d.events.push_back((vec![Event::PointerMoved(at(0) + (at(2) - at(0)) * (step as f32 / 10.0))], none));
            }
        }
        "up" => {
            d.events.push_back((vec![button(at(0), PointerButton::Primary, false, none)], none));
            settle = 0;
        }
        "scroll" => {
            d.events.push_back((vec![Event::PointerMoved(at(0))], none));
            let dy = numbers.get(2).copied().unwrap_or(-300.0);
            d.events.push_back((vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, dy), modifiers: none, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown }], none));
            settle = 500;
        }
        "key" if matches!(rest, "ctrl+c" | "ctrl+x" | "ctrl+v") => {
            let event = match rest {
                "ctrl+c" => Event::Copy,
                "ctrl+x" => Event::Cut,
                _ => Event::Paste("PDF Studio design layers".into()),
            };
            d.events.push_back((vec![event], none));
        }
        "paste" => d.events.push_back((vec![Event::Paste(rest.into())], none)),
        "key" => {
            if let Some((key, mods)) = parse_key(rest) {
                d.events.push_back((vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods }], mods));
                d.events.push_back((vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods }], mods));
            } else {
                d.log("unknown key");
            }
        }
        "type" => d.events.push_back((vec![Event::Text(rest.to_string())], none)),
        "open" => app.import_paths(ctx, rest.split('|').map(PathBuf::from).collect()),
        "edit" => {
            let path = PathBuf::from(rest);
            match std::fs::read(&path) {
                Ok(bytes) => app.load_editor(ctx, path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Some(path), Arc::new(bytes), None),
                Err(e) => d.log(&format!("edit: {e}")),
            }
        }
        "photo" => {
            app.set_mode(Mode::Photo);
            if let Some(photo) = app.photo.as_mut() {
                photo.add_paths(&rest.split('|').map(PathBuf::from).collect::<Vec<_>>());
            }
        }
        "mode" => app.set_mode(match rest {
            "workspace" => Mode::Workspace,
            "convert" => Mode::Convert,
            "history" => Mode::History,
            "settings" => Mode::Settings,
            "edit" => Mode::Edit,
            "photo" => Mode::Photo,
            "design" => Mode::Design,
            _ => Mode::Home,
        }),
        "theme" => app.prefs.theme = if rest == "dark" { crate::prefs::ThemeMode::Dark } else { crate::prefs::ThemeMode::Light },
        "maximize" => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(rest != "off")),
        "window" => d.log(&format!("{} egui={:?} ppp={}", super::window::describe(), ctx.content_rect(), ctx.pixels_per_point())),
        "close_modal" => app.modal = None,
        "size" => ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(numbers.first().copied().unwrap_or(1360.0) / ppp, numbers.get(1).copied().unwrap_or(860.0) / ppp))),
        "answer" => {
            if let Ok(mut answers) = ANSWERS.lock() {
                answers.push_back(rest.to_string());
            }
        }
        "modal" => {
            use super::modals::{self, Modal};
            let has_selection = !app.ws.selected.is_empty();
            app.modal = match rest {
                "export" => Some(Modal::Export(modals::ExportState::new(&app.export, false))),
                "split" => Some(Modal::Split(Default::default())),
                "images" => Some(Modal::Images(modals::ImagesState::new(&app.prefs, has_selection))),
                "compress" => Some(Modal::Compress(Default::default())),
                "word" => Some(Modal::Word(modals::WordState::new(&app.prefs))),
                "wordpdf" => Some(Modal::WordToPdf(Default::default())),
                "convert" => Some(Modal::ImageConvert(Default::default())),
                "ocr" => Some(Modal::ImageText(Box::new(modals::OcrState::new(&app.prefs)))),
                "text" => Some(Modal::TextOverlay(Default::default())),
                "cover" => Some(Modal::CoverOverlay([255, 255, 255])),
                "guide" => Some(Modal::Guide(super::tour::Tour::new(numbers.first().copied().unwrap_or(0.0) as usize))),
                "about" => Some(Modal::About(Default::default())),
                "shortcuts" => Some(Modal::Shortcuts),
                "review" => Some(Modal::Review(Default::default())),
                _ => None,
            };
        }
        "state" => {
            let pages: Vec<String> = app.ws.pages.iter().map(|p| format!("{}{}:{}", if app.ws.selected.contains(&p.id) { "*" } else { "" }, p.label, p.rotation)).collect();
            d.log(&format!("mode={:?} modal={} sources={} pages=[{}]", app.mode, app.modal.is_some(), app.ws.sources.len(), pages.join(", ")));
            if let Some(design) = &app.designer {
                d.log(&design.describe());
            }
            for t in &app.toasts {
                d.log(&format!("toast: {}", t.text));
            }
        }
        "shot" | "quick" | "shot2" => {
            let path = d.out.join(format!("{rest}.png"));
            // `shot2` is the window with the slides on a second screen.
            let window = if name == "shot2" { egui::ViewportId::from_hash_of("present-slides") } else { egui::ViewportId::ROOT };
            ctx.send_viewport_cmd_to(window, egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                let [w, h] = image.size;
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
                if let Some(png) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                    let _ = png.save(path);
                }
            })));
            settle = if name == "quick" { 0 } else { 500 };
        }
        "update" => {
            // `update new.exe version`: installs a build the way "Update now" does.
            let (path, version) = rest.rsplit_once(' ').unwrap_or((rest, "99.0.0"));
            let ready = crate::services::monitor::ReadyUpdate { version: version.into(), notes: String::new(), path: path.into(), sha256: crate::update::file_sha256(path.as_ref()).unwrap_or_default() };
            match crate::services::monitor::apply_update(&ready) {
                Ok(()) => {
                    app.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(error) => d.log(&format!("update failed: {error}")),
            }
        }
        "quit" => {
            app.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        other => d.log(&format!("unknown command {other}")),
    }
    d.until = Instant::now() + Duration::from_millis(settle);
}
