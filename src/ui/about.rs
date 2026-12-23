//! "About PDF Studio": a banner, what the app does, the developer's signature and where the app keeps its files.

use egui::{Color32, CornerRadius, Frame, Id, Margin, Mesh, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use std::time::Instant;

use super::anim;
use super::app::{App, ToastKind};
use super::icons::{self, Icon};
use super::modals::{self, Modal};
use super::theme::{self, pal};
use super::views::{self, Tool};
use super::widgets::{self, Kind};
use crate::services::monitor::{Command, UpdateStatus};

const WIDTH: f32 = 640.0;
const HERO: f32 = 150.0;
const EDGE: f32 = 24.0;
const RADIUS: f32 = 16.0;
pub const DEVELOPER: &str = "Jessie Albert Regualos";

pub struct About {
    opened: Instant,
    signature: Option<TextureHandle>,
    stored: u64,
}

impl Default for About {
    fn default() -> Self {
        Self { opened: Instant::now(), signature: None, stored: folder_size(&crate::paths::data_dir()) }
    }
}

fn folder_size(folder: &std::path::Path) -> u64 {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(m) if m.is_dir() => folder_size(&entry.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// What support needs to know, for the clipboard.
fn details() -> String {
    format!("PDF Studio {} ({})\nApp files: {}\nProgram: {}", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH, crate::paths::data_dir().display(), std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default())
}

/// The name in handwriting, white on transparent so that it can take any colour. None when Windows has no such font.
fn handwriting(ctx: &egui::Context, text: &str) -> Option<TextureHandle> {
    use ab_glyph::{Font, ScaleFont};
    let font = super::signature::script_font()?;
    let font = font.as_scaled(ab_glyph::PxScale::from(110.0));
    let (mut x, mut last, mut outlines) = (12.0, None, Vec::new());
    for c in text.chars() {
        let id = font.glyph_id(c);
        x += last.map(|l| font.kern(l, id)).unwrap_or(0.0);
        outlines.extend(font.outline_glyph(id.with_scale_and_position(font.scale(), ab_glyph::point(x, font.ascent()))));
        x += font.h_advance(id);
        last = Some(id);
    }
    let top = outlines.iter().map(|g| g.px_bounds().min.y).fold(f32::MAX, f32::min).floor();
    let bottom = outlines.iter().map(|g| g.px_bounds().max.y).fold(0.0, f32::max).ceil();
    let (width, height) = ((x + 24.0) as usize, (bottom - top).max(1.0) as usize);
    let mut ink = vec![0u8; width * height];
    for glyph in outlines {
        let bounds = glyph.px_bounds();
        glyph.draw(|gx, gy, cover| {
            let (px, py) = (bounds.min.x + gx as f32, bounds.min.y - top + gy as f32);
            if px >= 0.0 && py >= 0.0 && (px as usize) < width && (py as usize) < height {
                let at = &mut ink[py as usize * width + px as usize];
                *at = (*at).max((cover.min(1.0) * 255.0) as u8);
            }
        });
    }
    let image = egui::ColorImage::new([width, height], ink.into_iter().map(Color32::from_white_alpha).collect());
    Some(ctx.load_texture("about-signature", image, egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear))))
}

/// The accent colour running into a deeper shade, with round corners at the top.
fn gradient(ui: &Ui, rect: Rect, from: Color32, to: Color32) {
    let mut outline = Vec::new();
    for (center, start) in [(pos2(rect.left() + RADIUS, rect.top() + RADIUS), 180.0f32), (pos2(rect.right() - RADIUS, rect.top() + RADIUS), 270.0)] {
        outline.extend((0..=10).map(|i| center + RADIUS * Vec2::angled((start + i as f32 * 9.0).to_radians())));
    }
    outline.extend([rect.right_bottom(), rect.left_bottom()]);
    let ink = |at: egui::Pos2| theme::mix(from, to, ((at.x - rect.left()) / rect.width() * 0.6 + (at.y - rect.top()) / rect.height() * 0.4).clamp(0.0, 1.0));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), ink(rect.center()));
    for at in &outline {
        mesh.colored_vertex(*at, ink(*at));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// Pages that rise out of the lower edge of the banner and drift a little.
fn pages(ui: &Ui, hero: Rect, time: f32, t: f32) {
    let painter = ui.painter().with_clip_rect(hero.intersect(ui.clip_rect()));
    let p = pal();
    let paper = Color32::WHITE;
    let center = pos2(hero.right() - 150.0, hero.bottom() + 4.0);
    for ring in [150.0, 110.0, 70.0] {
        painter.circle_filled(center, ring * (0.8 + 0.2 * t), p.on_accent.gamma_multiply(0.055));
    }
    let sheet = |x: f32, y: f32, angle: f32, phase: f32, front: bool| {
        let drift = (time * 0.9 + phase).sin() * 3.0;
        let (sin, cos) = (angle * t + (time * 0.6 + phase).cos() * 0.6).to_radians().sin_cos();
        let origin = center + vec2(x * t, y + drift + (1.0 - t) * 70.0);
        let turn = |x: f32, y: f32| origin + vec2(x * cos - y * sin, x * sin + y * cos);
        let shape = |x0: f32, y0: f32, x1: f32, y1: f32| vec![turn(x0, y0), turn(x1, y0), turn(x1, y1), turn(x0, y1)];
        painter.add(Shape::convex_polygon(shape(-41.0, -53.0, 45.0, 63.0), Color32::from_black_alpha(38), Stroke::NONE));
        painter.add(Shape::convex_polygon(shape(-43.0, -58.0, 43.0, 60.0), if front { paper } else { theme::mix(paper, p.accent, 0.22) }, Stroke::NONE));
        let line = |x0: f32, y0: f32, x1: f32, y1: f32, color: Color32| painter.add(Shape::convex_polygon(shape(x0, y0, x1, y1), color, Stroke::NONE));
        let grey = Color32::from_gray(if front { 205 } else { 185 });
        line(-31.0, -45.0, if front { 6.0 } else { -4.0 }, -38.0, theme::mix(p.accent, Color32::WHITE, if front { 0.0 } else { 0.35 }));
        for (i, w) in [62.0, 54.0, 62.0, 40.0].iter().enumerate() {
            let y = -28.0 + i as f32 * 10.0;
            line(-31.0, y, -31.0 + w, y + 4.0, grey);
        }
    };
    sheet(-74.0, -18.0, -14.0, 0.0, false);
    sheet(74.0, -14.0, 13.0, 2.1, false);
    sheet(0.0, -44.0, -2.0, 4.0, true);
}

fn status(update: &UpdateStatus) -> Option<(Icon, String)> {
    Some(match update {
        UpdateStatus::Idle => return None,
        UpdateStatus::Checking => (Icon::Refresh, "Checking for updates…".into()),
        UpdateStatus::UpToDate(_) => (Icon::Check, "Up to date".into()),
        UpdateStatus::Downloading { version, fraction } => (Icon::Download, format!("Getting {version} · {:.0}%", fraction * 100.0)),
        UpdateStatus::Ready { version, .. } => (Icon::Download, format!("{version} is ready")),
        UpdateStatus::Applying => (Icon::Refresh, "Installing…".into()),
        UpdateStatus::Error(_) => (Icon::Alert, "Could not check for updates".into()),
    })
}

/// The banner. Returns true when its close button was clicked.
fn hero(app: &App, ui: &mut Ui, time: f32, t: f32, update: &UpdateStatus) -> bool {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, HERO), Sense::hover());
    let ink = p.on_accent;
    // Away from the ink, so that the text stays readable on every accent.
    let deep = theme::mix(p.accent, if ink.r() > 128 { Color32::BLACK } else { Color32::WHITE }, 0.34);
    gradient(ui, rect, p.accent, deep);
    pages(ui, rect, time, t);

    let logo = Rect::from_min_size(rect.min + vec2(EDGE, 37.0), Vec2::splat(76.0));
    let shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(70) };
    ui.painter().add(shadow.as_shape(logo.shrink(3.0), CornerRadius::same(18)));
    ui.painter().rect_filled(logo, CornerRadius::same(20), Color32::from_white_alpha(46));
    egui::Image::new(&app.logos.app).paint_at(ui, logo.shrink(5.0));

    let x = logo.right() + 18.0;
    let painter = ui.painter();
    let title = painter.layout_no_wrap("PDF Studio".into(), theme::heavy(29.0), ink);
    painter.galley(pos2(x, logo.top() - 4.0), title.clone(), ink);
    painter.text(pos2(x + 1.0, logo.top() - 2.0 + title.size().y), egui::Align2::LEFT_TOP, "Your documents, on your computer.", egui::FontId::proportional(13.0), ink.gamma_multiply(0.86));
    let mut left = x;
    let mut badge = |icon: Option<Icon>, text: String| {
        let galley = painter.layout_no_wrap(text, theme::bold(11.5), ink);
        let lead = if icon.is_some() { 17.0 } else { 0.0 };
        let r = Rect::from_min_size(pos2(left, logo.bottom() - 17.0), vec2(galley.size().x + lead + 18.0, 23.0));
        painter.rect(r, CornerRadius::same(12), ink.gamma_multiply(0.16), Stroke::new(1.0, ink.gamma_multiply(0.26)), StrokeKind::Inside);
        if let Some(icon) = icon {
            icons::paint(painter, Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), Vec2::splat(12.0)), icon, ink);
        }
        painter.galley(pos2(r.left() + 9.0 + lead, r.center().y - galley.size().y / 2.0), galley, ink);
        left = r.right() + 6.0;
    };
    badge(None, format!("Version {}", env!("CARGO_PKG_VERSION")));
    if let Some((icon, text)) = status(update) {
        badge(Some(icon), text);
    }

    let close = Rect::from_min_size(pos2(rect.right() - 44.0, rect.top() + 12.0), Vec2::splat(32.0));
    let response = ui.interact(close, ui.scope_id().with("about-close"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Close (Esc)");
    let over = anim::toggle(ui.ctx(), response.id, response.hovered());
    ui.painter().rect_filled(close, CornerRadius::same(10), Color32::from_black_alpha((50.0 + 50.0 * over) as u8));
    icons::paint(ui.painter(), close.shrink(8.5), Icon::Close, Color32::WHITE);
    response.clicked()
}

/// One thing the app can do; a click starts it.
fn feature(ui: &mut Ui, width: f32, tool: Tool, title: &str, text: &str) -> bool {
    let p = pal();
    let (icon, _, _) = tool.info();
    let (tone, ink) = tool.tone();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 60.0), Sense::click());
    let t = anim::toggle(ui.ctx(), response.id, response.hovered());
    ui.painter().rect(rect, CornerRadius::same(12), theme::mix(p.surface, p.surface2, t), Stroke::new(1.0, theme::mix(p.border, p.accent_text, 0.5 * t)), StrokeKind::Inside);
    let tile = Rect::from_center_size(pos2(rect.left() + 30.0, rect.center().y), Vec2::splat(36.0));
    ui.painter().rect_filled(tile, CornerRadius::same(10), tone);
    icons::paint(ui.painter(), tile.shrink(9.5), icon, ink);
    let x = tile.right() + 12.0;
    ui.painter().text(pos2(x, rect.center().y - 1.0), egui::Align2::LEFT_BOTTOM, title, theme::bold(13.5), p.text);
    ui.painter().text(pos2(x, rect.center().y + 2.0), egui::Align2::LEFT_TOP, text, egui::FontId::proportional(12.0), p.weak);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 18.0 + 3.0 * t, rect.center().y), Vec2::splat(14.0)), Icon::ChevronRight, p.accent_text.gamma_multiply(t));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A slightly turned rubber stamp.
