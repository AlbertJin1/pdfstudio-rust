//! Pictures of layers and slides, kept until something changes.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use egui::{Color32, ColorImage, Context, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2, pos2, vec2};

use crate::design::raster::Canvas;
use crate::design::render::{self, Xf};
use crate::design::{Way, Assets, Design, Fill, Item, Kind, P, Slide};

struct Cached {
    item: Item,
    scale: f32,
    texture: TextureHandle,
    /// Where the picture lies, in the coordinates of the layer.
    rect: [f32; 4],
    used: u64,
}

struct Small {
    slide: Slide,
    width: u32,
    size: P,
    texture: TextureHandle,
    used: u64,
}

#[derive(Default)]
pub struct Paint {
    layers: HashMap<u64, Cached>,
    backs: HashMap<u64, (Slide, u32, P, TextureHandle, u64)>,
    slides: HashMap<u64, Small>,
    art: HashMap<String, (TextureHandle, Vec2)>,
    /// Pictures for tiles that threads are drawing, and those that are ready.
    asked: HashSet<String>,
    ready: Arc<Mutex<Vec<(String, Canvas, Vec2)>>>,
    running: Arc<AtomicUsize>,
    frame: u64,
    /// Small pictures that may still be drawn in this frame.
    budget: u32,
    /// While zooming, the old pictures are stretched instead of drawn anew.
    pub hold: bool,
}

pub use crate::design::show::Pose;

pub fn texture(ctx: &Context, name: &str, canvas: &Canvas) -> TextureHandle {
    let image = ColorImage::new([canvas.w, canvas.h], canvas.px.iter().map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3])).collect());
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}

/// True when both look the same apart from place, turn and opacity.
fn alike(a: &Item, b: &Item) -> bool {
    // Lines with corners follow the edges of the slide.
    let turned = matches!(&a.kind, Kind::Line(l) if l.way != Way::Straight) && a.angle != b.angle;
    !turned && a.w == b.w && a.h == b.h && a.flip == b.flip && a.shadow == b.shadow && (a.shadow.is_none() || a.angle == b.angle) && a.kind == b.kind
}

impl Paint {
    pub fn frame(&mut self) {
        self.frame += 1;
        self.budget = 2;
        let now = self.frame;
        self.layers.retain(|_, c| now - c.used < 240);
        self.backs.retain(|_, c| now - c.4 < 240);
        self.slides.retain(|_, c| now - c.used < 2000);
    }

