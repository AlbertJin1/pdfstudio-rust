//! Startup splash and window fades.
//!
//! The splash is a small native window on its own thread, drawn in software. It is on screen a few
//! milliseconds after the process starts and keeps moving while the main thread creates the OpenGL window,
//! loads fonts and binds the PDF engine. The main window stays cloaked until the splash hands over to it.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};

use ab_glyph::{Font, FontArc, ScaleFont};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static REVEALED: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
static STAGE: AtomicU32 = AtomicU32::new(0);
static MAIN_WINDOW: AtomicIsize = AtomicIsize::new(0);
static CONTEXT: std::sync::Mutex<Option<egui::Context>> = std::sync::Mutex::new(None);

const STAGES: [&str; 4] = ["Starting PDF Studio", "Preparing your workspace", "Loading the PDF engine", "Ready"];

/// Reports startup progress (index into `STAGES`).
pub fn stage(n: u32) {
    STAGE.fetch_max(n, Ordering::Relaxed);
}

/// Everything is loaded; the splash may hand over to the main window.
pub fn ready() {
    stage(3);
    READY.store(true, Ordering::Release);
}

/// True once the main window is on screen.
pub fn revealed() -> bool {
    !ACTIVE.load(Ordering::Acquire) || REVEALED.load(Ordering::Acquire)
}

// ---------------------------------------------------------------------------------------------------------
// Drawing

const WIDTH: f32 = 500.0;
const HEIGHT: f32 = 290.0;
/// Transparent border around the card that holds its shadow.
const MARGIN: f32 = 34.0;

type Rgb = [f32; 3];

/// Premultiplied BGRA image.
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Canvas {
    fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if a <= 0.002 || x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let a = a.min(1.0);
        let i = (y as usize * self.w + x as usize) * 4;
        for (k, v) in [c[2], c[1], c[0], 255.0].into_iter().enumerate() {
            self.px[i + k] = (v * a + self.px[i + k] as f32 * (1.0 - a) + 0.5) as u8;
        }
    }

    /// Rounded rectangle, rotated by `angle` radians around its centre, filled by `color(u, v)`.
    fn rounded(&mut self, center: (f32, f32), size: (f32, f32), radius: f32, angle: f32, alpha: f32, color: impl Fn(f32, f32) -> Rgb) {
        let (hw, hh) = (size.0 / 2.0, size.1 / 2.0);
        let reach = (hw * hw + hh * hh).sqrt() + 2.0;
        let (sin, cos) = angle.sin_cos();
        let (ex, ey) = if angle == 0.0 { (hw + 2.0, hh + 2.0) } else { (reach, reach) };
        for y in (center.1 - ey).floor() as i32..=(center.1 + ey).ceil() as i32 {
            for x in (center.0 - ex).floor() as i32..=(center.0 + ex).ceil() as i32 {
                let (dx, dy) = (x as f32 + 0.5 - center.0, y as f32 + 0.5 - center.1);
                let (lx, ly) = (dx * cos + dy * sin, dy * cos - dx * sin);
                let (qx, qy) = (lx.abs() - hw + radius, ly.abs() - hh + radius);
                let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;
                let cover = (0.5 - d).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.blend(x, y, color(lx / size.0 + 0.5, ly / size.1 + 0.5), cover * alpha);
                }
            }
        }
    }

    /// Draws text with its baseline at `y`; `reveal` clips it to that fraction of its width.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, font: &FontArc, text: &str, size: f32, x: f32, y: f32, alpha: f32, reveal: f32, color: impl Fn(f32) -> Rgb) -> f32 {
        let em = font.units_per_em().unwrap_or(2048.0);
        let scale = size * (font.ascent_unscaled() - font.descent_unscaled()) / em;
        let scaled = font.as_scaled(scale);
        let width: f32 = text.chars().map(|c| scaled.h_advance(scaled.glyph_id(c))).sum();
        let edge = x + width * reveal + 2.0;
        let mut pen = x;
        for c in text.chars() {
            let id = scaled.glyph_id(c);
            let glyph = id.with_scale_and_position(scale, ab_glyph::point(pen, y));
            pen += scaled.h_advance(id);
            if let Some(outline) = font.outline_glyph(glyph) {
                let b = outline.px_bounds();
                outline.draw(|gx, gy, cover| {
                    let px = b.min.x + gx as f32;
                    let soft = if reveal >= 1.0 { 1.0 } else { ((edge - px) / 14.0).clamp(0.0, 1.0) };
                    self.blend(px as i32, (b.min.y + gy as f32) as i32, color((px - x) / width.max(1.0)), cover * alpha * soft);
                });
            }
        }
        width
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Eased progress of an animation that runs from `from` to `to` seconds.
fn span(t: f32, from: f32, to: f32) -> f32 {
    super::anim::ease_out((t - from) / (to - from))
}

