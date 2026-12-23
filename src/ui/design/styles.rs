//! Ready-made looks for shapes, text, pictures, lines, tables and charts, in the colours of the design.

use super::panels;
use crate::design::text::{Effect, Text};
use crate::design::{Assets, Border, Dash, Fill, Item, Kind, Look, P, Pattern, Rgb, Shadow, Slide, Tip};

pub struct Ready {
    pub name: &'static str,
    pub apply: Box<dyn Fn(&mut Item)>,
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

fn light(c: Rgb) -> f32 {
    0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32
}

/// The colour of the look that is easiest to read on a surface.
fn readable(on: Rgb, look: &Look) -> Rgb {
    let far = |c: &Rgb| (light(*c) - light(on)).abs() as i32;
    [look.colors[0], look.colors[2]].into_iter().max_by_key(far).unwrap_or([0; 3])
}

fn letters(t: &mut Text, color: Rgb) {
    t.restyle(|s| s.color = color);
}

/// Looks that fit a layer. `u` is the size of things on this design.
pub fn all(item: &Item, look: &Look, u: f32) -> Vec<Ready> {
    let mut out: Vec<Ready> = Vec::new();
    let [bg, surface, ink, quiet, a, b] = look.colors;
    let soft = Shadow { x: 0.0, y: 12.0 * u, blur: 34.0 * u, color: [0; 3], alpha: 0.28 };
    let line = |width: f32, color: Rgb, dash: Dash| Border { width: width * u, color, dash };
    match &item.kind {
        Kind::Shape(s) if s.code.is_empty() => {
            let mut add = |name, fill: Fill, border: Border, shadow: Option<Shadow>, words: Rgb| {
                out.push(Ready {
                    name,
                    apply: Box::new(move |i| {
                        i.shadow = shadow;
                        if let Kind::Shape(s) = &mut i.kind {
                            (s.fill, s.border) = (fill, border);
                            letters(&mut s.text, words);
                        }
                    }),
                });
            };
            let none = Border::default();
            let pale = |c: Rgb| mix(bg, c, 0.16);
            let grad = |from, to, angle| Fill::Gradient { from, to, angle, radial: false };
            add("Accent", Fill::Solid(a), none, None, readable(a, look));
            add("Second accent", Fill::Solid(b), none, None, readable(b, look));
            add("Dark", Fill::Solid(ink), none, None, bg);
            add("Card", Fill::Solid(surface), none, Some(soft), ink);
            add("Pale", Fill::Solid(pale(a)), none, None, ink);
            add("Pale with border", Fill::Solid(pale(a)), line(4.0, a, Dash::Solid), None, ink);
            add("Outline", Fill::None, line(6.0, a, Dash::Solid), None, ink);
            add("Dashed", Fill::None, line(5.0, a, Dash::Dashed), None, ink);
            add("Gradient", grad(a, b, 45.0), none, None, readable(mix(a, b, 0.5), look));
            add("Shine", grad(mix(a, [255; 3], 0.35), mix(a, [0; 3], 0.18), 90.0), none, Some(soft), readable(a, look));
            add("Glow", Fill::Solid(a), none, Some(Shadow { x: 0.0, y: 0.0, blur: 50.0 * u, color: a, alpha: 0.85 }), readable(a, look));
            add("Hard shadow", Fill::Solid(b), line(5.0, ink, Dash::Solid), Some(Shadow { x: 12.0 * u, y: 12.0 * u, blur: 0.0, color: ink, alpha: 1.0 }), readable(b, look));
            add("Dots", Fill::Pattern { pattern: Pattern::Dots, ink: mix(a, bg, 0.45), paper: a, size: 36.0 * u }, none, None, readable(a, look));
            add("Stripes", Fill::Pattern { pattern: Pattern::Stripes, ink: pale(a), paper: mix(bg, a, 0.32), size: 34.0 * u }, none, None, ink);
            add("Night", grad(ink, mix(ink, a, 0.55), 60.0), none, None, bg);
            add("Quiet", Fill::Solid(mix(bg, quiet, 0.2)), none, None, ink);
        }
        Kind::Text(_) => {
            let mut add = |name, color: Rgb, effect: Effect, shadow: Option<Shadow>, spacing: Option<f32>, bold: Option<bool>| {
                out.push(Ready {
                    name,
                    apply: Box::new(move |i| {
                        i.shadow = shadow;
                        if let Kind::Text(t) = &mut i.kind {
                            t.effect = effect;
                            t.spacing = spacing.unwrap_or(0.0);
                            t.restyle(|s| {
                                s.color = color;
                                s.bold = bold.unwrap_or(s.bold);
                            });
                        }
                    }),
                });
            };
            add("Plain", ink, Effect::None, None, None, None);
            add("Accent", a, Effect::None, None, None, Some(true));
            add("Quiet", quiet, Effect::None, None, None, Some(false));
            add("Wide", ink, Effect::None, None, Some(180.0), Some(true));
            add("Outline", a, Effect::Outline, None, None, Some(true));
            add("Marked", readable(b, look), Effect::Highlight(b), None, None, Some(true));
            add("Soft shadow", ink, Effect::None, Some(Shadow { y: 8.0 * u, blur: 16.0 * u, alpha: 0.4, ..soft }), None, Some(true));
            add("Echo", a, Effect::Echo(b), None, None, Some(true));
            add("Splice", ink, Effect::Splice(a), None, None, Some(true));
            add("Block", a, Effect::Block(ink), None, None, Some(true));
            add("Sticker", a, Effect::Sticker(if light(bg) > 128.0 { mix(ink, bg, 0.1) } else { [255; 3] }), None, None, Some(true));
            add("Neon", [255; 3], Effect::Neon(a), None, None, Some(true));
        }
        Kind::Picture(p) => {
            let mask = p.mask;
            let mut add = |name, round: f32, border: Border, shadow: Option<Shadow>, angle: Option<f32>| {
                out.push(Ready {
                    name,
                    apply: Box::new(move |i| {
                        i.shadow = shadow;
                        let half = i.w.min(i.h) / 2.0;
                        if let Some(a) = angle {
                            i.angle = a;
                        }
                        if let Kind::Picture(p) = &mut i.kind {
                            (p.radius, p.border, p.mask) = (round * half, border, mask);
                        }
                    }),
                });
            };
            let none = Border::default();
            add("Plain", 0.0, none, None, Some(0.0));
            add("Soft corners", 0.16, none, None, None);
            add("Round corners", 0.4, none, None, None);
            add("Floating", 0.16, none, Some(soft), None);
            add("White frame", 0.0, line(18.0, [255; 3], Dash::Solid), Some(soft), None);
            add("Tilted photo", 0.0, line(18.0, [255; 3], Dash::Solid), Some(soft), Some(356.0));
            add("Accent frame", 0.12, line(10.0, a, Dash::Solid), None, None);
            add("Hard shadow", 0.0, line(6.0, ink, Dash::Solid), Some(Shadow { x: 16.0 * u, y: 16.0 * u, blur: 0.0, color: a, alpha: 1.0 }), None);
        }
        Kind::Line(_) => {
            let mut add = |name, stroke: Border, start: Tip, end: Tip| {
                out.push(Ready {
                    name,
                    apply: Box::new(move |i| {
                        if let Kind::Line(l) = &mut i.kind {
                            (l.stroke, l.start, l.end) = (stroke, start, end);
                        }
                    }),
                });
            };
            add("Fine", line(3.0, ink, Dash::Solid), Tip::None, Tip::None);
            add("Accent", line(8.0, a, Dash::Solid), Tip::None, Tip::None);
            add("Arrow", line(6.0, ink, Dash::Solid), Tip::None, Tip::Arrow);
            add("Bold arrow", line(12.0, a, Dash::Solid), Tip::None, Tip::Arrow);
            add("Dashed", line(5.0, quiet, Dash::Dashed), Tip::None, Tip::None);
            add("Dashed arrow", line(5.0, a, Dash::Dashed), Tip::Circle, Tip::Arrow);
            add("Dots", line(8.0, b, Dash::Dotted), Tip::None, Tip::None);
            add("Measure", line(4.0, ink, Dash::Solid), Tip::Bar, Tip::Bar);
        }
        Kind::Table(_) => {
            let mut add = |name, header: bool, colors: [Rgb; 6], width: f32| {
                let [fill, band, lines, words, head, head_words] = colors;
                out.push(Ready {
                    name,
                    apply: Box::new(move |i| {
                        if let Kind::Table(t) = &mut i.kind {
                            (t.header, t.fill, t.band, t.lines, t.header_fill, t.header_ink, t.line_width) = (header, fill, band, lines, head, head_words, width);
                            t.style.color = words;
                        }
                    }),
                });
            };
            let pale = mix(bg, a, 0.13);
            add("Accent", true, [bg, surface, surface, ink, a, readable(a, look)], 2.0 * u);
            add("Second accent", true, [bg, mix(bg, b, 0.13), mix(bg, b, 0.3), ink, b, readable(b, look)], 2.0 * u);
            add("Dark heading", true, [bg, surface, mix(bg, quiet, 0.3), ink, ink, bg], 2.0 * u);
            add("Only lines", true, [bg, bg, mix(bg, ink, 0.35), ink, bg, a], 2.0 * u);
            add("Stripes", true, [bg, pale, pale, ink, bg, ink], 0.0);
            add("Pale", true, [pale, pale, bg, ink, mix(bg, a, 0.35), ink], 5.0 * u);
            add("Night", true, [ink, mix(ink, bg, 0.1), mix(ink, bg, 0.2), bg, a, readable(a, look)], 2.0 * u);
            add("Full accent", true, [a, mix(a, [0; 3], 0.08), mix(a, [255; 3], 0.25), readable(a, look), mix(a, [0; 3], 0.3), [255; 3]], 2.0 * u);
        }
        Kind::Chart(_) => {
            let shade = |c: Rgb, t: f32| if t < 0.0 { mix(c, [0; 3], -t) } else { mix(c, [255; 3], t) };
            let sets: [(&'static str, Vec<Rgb>); 8] = [
                ("Colours of the design", vec![a, b, quiet, ink]),
                ("Shades of the accent", [0.0, 0.3, 0.55, -0.3, 0.72, -0.5].map(|t| shade(a, t)).to_vec()),
                ("Shades of the second", [0.0, 0.3, 0.55, -0.3, 0.72, -0.5].map(|t| shade(b, t)).to_vec()),
                ("From one to the other", (0..6).map(|i| mix(a, b, i as f32 / 5.0)).collect()),
                ("Lively", vec![[99, 102, 241], [244, 114, 82], [16, 185, 129], [250, 190, 40], [236, 72, 153], [56, 170, 240]]),
                ("Pastel", vec![[150, 170, 235], [245, 175, 160], [150, 210, 185], [245, 215, 140], [205, 165, 225], [155, 210, 225]]),
                ("Earth", vec![[176, 92, 58], [108, 122, 84], [212, 163, 92], [84, 72, 62], [156, 146, 122], [122, 60, 52]]),
                ("One highlight", vec![a, mix(bg, quiet, 0.45), mix(bg, quiet, 0.65), mix(bg, quiet, 0.3)]),
            ];
            out.extend(sets.into_iter().map(|(name, colors)| Ready {
                name,
                apply: Box::new(move |i| {
                    if let Kind::Chart(c) = &mut i.kind {
                        c.colors = colors.clone();
                    }
                }),
            }));
        }
        _ => {}
    }
    out
}

/// What the tile of a look shows.
pub fn sample(ready: &Ready, like: &Item, look: &Look) -> (Slide, Assets, P) {
    let mut item = match &like.kind {
        Kind::Shape(s) => {
            let text = Text { align: crate::design::text::Align::Center, valign: crate::design::text::VAlign::Middle, ..Text::plain("Aa", crate::design::text::Style { font: look.body.clone(), size: 74.0, bold: true, ..Default::default() }) };
            Item::new(0.0, 0.0, 260.0, 170.0, Kind::Shape(crate::design::Shape { radius: 30.0, text, kind: if s.path.is_empty() { s.kind } else { Default::default() }, ..Default::default() }))
        }
        Kind::Text(_) => Item::new(0.0, 0.0, 300.0, 170.0, Kind::Text(Text::plain("Text", crate::design::text::Style { font: look.heading.clone(), size: 116.0, bold: true, ..Default::default() }))),
        Kind::Picture(_) => {
            // A frame without a picture shows its own small landscape.
            Item::new(0.0, 0.0, 300.0, 210.0, Kind::Picture(Default::default()))
        }
        Kind::Line(l) => crate::design::pptx_in::line_between([0.0, 0.0], [230.0, if l.way == Default::default() { 0.0 } else { 110.0 }], l.clone()),
        Kind::Table(_) => {
            let mut item = panels::table_item(look);
            (item.w, item.h) = (430.0, 270.0);
            if let Kind::Table(t) = &mut item.kind {
                t.rows.iter_mut().flatten().for_each(|c| *c = "Aa".into());
                t.style.size = 34.0;
            }
            item
        }
        _ => {
            let mut item = panels::chart_item(if matches!(&like.kind, Kind::Chart(c) if c.round()) { crate::design::chart::ChartKind::Donut } else { crate::design::chart::ChartKind::Stacked }, look);
            (item.w, item.h) = (430.0, 270.0);
            if let Kind::Chart(c) = &mut item.kind {
                (c.values, c.legend, c.grid, c.size) = (false, false, false, 1.0);
                if !c.round() {
                    c.series.push(crate::design::chart::Series { name: String::new(), values: vec![20.0, 24.0, 30.0, 34.0] });
                }
            }
            item
        }
    };
    (ready.apply)(&mut item);
    let (mut slide, assets, size) = panels::bare(vec![item]);
    // Room for shadows and glows.
    let room = 26.0;
    slide.items.iter_mut().for_each(|i| (i.x, i.y) = (i.x + room, i.y + room));
    (slide, assets, [size[0] + room * 2.0, size[1] + room * 2.0])
}