    /// Paints one layer. `scale` is screen points per unit.
    pub fn layer(&mut self, painter: &Painter, item: &Item, assets: &Assets, origin: Pos2, scale: f32, pose: Pose) {
        let ctx = painter.ctx().clone();
        let wanted = (scale * ctx.pixels_per_point()).min(3200.0 / item.w.max(item.h).max(1.0));
        let frame = self.frame;
        let fresh = self.layers.get(&item.id).is_some_and(|c| alike(&c.item, item) && ((c.scale - wanted).abs() < 1e-4 || self.hold));
        if !fresh {
            let Some(l) = render::layer(item, assets, &Xf::scale(wanted), item.angle, false, None) else { return };
            let rect = [l.x as f32 / wanted, l.y as f32 / wanted, l.canvas.w as f32 / wanted, l.canvas.h as f32 / wanted];
            self.layers.insert(item.id, Cached { item: item.clone(), scale: wanted, texture: texture(&ctx, "design-layer", &l.canvas), rect, used: frame });
        }
        let Some(c) = self.layers.get_mut(&item.id) else { return };
        c.used = frame;
        let r = c.rect;
        // The place while presenting may be another one than on the slide.
        let [px, py, pw, ph, angle] = pose.place.unwrap_or([item.x, item.y, item.w, item.h, item.angle]);
        let stretch = [pw / item.w.max(0.01), ph / item.h.max(0.01)];
        let (sin, cos) = (angle + pose.turn).to_radians().sin_cos();
        let middle = pos2(origin.x + (px + pw / 2.0) * scale, origin.y + (py + ph / 2.0) * scale);
        let to = |p: P| {
            let (x, y) = ((p[0] - item.w / 2.0) * stretch[0] * scale, (p[1] - item.h / 2.0) * stretch[1] * scale);
            middle + vec2(x * cos - y * sin, x * sin + y * cos)
        };
        let shift = vec2(pose.shift[0], pose.shift[1]) * scale;
        let cut = pose.cut.clamp(0.0, 1.0);
        let mut mesh = Mesh::with_texture(c.texture.id());
        let color = Color32::WHITE.gamma_multiply((item.opacity * pose.alpha).clamp(0.0, 1.0));
        let ppp = ctx.pixels_per_point();
        for (p, uv) in [([r[0], r[1]], pos2(0.0, 0.0)), ([r[0] + r[2] * cut, r[1]], pos2(cut, 0.0)), ([r[0] + r[2] * cut, r[1] + r[3]], pos2(cut, 1.0)), ([r[0], r[1] + r[3]], pos2(0.0, 1.0))] {
            let mut at = middle + (to(p) - middle) * pose.grow + shift;
            // Upright layers sit exactly on the pixels of the screen, which keeps their text sharp.
            if angle == 0.0 && pose.turn == 0.0 && pose.grow == 1.0 && pose.place.is_none() && c.scale == wanted {
                let corner = to([r[0], r[1]]) + shift;
                let snapped = pos2((corner.x * ppp).round() / ppp, (corner.y * ppp).round() / ppp);
                at += snapped - corner;
            }
            mesh.vertices.push(egui::epaint::Vertex { pos: at, uv, color });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        painter.add(Shape::mesh(mesh));
    }

    /// Paints the background of a slide.
    pub fn back(&mut self, painter: &Painter, slide: &Slide, design: &Design, rect: Rect, tint: Color32) {
        let ctx = painter.ctx().clone();
        // Backgrounds are soft; photos get the full sharpness.
        let width = (rect.width() * ctx.pixels_per_point() * if slide.picture.is_empty() && !matches!(slide.fill, Fill::Pattern { .. }) { 0.5 } else { 1.0 }).clamp(16.0, 2600.0) as u32;
        let good = self.backs.get(&slide.id).is_some_and(|(s, w, size, _, _)| s.fill == slide.fill && s.picture == slide.picture && s.picture_alpha == slide.picture_alpha && *size == design.size && (*w == width || self.hold));
        if !good {
            let plain = Slide { items: Vec::new(), ..slide.clone() };
            let canvas = render::backdrop(&plain, &design.assets, design.size, width as f32 / design.size[0]);
            self.backs.insert(slide.id, (plain, width, design.size, texture(&ctx, "design-back", &canvas), self.frame));
        }
        if let Some(b) = self.backs.get_mut(&slide.id) {
            b.4 = self.frame;
            painter.image(b.3.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        }
    }

    pub fn slide(&mut self, painter: &Painter, slide: &Slide, design: &Design, origin: Pos2, scale: f32, tint: Color32, pose: impl Fn(&Item) -> Pose) {
        let rect = Rect::from_min_size(origin, vec2(design.size[0], design.size[1]) * scale);
        self.back(painter, slide, design, rect, tint);
        for item in slide.items.iter().filter(|i| !i.hidden) {
            let mut p = pose(item);
            p.alpha *= tint.a() as f32 / 255.0;
            if p.alpha > 0.004 {
                self.layer(painter, item, &design.assets, origin, scale, p);
            }
        }
    }

    /// Small picture of a slide. The last one stays until there is time for a new one.
    pub fn thumb(&mut self, ctx: &Context, slide: &Slide, design: &Design, width: f32, busy: bool) -> Option<TextureHandle> {
        let width = (width * ctx.pixels_per_point()).round().max(8.0) as u32;
        let frame = self.frame;
        let good = self.slides.get(&slide.id).is_some_and(|s| s.width == width && s.size == design.size && s.slide == *slide);
        if !good {
            if self.budget > 0 && !(busy && self.slides.contains_key(&slide.id)) {
                self.budget -= 1;
                let canvas = render::slide(slide, &design.assets, design.size, width as f32 / design.size[0], false);
                self.slides.insert(slide.id, Small { slide: slide.clone(), width, size: design.size, texture: texture(ctx, "design-thumb", &canvas), used: frame });
            } else {
                ctx.request_repaint();
            }
        }
        let s = self.slides.get_mut(&slide.id)?;
        s.used = frame;
        Some(s.texture.clone())
    }

    /// Picture for a tile, drawn once per name. None until its turn has come.
    pub fn art(&mut self, ctx: &Context, key: &str, room: Vec2, make: impl FnOnce() -> (Slide, Assets, P)) -> Option<(TextureHandle, Vec2)> {
        let key = format!("{key}@{:.0}x{:.0}", room.x, room.y);
        if let Some(found) = self.art.get(&key) {
            return Some(found.clone());
        }
        if self.budget == 0 {
            ctx.request_repaint();
            return None;
        }
        self.budget -= 1;
        let (slide, assets, size) = make();
        let k = (room.x / size[0]).min(room.y / size[1]);
        let canvas = render::slide(&slide, &assets, size, k * ctx.pixels_per_point(), slide.fill == Fill::None);
        let made = (texture(ctx, "design-art", &canvas), vec2(size[0], size[1]) * k);
        self.art.insert(key, made.clone());
        Some(made)
    }

    /// The same for pictures that take longer: they are drawn by other threads, a few at a time.
    pub fn later(&mut self, ctx: &Context, key: &str, room: Vec2, make: impl FnOnce() -> (Slide, Assets, P) + Send + 'static) -> Option<(TextureHandle, Vec2)> {
        let done = self.ready.lock().map(|mut r| std::mem::take(&mut *r)).unwrap_or_default();
        for (key, canvas, size) in done {
            self.asked.remove(&key);
            self.art.insert(key, (texture(ctx, "design-art", &canvas), size));
        }
        let key = format!("{key}@{:.0}x{:.0}", room.x, room.y);
        if let Some(found) = self.art.get(&key) {
            return Some(found.clone());
        }
        // Threads ask for a new frame when they are done, and then the next pictures get their turn.
        if self.running.load(Ordering::Relaxed) < 4 && self.asked.insert(key.clone()) {
            self.running.fetch_add(1, Ordering::Relaxed);
            let (ctx, ready, running, ppp) = (ctx.clone(), self.ready.clone(), self.running.clone(), ctx.pixels_per_point());
            std::thread::spawn(move || {
                let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let (slide, assets, size) = make();
                    let k = (room.x / size[0]).min(room.y / size[1]);
                    (render::slide(&slide, &assets, size, k * ppp, slide.fill == Fill::None), vec2(size[0], size[1]) * k)
                }));
                if let (Ok((canvas, size)), Ok(mut ready)) = (drawn, ready.lock()) {
                    ready.push((key, canvas, size));
                }
                running.fetch_sub(1, Ordering::Relaxed);
                ctx.request_repaint();
            });
        }
        None
    }

    /// Forgets everything that shows a picture which has been painted anew.
    pub fn renew(&mut self, asset: &str) {
        let shows = |i: &Item| matches!(&i.kind, Kind::Picture(p) if p.asset == asset);
        self.layers.retain(|_, c| !shows(&c.item));
        self.backs.retain(|_, b| b.0.picture != asset);
        self.slides.retain(|_, s| s.slide.picture != asset && !s.slide.items.iter().any(shows));
        self.forget_art(&format!("photo{asset}"));
    }

    pub fn has_art(&self, key: &str, room: Vec2) -> bool {
        self.art.contains_key(&format!("{key}@{:.0}x{:.0}", room.x, room.y))
    }

    pub fn forget_art(&mut self, start: &str) {
        self.art.retain(|k, _| !k.starts_with(start));
    }
}