pub struct Renderer {
    scale: f32,
    background: Canvas,
    bold: FontArc,
    regular: FontArc,
}

impl Renderer {
    pub fn new(scale: f32) -> Self {
        let windir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        let load = |name: &str, fallback: &'static [u8]| {
            std::fs::read(windir.join("Fonts").join(name)).ok().and_then(|b| FontArc::try_from_vec(b).ok()).unwrap_or_else(|| FontArc::try_from_slice(fallback).expect("bundled font"))
        };
        let (w, h) = (((WIDTH + MARGIN * 2.0) * scale).ceil() as usize, ((HEIGHT + MARGIN * 2.0) * scale).ceil() as usize);
        let mut c = Canvas { w, h, px: vec![0; w * h * 4] };
        // Soft shadow, then the card with two light sources and a fine dot pattern.
        let (hw, hh, r) = (WIDTH / 2.0, HEIGHT / 2.0, 22.0);
        for y in 0..h {
            for x in 0..w {
                let (px, py) = ((x as f32 + 0.5) / scale - MARGIN, (y as f32 + 0.5) / scale - MARGIN);
                let sdf = |cy: f32| {
                    let (qx, qy) = ((px - hw).abs() - hw + r, (py - cy).abs() - hh + r);
                    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
                };
                let shadow = ((24.0 - sdf(hh + 7.0)) / 46.0).clamp(0.0, 1.0);
                c.blend(x as i32, y as i32, [8.0, 6.0, 30.0], shadow * shadow * 0.8);
                let d = sdf(hh);
                let cover = (0.5 - d * scale).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let far = ((px - 90.0).powi(2) / 1.6 + (py - 40.0).powi(2)).sqrt() / 340.0;
                    let mut color = mix([0x3a as f32, 0x2e as f32, 0x92 as f32], [0x12 as f32, 0x10 as f32, 0x2e as f32], far.powf(0.8));
                    let warm = 1.0 - ((px - WIDTH).powi(2) + (py - HEIGHT).powi(2)).sqrt() / 260.0;
                    color = mix(color, [0x4b as f32, 0x3c as f32, 0xb8 as f32], warm.max(0.0) * 0.45);
                    let (gx, gy) = ((px + 11.0).rem_euclid(22.0) - 11.0, (py + 11.0).rem_euclid(22.0) - 11.0);
                    let dot = (1.25 - (gx * gx + gy * gy).sqrt()).clamp(0.0, 1.0) * (1.0 - far).max(0.0);
                    color = mix(color, [0xc0 as f32, 0xb4 as f32, 0xff as f32], dot * 0.28);
                    let rim = (1.4 + d).clamp(0.0, 1.0);
                    color = mix(color, [0xa0 as f32, 0x91 as f32, 0xff as f32], rim * 0.35);
                    c.blend(x as i32, y as i32, color, cover);
                }
            }
        }
        Self { scale, background: c, bold: load("segoeuib.ttf", crate::fonts::SANS_BOLD), regular: load("segoeui.ttf", crate::fonts::SANS_REGULAR) }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.background.w, self.background.h)
    }

    /// One frame, `t` seconds into the animation, as premultiplied BGRA.
    pub fn frame(&self, t: f32, progress: f32, status: &str) -> Vec<u8> {
        let s = self.scale;
        let mut c = Canvas { w: self.background.w, h: self.background.h, px: self.background.px.clone() };
        let at = |x: f32, y: f32| ((x + MARGIN) * s, (y + MARGIN) * s);
        const LIGHT: Rgb = [0x9a as f32, 0x86 as f32, 0xff as f32];
        const DEEP: Rgb = [0x5a as f32, 0x49 as f32, 0xd6 as f32];
        const WHITE: Rgb = [255.0; 3];

        // Emblem: two sheets fan in from the sides, the third rises and gets its text lines.
        let float = (t * 1.7).sin() * 2.0 * span(t, 0.7, 1.4);
        let (cx, cy) = (96.0, 112.0 + float);
        let (sw, sh) = (68.0, 92.0);
        for (from, side, tint, opacity) in [(0.0, -1.0, DEEP, 0.55), (0.06, 1.0, [0x8a as f32, 0x79 as f32, 0xff as f32], 0.8)] {
            let k = span(t, from, from + 0.55);
            let angle = side * (0.62 - 0.52 * k);
            c.rounded(at(cx + side * (48.0 - 41.0 * k), cy + 9.0 - 7.0 * k), (sw * s, sh * s), 10.0 * s, angle, opacity * (k * 1.6).min(1.0), |_, _| tint);
        }
        let k = span(t, 0.1, 0.55);
        let (px, py) = (cx, cy + (1.0 - k) * 34.0);
        // A band of light sweeps down the sheet once it has landed.
        let sweep = (t - 0.5) / 0.6 * 1.3 - 0.15;
        c.rounded(at(px, py), (sw * s, sh * s), 10.0 * s, 0.0, k, |u, v| {
            let band = (1.0 - (v - sweep).abs() / 0.12).max(0.0);
            let fold = u > 0.68 && v < 0.24 && (u - 0.68) / 0.32 + (0.24 - v) / 0.24 > 1.0;
            mix(mix(LIGHT, DEEP, (u + v) / 2.0), WHITE, if fold { 0.3 } else { 0.0 } + band * 0.45)
        });
        for (i, width) in [38.0, 38.0, 23.0].into_iter().enumerate() {
            let k = span(t, 0.42 + i as f32 * 0.07, 0.72 + i as f32 * 0.07);
            if k > 0.02 {
                let w = width * k;
                c.rounded(at(px - 19.0 + w / 2.0, py - 4.0 + i as f32 * 14.0), (w * s, 4.6 * s), 2.3 * s, 0.0, 0.96, |_, _| WHITE);
            }
        }

        // Name, tag line and progress.
        let wipe = span(t, 0.2, 0.75);
        if wipe > 0.0 {
            let (x, y) = at(166.0, 112.0);
            let w = c.text(&self.bold, "PDF ", 36.0 * s, x, y, 1.0, (wipe * 1.8).min(1.0), |_| [0xf4 as f32, 0xf2 as f32, 0xff as f32]);
            c.text(&self.bold, "Studio", 36.0 * s, x + w, y, 1.0, ((wipe - 0.25) * 1.34).clamp(0.0, 1.0), |u| mix([0xc4 as f32, 0xb8 as f32, 0xff as f32], [0x84 as f32, 0x74 as f32, 0xff as f32], u));
        }
        let (x, y) = at(168.0, 140.0);
        c.text(&self.regular, "Merge  ·  Reorder  ·  Edit  ·  Convert", 13.0 * s, x, y, span(t, 0.45, 0.85), 1.0, |_| [0xb6 as f32, 0xb0 as f32, 0xe4 as f32]);
        let (x, y) = at(168.0, 161.0);
        c.text(&self.regular, "Your documents stay on this device.", 11.5 * s, x, y, span(t, 0.55, 0.95), 1.0, |_| [0x86 as f32, 0x80 as f32, 0xbc as f32]);

        let shown = span(t, 0.05, 0.4);
        let (left, right, top) = (38.0, WIDTH - 38.0, HEIGHT - 58.0);
        let full = right - left;
        c.rounded(at((left + right) / 2.0, top), (full * s, 4.0 * s), 2.0 * s, 0.0, 0.2 * shown, |_, _| [0xaa as f32, 0x9b as f32, 0xff as f32]);
        let w = (full * progress.clamp(0.0, 1.0)).max(4.0);
        c.rounded(at(left + w / 2.0, top), (w * s, 4.0 * s), 2.0 * s, 0.0, shown, |u, _| {
            let glint = 1.0 - ((u * w / full - (t * 0.9).fract() * 1.2) * 9.0).abs();
            mix(mix([0x7c as f32, 0x6b as f32, 0xff as f32], [0xc6 as f32, 0xbb as f32, 0xff as f32], u), WHITE, glint.max(0.0) * 0.6)
        });
        let (x, y) = at(left, HEIGHT - 30.0);
        c.text(&self.regular, status, 12.0 * s, x, y, shown, 1.0, |_| [0xe6 as f32, 0xe3 as f32, 0xff as f32]);
        let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
        let (x, y) = at(right, HEIGHT - 30.0);
        let width = c.text(&self.regular, version, 11.5 * s, x, y, 0.0, 1.0, |_| WHITE);
        c.text(&self.regular, version, 11.5 * s, x - width, y, shown, 1.0, |_| [0x8e as f32, 0x88 as f32, 0xc4 as f32]);
        c.px
    }
}