fn stamp(ui: &Ui, center: egui::Pos2, t: f32) {
    if t <= 0.0 {
        return;
    }
    let p = pal();
    let ink = p.accent_text.gamma_multiply(0.8 * t);
    let angle = (-7.0f32).to_radians();
    let scale = 1.0 + 0.35 * (1.0 - t);
    let turn = |v: Vec2| center + egui::emath::Rot2::from_angle(angle) * (v * scale);
    for (half, radius, width) in [(vec2(66.0, 27.0), 10.0, 1.8), (vec2(61.5, 22.5), 7.0, 0.8)] {
        let mut line = Vec::new();
        for (i, corner) in [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)].into_iter().enumerate() {
            let middle = (half - Vec2::splat(radius)) * corner;
            line.extend((0..=6).map(|s| turn(middle + radius * Vec2::angled((180.0 + 90.0 * i as f32 + 15.0 * s as f32).to_radians()))));
        }
        ui.painter().add(Shape::closed_line(line, Stroke::new(width, ink)));
    }
    for (text, size, y) in [("MADE IN", 9.0, -9.5), ("CAGAYAN DE ORO", 11.5, 6.0)] {
        let galley = ui.painter().layout_no_wrap(text.into(), theme::heavy(size), ink);
        let at = turn(vec2(0.0, y) - galley.size() / 2.0);
        ui.painter().add(egui::epaint::TextShape::new(at, galley, ink).with_angle(angle));
    }
}

