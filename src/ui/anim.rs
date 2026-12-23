//! Small motion helpers. Every animation in the app goes through here, so "Reduce motion" turns them all off.

use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, Context, Id, Pos2, Rect, Ui, UiBuilder, vec2};

static REDUCED: AtomicBool = AtomicBool::new(false);

pub fn set_reduced(reduced: bool) {
    REDUCED.store(reduced, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    !REDUCED.load(Ordering::Relaxed)
}

/// Fast start, soft landing.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Seconds since the last frame, limited so that an idle pause never makes things jump.
pub fn dt(ctx: &Context) -> f32 {
    ctx.input(|i| i.stable_dt).min(0.034)
}

/// Eased 0 → 1 progress since `id` first appeared. Something that was not shown last frame starts over.
pub fn appear(ctx: &Context, id: Id, secs: f32) -> f32 {
    if !enabled() {
        return 1.0;
    }
    let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
    let start = ctx.data_mut(|d| {
        let slot: &mut (f64, u64) = d.get_temp_mut_or_insert_with(id, || (now, pass));
        if pass > slot.1 + 1 {
            slot.0 = now;
        }
        slot.1 = pass;
        slot.0
    });
    let t = ((now - start) as f32 / secs).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    ease_out(t)
}

/// Moves towards `target` with a soft landing.
pub fn value(ctx: &Context, id: Id, target: f32, secs: f32) -> f32 {
    ctx.animate_value_with_time(id, target, if enabled() { secs } else { 0.0 })
}

/// Hover/active cross-fade amount, 0 to 1.
pub fn toggle(ctx: &Context, id: Id, on: bool) -> f32 {
    ease_in_out(ctx.animate_bool_with_time(id, on, if enabled() { 0.13 } else { 0.0 }))
}

/// Pulls a point towards its target. Returns true while it is still travelling.
pub fn follow(point: &mut Pos2, target: Pos2, dt: f32, speed: f32) -> bool {
    let delta = target - *point;
    if !enabled() || delta.length() < 0.4 {
        *point = target;
        return false;
    }
    *point += delta * (1.0 - (-dt * speed).exp());
    true
}

/// Blend that also handles transparent colours.
pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Runs `add` in the remaining space, fading and rising into place when `key` changes.
pub fn page<R>(ui: &mut Ui, key: impl std::hash::Hash, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = Id::unique(("page-transition", egui::util::hash(key)));
    let t = appear(ui.ctx(), id, 0.24);
    let rect: Rect = ui.available_rect_before_wrap().translate(vec2(0.0, (1.0 - t) * 14.0));
    ui.scope_builder(UiBuilder::new().id_salt("page").max_rect(rect), |ui| {
        ui.multiply_opacity(t);
        add(ui)
    })
    .inner
}
