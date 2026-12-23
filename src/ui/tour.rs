//! The quick tour: dims the window, lights up one part of it at a time and explains it.
//!
//! Widgets worth pointing at call [`mark`] with a name; the tour looks the rectangles up when it draws.

use egui::{Color32, CornerRadius, Id, Key, Modifiers, Order, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::app::{App, Mode};
use super::icons::{self, Icon};
use super::theme::{self, pal};
use super::widgets::{self, Kind};
use super::anim;

pub struct Tour {
    step: usize,
    /// Where to return to afterwards.
    back: Option<Mode>,
    /// "Don't show at startup".
    hide: Option<bool>,
}

impl Tour {
    pub fn new(step: usize) -> Tour {
        Tour { step: step.min(STEPS.len() - 1), back: None, hide: None }
    }
}

struct Step {
    icon: Icon,
    title: &'static str,
    body: &'static str,
    mode: Mode,
    /// Name of the part to light up; none puts the card in the middle.
    target: Option<&'static str>,
}

const STEPS: [Step; 11] = [
    Step { icon: Icon::Wand, title: "Welcome to PDF Studio", body: "A one-minute look around. Use Next or the arrow keys, and press Esc or click outside to leave at any time.", mode: Mode::Home, target: None },
    Step {
        icon: Icon::Menu,
        title: "Everything starts here",
        body: "The sidebar takes you to every part of the app. Ctrl+1 to Ctrl+5 do the same. Drag its edge to change the width, or press Ctrl+B to shrink it to icons.",
        mode: Mode::Home,
        target: Some("navigation"),
    },
    Step {
        icon: Icon::FolderOpen,
        title: "Open your files",
        body: "Choose documents here, press Ctrl+O, or drop files anywhere on the window. PDFs, pictures and Word files can be mixed.",
        mode: Mode::Home,
        target: Some("open"),
    },
    Step { icon: Icon::Grid, title: "Or start with a task", body: "Pick what you want to do. Each card opens the right tool and asks for the file it needs.", mode: Mode::Home, target: Some("tasks") },
    Step {
        icon: Icon::Layers,
        title: "Arrange pages",
        body: "The pages of everything you open appear here. Click to select, Ctrl-click for several, and drag them into order. You can also rotate, duplicate, delete and add pages.",
        mode: Mode::Workspace,
        target: Some("pages"),
    },
    Step {
        icon: Icon::Download,
        title: "Save the result",
        body: "Merge & export makes one PDF from the pages in order, with optional page numbers, watermark, paper size and password.",
        mode: Mode::Workspace,
        target: Some("export"),
    },
    Step {
        icon: Icon::FilePen,
        title: "Edit what a PDF says",
        body: "Edit PDF opens in a tab of its own. Click text to change it where it stands, move or replace pictures, and add text, signatures, highlights and stamps.",
        mode: Mode::Workspace,
        target: Some("nav-edit"),
    },
    Step {
        icon: Icon::Crop,
        title: "Touch up photos",
        body: "Photo Editing crops, turns, resizes and corrects pictures, several at once if you like. The original files are never changed.",
        mode: Mode::Workspace,
        target: Some("nav-photo"),
    },
    Step {
        icon: Icon::Shapes,
        title: "Design something new",
        body: "The Design Studio makes slides, posters, signs and posts. Choose one of the templates in the colours you like, add components, pictures and text, present on the whole screen, and export as PDF, PowerPoint or pictures.",
        mode: Mode::Workspace,
        target: Some("nav-design"),
    },
    Step {
        icon: Icon::Wand,
        title: "Convert files",
        body: "PDF to Word, PDF to pictures, Word to PDF, compressing, splitting and reading text from scans are all on this page.",
        mode: Mode::Convert,
        target: Some("conversions"),
    },
    Step { icon: Icon::Help, title: "Help is always up here", body: "The question mark (or F1) starts this tour again, the keyboard lists every shortcut, and the sun or moon changes the theme.", mode: Mode::Home, target: Some("help") },
];

const CARD: f32 = 372.0;

fn aim() -> Id {
    Id::unique("tour-target")
}

/// Tells the tour where something is. While it is the one being shown, it is scrolled into view.
pub fn mark(ui: &Ui, name: &'static str, rect: Rect) {
    let ctx = ui.ctx();
    let Some((target, since)) = ctx.data(|d| d.get_temp::<(&'static str, f64)>(aim())) else { return };
    if target != name {
        return;
    }
    if ctx.input(|i| i.time) - since < 0.4 && !ui.clip_rect().contains_rect(rect) {
        ui.scroll_to_rect(rect, Some(if rect.height() > ui.clip_rect().height() { egui::Align::Min } else { egui::Align::Center }));
    }
    let seen = rect.intersect(ui.clip_rect());
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(aim().with("rect"), (seen, pass)));
}

/// Everything but a rectangle with round corners.
fn around(hole: Rect, screen: Rect, color: Color32) -> egui::Mesh {
    const STEPS: usize = 8;
    let r = 12.0f32.min(hole.width() / 2.0).min(hole.height() / 2.0);
    let corners = [(hole.right_top(), vec2(-r, r)), (hole.right_bottom(), vec2(-r, -r)), (hole.left_bottom(), vec2(r, -r)), (hole.left_top(), vec2(r, r))];
    let outer = [screen.right_top(), screen.right_bottom(), screen.left_bottom(), screen.left_top()];
    let mut mesh = egui::Mesh::default();
    for ((corner, inset), far) in corners.into_iter().zip(outer) {
        mesh.colored_vertex(far, color);
        let first = mesh.vertices.len() as u32 - 1;
        let from = first as f32 / (STEPS + 2) as f32 - 1.0;
        for i in 0..=STEPS {
            let (sin, cos) = ((from + i as f32 / STEPS as f32) * std::f32::consts::FRAC_PI_2).sin_cos();
            mesh.colored_vertex(corner + inset + vec2(cos, sin) * r, color);
            if i > 0 {
                mesh.add_triangle(first, first + i as u32, first + i as u32 + 1);
            }
        }
    }
    let n = mesh.vertices.len() as u32;
    let each = STEPS as u32 + 2;
    for k in 0..4 {
        let (far, last) = (k * each, k * each + each - 1);
        let (next_far, next) = ((far + each) % n, (far + each) % n + 1);
        mesh.add_triangle(far, last, next);
        mesh.add_triangle(far, next, next_far);
    }
    mesh
}

/// Draws the tour; returns false when it is over.
pub fn show(ctx: &egui::Context, app: &mut App, tour: &mut Tour) -> bool {
    let p = pal();
    let back = *tour.back.get_or_insert(app.mode);
    let first_time = !app.prefs.tour_seen;
    let hide = tour.hide.get_or_insert(app.prefs.hide_guide || first_time);
    let step = &STEPS[tour.step];
    if app.mode != step.mode {
        app.set_mode(step.mode);
    }
    let wanted = step.target.unwrap_or("");
    let now = ctx.input(|i| i.time);
    let since = match ctx.data(|d| d.get_temp::<(&'static str, f64)>(aim())) {
        Some((name, since)) if name == wanted => since,
        _ => {
            ctx.data_mut(|d| d.insert_temp(aim(), (wanted, now)));
            now
        }
    };
    let screen = ctx.content_rect();
    let marked = ctx.data(|d| d.get_temp::<(Rect, u64)>(aim().with("rect"))).filter(|(r, pass)| step.target.is_some() && pass + 1 >= ctx.cumulative_pass_nr() && r.is_positive()).map(|r| r.0);
    if step.target.is_some() && marked.is_none() && now - since < 0.4 {
        // The page is still sliding in.
        ctx.request_repaint();
    }

    // The light glides from one part to the next.
    let goal = marked.map(|r| r.expand(8.0).intersect(screen.shrink(3.0)));
    let light_id = Id::unique("tour-light");
    let start = Rect::from_center_size(screen.center(), Vec2::ZERO);
    let mut light: Rect = ctx.data(|d| d.get_temp(light_id)).unwrap_or(start);
    let target = goal.unwrap_or(Rect::from_center_size(light.center(), Vec2::ZERO));
    let dt = anim::dt(ctx);
    let (mut a, mut b) = (light.min, light.max);
    let moving = anim::follow(&mut a, target.min, dt, 14.0) | anim::follow(&mut b, target.max, dt, 14.0);
    light = Rect::from_min_max(a, b);
    if moving {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(light_id, light));

    let mut go: i32 = 0;
    let mut over = false;
    let shade = anim::appear(ctx, light_id.with("shade"), 0.25);
    let area = egui::Area::new(Id::unique("tour-shade")).order(Order::Foreground).fixed_pos(screen.min).constrain(false).fade_in(false).interactable(true);
    area.show(ctx, |ui| {
        let (_, response) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
        let dark = Color32::from_black_alpha((if p.dark { 175.0 } else { 130.0 } * shade) as u8);
        let painter = ui.painter();
        if light.width() < 6.0 || light.height() < 6.0 {
            painter.rect_filled(screen, CornerRadius::ZERO, dark);
        } else {
            painter.add(egui::Shape::mesh(around(light, screen, dark)));
            let pulse = if anim::enabled() { (now * 2.6).sin() as f32 * 0.5 + 0.5 } else { 0.5 };
            painter.rect_stroke(light, CornerRadius::same(12), Stroke::new(2.0, p.accent), StrokeKind::Outside);
            painter.rect_stroke(light.expand(2.0 + 3.0 * pulse), CornerRadius::same(15), Stroke::new(2.0, p.accent.gamma_multiply(0.45 * (1.0 - pulse))), StrokeKind::Outside);
            if anim::enabled() {
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
        }
        if response.clicked() {
            // Clicking the lit part goes on; anywhere else leaves.
            match response.interact_pointer_pos() {
                Some(at) if goal.is_some_and(|g| g.contains(at)) => go = 1,
                _ => over = true,
            }
        }
    });

    // The card stands where it covers the least.
    let card_id = Id::unique("tour-card");
    let height: f32 = ctx.data(|d| d.get_temp(card_id.with("height"))).unwrap_or(230.0);
    let size = vec2(CARD, height);
    let place = match goal {
        None => screen.center() - size / 2.0,
        Some(g) => {
            const GAP: f32 = 16.0;
            let middle_y = (g.center().y - height / 2.0).clamp(screen.top() + 12.0, (screen.bottom() - height - 12.0).max(screen.top() + 12.0));
            let middle_x = (g.center().x - CARD / 2.0).clamp(screen.left() + 12.0, (screen.right() - CARD - 12.0).max(screen.left() + 12.0));
            if g.right() + GAP + CARD < screen.right() - 8.0 {
                pos2(g.right() + GAP, middle_y)
            } else if g.bottom() + GAP + height < screen.bottom() - 8.0 {
                pos2(middle_x, g.bottom() + GAP)
            } else if g.top() - GAP - height > screen.top() + 8.0 {
                pos2(middle_x, g.top() - GAP - height)
            } else if g.left() - GAP - CARD > screen.left() + 8.0 {
                pos2(g.left() - GAP - CARD, middle_y)
            } else {
                // Large parts: inside, at the lower right.
                pos2(g.right() - CARD - 20.0, g.bottom().min(screen.bottom()) - height - 20.0)
            }
        }
    };
    let mut at = ctx.data(|d| d.get_temp(card_id.with("at"))).unwrap_or(place);
    if anim::follow(&mut at, place, dt, 14.0) {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(card_id.with("at"), at));
    let last = tour.step + 1 == STEPS.len();
    let card = egui::Area::new(card_id).order(Order::Tooltip).fixed_pos(at).constrain(false).show(ctx, |ui| {
        let frame = egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(18)).shadow(egui::Shadow { offset: [0, 12], blur: 34, spread: 0, color: Color32::from_black_alpha(90) });
        frame.show(ui, |ui| {
            ui.set_width(CARD - 36.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal(|ui| {
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                ui.painter().rect_filled(tile, CornerRadius::same(11), p.accent_soft);
                icons::paint(ui.painter(), tile.shrink(10.0), step.icon, p.accent_text);
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(format!("{} of {}", tour.step + 1, STEPS.len())).font(theme::bold(11.0)).color(p.accent_text));
                    ui.add(egui::Label::new(RichText::new(step.title).font(theme::bold(16.0)).color(p.text)).wrap());
                });
            });
            ui.add(egui::Label::new(RichText::new(step.body).size(13.0).color(p.soft).line_height(Some(19.0))).wrap());
            if tour.step == 0 || last {
                widgets::check(ui, hide, "Don't show this when the app starts");
            }
            let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
            let done = anim::value(ctx, card_id.with("progress"), (tour.step + 1) as f32 / STEPS.len() as f32, 0.25);
            ui.painter().rect_filled(track, CornerRadius::same(2), p.surface2);
            ui.painter().rect_filled(Rect::from_min_size(track.min, vec2(track.width() * done, 4.0)), CornerRadius::same(2), p.accent);
            ui.horizontal(|ui| {
                if !last && widgets::button_ex(ui, None, "Skip", Kind::Ghost, true).clicked() {
                    over = true;
                }
                widgets::right_row(ui, |ui| {
                    if widgets::button_ex(ui, Some(if last { Icon::Check } else { Icon::ArrowRight }), if last { "Done" } else { "Next" }, Kind::Primary, true).clicked() {
                        go = 1;
                    }
                    if tour.step > 0 && widgets::plain(ui, "Back").clicked() {
                        go = -1;
                    }
                });
            });
        });
    });
    let drawn = card.response.rect.height();
    if (drawn - height).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(card_id.with("height"), drawn));
        ctx.request_repaint();
    }

    let pressed = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    if pressed(Key::ArrowRight) || pressed(Key::Enter) || pressed(Key::Space) {
        go = 1;
    }
    if pressed(Key::ArrowLeft) {
        go = -1;
    }
    if pressed(Key::Escape) {
        over = true;
    }
    match go {
        1 if last => over = true,
        1 => tour.step += 1,
        -1 => tour.step = tour.step.saturating_sub(1),
        _ => {}
    }
    if !over {
        if go != 0 {
            ctx.request_repaint();
        }
        return true;
    }
    app.prefs.hide_guide = *hide;
    app.prefs.tour_seen = true;
    app.save_prefs();
    ctx.data_mut(|d| {
        d.remove::<(&'static str, f64)>(aim());
        d.remove::<(Rect, u64)>(aim().with("rect"));
        d.remove::<Rect>(light_id);
        d.remove::<egui::Pos2>(card_id.with("at"));
    });
    app.set_mode(back);
    false
}
