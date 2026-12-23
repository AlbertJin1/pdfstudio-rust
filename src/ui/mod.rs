//! The egui desktop interface.

mod about;
pub mod anim;
pub mod app;
#[cfg(feature = "uidriver")]
pub mod driver;
pub mod design;
pub mod dock;
pub mod editor;
pub mod icons;
pub mod jobs;
pub mod modals;
pub mod photo;
pub mod shell;

/// Native file pickers; the scripted test build answers them from the script instead.
#[cfg(not(feature = "uidriver"))]
pub use rfd::FileDialog;
#[cfg(feature = "uidriver")]
pub use driver::FileDialog;
pub mod signature;
pub mod splash;
pub mod theme;
pub mod thumbs;
pub mod tour;
pub mod views;
pub mod widgets;
pub mod window;

/// Starts the desktop app.
pub fn run() -> eframe::Result<()> {
    let prefs = crate::prefs::Prefs::load();
    anim::set_reduced(prefs.reduce_motion);
    // Scripted test runs drive the main window straight away.
    let scripted = cfg!(feature = "uidriver") && std::env::var_os("PDFSTUDIO_SPLASH").is_none();
    if prefs.show_splash && !scripted {
        splash::start(!prefs.reduce_motion);
    }
    splash::stage(1);
    let icon = image::load_from_memory(include_bytes!("../../assets/pdf-studio-256.png")).ok().map(|i| {
        let rgba = i.to_rgba8();
        egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() }
    });
    let mut viewport = egui::ViewportBuilder::default().with_title("PDF Studio").with_app_id("com.regualos.pdfstudio").with_inner_size([1360.0, 860.0]).with_min_inner_size([980.0, 640.0]).with_drag_and_drop(true).with_decorations(false);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    // Scripted runs stay off screen and never take the keyboard from whoever is using the computer.
    let centered = !scripted;
    if scripted {
        // PDFSTUDIO_REAL=x,y puts the window on a screen, for tests of maximizing and the whole screen.
        let real = std::env::var("PDFSTUDIO_REAL").ok().and_then(|v| v.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])));
        viewport = viewport.with_active(false).with_taskbar(false).with_position(real.unwrap_or([-6000.0, 0.0]));
    }
    // OpenGL first (fast start, small footprint); computers without a usable OpenGL driver — remote desktop
    // sessions, VMs, old integrated graphics — fall back to wgpu (Direct3D 12 / Vulkan, including the
    // Windows software adapter).
    let renderers = if std::env::var("PDFSTUDIO_RENDERER").map(|v| v.eq_ignore_ascii_case("wgpu")).unwrap_or(false) {
        vec![eframe::Renderer::Wgpu, eframe::Renderer::Glow]
    } else {
        vec![eframe::Renderer::Glow, eframe::Renderer::Wgpu]
    };
    let mut last = None;
    for renderer in renderers {
        let mut options = eframe::NativeOptions { viewport: viewport.clone(), centered, renderer, ..Default::default() };
        // The scripted test run must not stall on vsync when other windows cover it.
        if cfg!(feature = "uidriver") {
            options.glow_options.vsync = false;
        }
        match eframe::run_native("PDF Studio", options, Box::new(|cc| Ok(Box::new(app::App::new(cc))))) {
            Ok(()) => return Ok(()),
            Err(error) => {
                let line = format!("{} | {renderer:?} renderer failed: {error}\n", chrono::Utc::now().to_rfc3339());
                let _ = std::fs::OpenOptions::new().create(true).append(true).open(crate::paths::file("crash.log")).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
                last = Some(error);
            }
        }
    }
    Err(last.unwrap())
}