/// The signature line of a document, signed by the developer.
fn signed(ui: &mut Ui, texture: Option<&TextureHandle>, seconds: f32) {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 116.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(12), p.surface2, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let left = rect.left() + 18.0;
    let small = egui::FontId::proportional(11.5);
    ui.painter().text(pos2(left, rect.top() + 12.0), egui::Align2::LEFT_TOP, "Designed & developed by", small.clone(), p.weak);
    let base = rect.top() + 72.0;
    let end = rect.right() - 186.0;
    // Written from left to right, as if by hand.
    let written = if anim::enabled() { anim::ease_in_out((seconds - 0.35) / 1.3) } else { 1.0 };
    match texture {
        Some(texture) => {
            let size = texture.size_vec2();
            let k = (44.0 / size.y).min((end - left - 8.0) / size.x);
            let area = Rect::from_min_size(pos2(left - 2.0, base + 7.0 - size.y * k), vec2(size.x * k * written, size.y * k));
            ui.painter().image(texture.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(written, 1.0)), p.accent_text);
        }
        None => {
            let font = egui::FontId::new(26.0, egui::FontFamily::Name(theme::PDF_SERIF.into()));
            ui.painter().text(pos2(left, base - 2.0), egui::Align2::LEFT_BOTTOM, DEVELOPER, font, p.accent_text.gamma_multiply(written));
        }
    }
    ui.painter().hline(left..=end, base + 6.0, Stroke::new(1.0, p.btn_border));
    let name = ui.painter().layout_no_wrap(DEVELOPER.into(), theme::bold(12.0), p.text);
    let y = base + 13.0;
    ui.painter().galley(pos2(left, y), name.clone(), p.text);
    ui.painter().text(pos2(left + name.size().x + 6.0, y + 0.5), egui::Align2::LEFT_TOP, "·  IT, Robinsons Supermarket Corporation", small, p.weak);
    let pressed = if anim::enabled() { anim::ease_out(((seconds - 1.55) / 0.22).clamp(0.0, 1.0)) } else { 1.0 };
    stamp(ui, pos2(rect.right() - 94.0, rect.top() + 48.0), pressed);
}