// ---------------------------------------------------------------------------------------------------------
// Windows

#[cfg(windows)]
mod native {
    use super::*;
    use std::ptr::{null, null_mut};
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmFlush, DwmSetWindowAttribute};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    pub fn start(animate: bool) {
        // Before any window exists. winit asks for the same mode later.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        ACTIVE.store(true, Ordering::Release);
        let spawned = std::thread::Builder::new().name("splash".into()).spawn(move || {
            run(animate);
            reveal_main();
        });
        if spawned.is_err() {
            ACTIVE.store(false, Ordering::Release);
        }
    }

    fn reveal_main() {
        if REVEALED.swap(true, Ordering::AcqRel) {
            return;
        }
        let hwnd = MAIN_WINDOW.load(Ordering::Acquire) as HWND;
        if !hwnd.is_null() {
            cloak(hwnd, false);
            unsafe { SetForegroundWindow(hwnd) };
        }
        if let Some(ctx) = CONTEXT.lock().ok().and_then(|mut c| c.take()) {
            ctx.request_repaint();
        }
    }

    fn cloak(hwnd: HWND, on: bool) {
        let value: i32 = on.into();
        unsafe { DwmSetWindowAttribute(hwnd, DWMWA_CLOAK as u32, (&raw const value).cast(), 4) };
    }

    pub fn attach(hwnd: isize, ctx: &egui::Context) {
        if !ACTIVE.load(Ordering::Acquire) || REVEALED.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut slot) = CONTEXT.lock() {
            *slot = Some(ctx.clone());
        }
        cloak(hwnd as HWND, true);
        MAIN_WINDOW.store(hwnd, Ordering::Release);
        // The splash gave up in the meantime: never leave the window hidden.
        if REVEALED.load(Ordering::Acquire) {
            cloak(hwnd as HWND, false);
        }
    }

    fn run(animate: bool) {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide("PdfStudioSplash");
            let info = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: instance, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_APPSTARTING), ..std::mem::zeroed() };
            RegisterClassW(&info);
            let scale = GetDpiForSystem().max(96) as f32 / 96.0;
            let renderer = Renderer::new(scale);
            let (w, h) = renderer.size();
            let mut area: RECT = std::mem::zeroed();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0);
            let (x, y) = ((area.left + area.right - w as i32) / 2, (area.top + area.bottom - h as i32) / 2);
            let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(style, class.as_ptr(), wide("Starting PDF Studio").as_ptr(), WS_POPUP, x, y, w as i32, h as i32, null_mut(), null_mut(), instance, null());
            if hwnd.is_null() {
                return;
            }
            let screen = GetDC(null_mut());
            let memory = CreateCompatibleDC(screen);
            let mut header: BITMAPINFO = std::mem::zeroed();
            header.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(screen, &header, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(memory);
                ReleaseDC(null_mut(), screen);
                DestroyWindow(hwnd);
                return;
            }
            let previous = SelectObject(memory, bitmap.cast());
            let present = |frame: Option<&[u8]>, alpha: f32, dy: f32| {
                if let Some(frame) = frame {
                    std::ptr::copy_nonoverlapping(frame.as_ptr(), bits.cast::<u8>(), frame.len());
                }
                let position = POINT { x, y: y + (dy * scale) as i32 };
                let size = SIZE { cx: w as i32, cy: h as i32 };
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
                UpdateLayeredWindow(hwnd, screen, &position, &size, memory, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
            };

            let began = Instant::now();
            let minimum = if animate { 0.95 } else { 0.3 };
            let mut progress = 0.0f32;
            let mut shown = false;
            loop {
                let t = began.elapsed().as_secs_f32();
                let goal = [0.18, 0.45, 0.78, 1.0][(STAGE.load(Ordering::Relaxed) as usize).min(3)];
                // Progress never outruns the animation, so a fast start still reads as one smooth motion.
                let goal = if animate { f32::min(goal, 0.12 + t / minimum) } else { goal };
                progress += (goal - progress) * if animate { 0.16 } else { 1.0 };
                let status = STAGES[(STAGE.load(Ordering::Relaxed) as usize).min(3)];
                let appear = if animate { super::super::anim::ease_out(t / 0.22) } else { 1.0 };
                present(Some(&renderer.frame(if animate { t } else { 9.0 }, progress, status)), appear, (1.0 - appear) * 12.0);
                if !shown {
                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    shown = true;
                }
                let mut message: MSG = std::mem::zeroed();
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
                let handed_over = READY.load(Ordering::Acquire) && MAIN_WINDOW.load(Ordering::Acquire) != 0;
                if (handed_over && t >= minimum) || t > 25.0 {
                    break;
                }
                DwmFlush();
                std::thread::sleep(std::time::Duration::from_millis(4));
            }
            reveal_main();
            if animate {
                let leaving = Instant::now();
                loop {
                    let k = leaving.elapsed().as_secs_f32() / 0.2;
                    if k >= 1.0 {
                        break;
                    }
                    present(None, 1.0 - k * k, -8.0 * k);
                    DwmFlush();
                }
            }
            SelectObject(memory, previous);
            DeleteObject(bitmap.cast());
            DeleteDC(memory);
            ReleaseDC(null_mut(), screen);
            DestroyWindow(hwnd);
        }
    }

    /// Fades the main window out and hides it, so closing feels immediate whatever still has to finish.
    pub fn dismiss(hwnd: isize, animate: bool) {
        let hwnd = hwnd as HWND;
        if hwnd.is_null() {
            return;
        }
        unsafe {
            if animate && IsIconic(hwnd) == 0 {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_LAYERED as isize);
                let began = Instant::now();
                loop {
                    let k = began.elapsed().as_secs_f32() / 0.13;
                    if k >= 1.0 {
                        break;
                    }
                    SetLayeredWindowAttributes(hwnd, 0, ((1.0 - k) * 255.0) as u8, LWA_ALPHA);
                    DwmFlush();
                }
            }
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

#[cfg(windows)]
pub use native::{attach, dismiss, start};

#[cfg(not(windows))]
pub fn start(_animate: bool) {}
#[cfg(not(windows))]
pub fn attach(_hwnd: isize, _ctx: &egui::Context) {}
#[cfg(not(windows))]
pub fn dismiss(_hwnd: isize, _animate: bool) {}

/// Native handle of the main window (0 when the platform has none).
pub fn window_handle(cc: &eframe::CreationContext<'_>) -> isize {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = cc.window_handle()
            && let RawWindowHandle::Win32(h) = handle.as_raw()
        {
            return h.hwnd.get();
        }
    }
    let _ = cc;
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders a few moments of the splash; set PDFSTUDIO_SPLASH_DUMP to a folder to look at them.
    #[test]
    fn draws_every_moment() {
        let renderer = Renderer::new(1.5);
        let (w, h) = renderer.size();
        for (i, t) in [0.0f32, 0.15, 0.35, 0.6, 0.95, 2.0].into_iter().enumerate() {
            let frame = renderer.frame(t, t / 1.2, "Loading the PDF engine");
            assert_eq!(frame.len(), w * h * 4);
            // Premultiplied: no channel is ever brighter than its alpha, and the corners stay clear.
            assert!(frame.chunks_exact(4).all(|p| p[0] <= p[3].saturating_add(1) && p[1] <= p[3].saturating_add(1) && p[2] <= p[3].saturating_add(1)));
            assert!(frame[3] < 8, "corner alpha {}", frame[3]);
            if let Some(dir) = std::env::var_os("PDFSTUDIO_SPLASH_DUMP") {
                // On white, as a desktop would show it.
                let rgba: Vec<u8> = frame.chunks_exact(4).flat_map(|p| [2, 1, 0].map(|k| p[k].saturating_add(255 - p[3])).into_iter().chain([255])).collect();
                image::RgbaImage::from_raw(w as u32, h as u32, rgba).unwrap().save(std::path::PathBuf::from(dir).join(format!("splash-{i}.png"))).unwrap();
            }
        }
    }
}