/// Shows the window; false when it is finished.
pub fn show(state: &mut About, ctx: &egui::Context, app: &mut App) -> bool {
    let p = pal();
    if state.signature.is_none() {
        state.signature = handwriting(ctx, DEVELOPER);
    }
    let seconds = state.opened.elapsed().as_secs_f32();
    let (time, t) = if anim::enabled() { (seconds, anim::ease_out((seconds / 0.7).min(1.0))) } else { (0.0, 1.0) };
    if anim::enabled() {
        ctx.request_repaint_after(std::time::Duration::from_millis(if seconds < 2.2 { 1 } else { 33 }));
    }
    let snapshot = app.monitor.snapshot();
    let id = Id::unique("about");
    let shadow = egui::Shadow { offset: [0, 14], blur: 40, spread: 0, color: Color32::from_black_alpha(if p.dark { 140 } else { 50 }) };
    let frame = Frame::new().fill(p.surface).corner_radius(CornerRadius::same(RADIUS as u8)).shadow(shadow);
    let mut close = false;
    let mut start = None;
    let mut next = None;
    let response = egui::Modal::new(id).area(modals::modal_area(ctx, id)).frame(frame).backdrop_color(modals::backdrop(ctx, id, if p.dark { 150 } else { 90 })).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 0.0;
        close = hero(app, ui, time, t, &snapshot.update);
        Frame::new().inner_margin(Margin { left: EDGE as i8, right: EDGE as i8, top: 18, bottom: 18 }).show(ui, |ui| {
            let room = (ctx.content_rect().height() - HERO - 36.0 - 48.0).max(200.0);
            // Asks for last frame's height, as the other dialogs do.
            let key = id.with("content");
            let wanted: f32 = ctx.data(|d| d.get_temp(key)).unwrap_or(0.0);
            ui.spacing_mut().scroll.fade.strength = 0.0;
            theme::bar_in_margin(ui, 15.0);
            let out = ScrollArea::vertical().max_height(room).min_scrolled_height(wanted.min(room)).auto_shrink([false, true]).show(ui, |ui| {
                let column = (ui.available_width() - 10.0) / 2.0;
                for pair in [
                    [(Tool::Organize, "Organize", "Merge, reorder, rotate and split pages"), (Tool::EditPdf, "Edit", "Text, images, signatures and stamps")],
                    [(Tool::PdfToWord, "Convert", "To Word and back, images and OCR"), (Tool::Compress, "Compress", "Down to a size you choose")],
                ] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for (tool, title, text) in pair {
                            if feature(ui, column, tool, title, text) {
                                start = Some(tool);
                            }
                        }
                    });
                    ui.add_space(10.0);
                }
                ui.add_space(4.0);
                signed(ui, state.signature.as_ref(), seconds);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let folder = crate::paths::data_dir();
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    ui.painter().rect_filled(tile, CornerRadius::same(10), p.surface2);
                    icons::paint(ui.painter(), tile.shrink(9.5), Icon::FolderOpen, p.soft);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width() - 132.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(format!("App files · {}", crate::util::format_bytes(state.stored))).font(theme::bold(13.0)));
                        ui.add(egui::Label::new(RichText::new(folder.display().to_string()).size(12.0).color(p.weak)).truncate()).on_hover_text("Settings, signatures, the PDF engine and logs of this Windows user");
                    });
                    widgets::right_row(ui, |ui| {
                        if widgets::plain(ui, "Open folder").clicked() {
                            crate::util::open_path(&folder);
                        }
                    });
                });
                ui.add_space(8.0);
                widgets::footer(ui, |ui| {
                    if snapshot.ready.is_some() {
                        if widgets::primary(ui, Icon::Download, "Update now").clicked() {
                            next = Some(Modal::UpdateReady);
                        }
                    } else {
                        let busy = matches!(snapshot.update, UpdateStatus::Checking | UpdateStatus::Downloading { .. } | UpdateStatus::Applying);
                        if widgets::button_ex(ui, Some(Icon::Refresh), "Check for updates", Kind::Primary, !busy).clicked() {
                            app.monitor.send(Command::CheckUpdates);
                        }
                    }
                    if widgets::secondary(ui, Icon::Star, "Rate PDF Studio").clicked() {
                        next = Some(Modal::Review(Default::default()));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if widgets::button_ex(ui, Some(Icon::Copy), "Copy details", Kind::Ghost, true).on_hover_text("Version and folders, for the IT team").clicked() {
                            ui.ctx().copy_text(details());
                            app.notify("Details copied to the clipboard.", ToastKind::Success);
                        }
                    });
                });
            });
            if (out.content_size.y - wanted).abs() > 0.5 {
                ctx.data_mut(|d| d.insert_temp(key, out.content_size.y));
                ctx.request_repaint();
            }
        });
        // Drawn last, over the edge of the banner.
        ui.painter().rect_stroke(ui.min_rect(), CornerRadius::same(RADIUS as u8), Stroke::new(1.0, p.border), StrokeKind::Inside);
    });
    modals::remember_height(ctx, id, &response.response);
    close |= modals::dismissed(ctx, id, &response);
    if let Some(tool) = start {
        views::start_tool(app, ctx, tool);
        return false;
    }
    if next.is_some() {
        app.modal = next;
        return false;
    }
    !close
}
