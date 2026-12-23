//! Components: small groups of layers in the colours of the design, ready to be put on a slide.

use super::art::Art;
use super::chart::ChartKind;
use super::templates::{self, *};
use super::text::List;
use super::*;

pub struct Part {
    pub name: &'static str,
    pub group: &'static str,
    /// Other words it is found by.
    pub words: &'static str,
    draw: fn(&mut Kit),
}

/// Groups in the order they are listed.
pub const GROUPS: [&str; 12] = ["Headings", "Buttons", "Cards", "Numbers", "Lists", "Diagrams", "People", "Promotion", "Pictures", "Devices", "Tables", "Decoration"];

macro_rules! parts {
    ($($group:literal $name:literal $words:literal $draw:expr;)*) => {
        pub const PARTS: &[Part] = &[$(Part { name: $name, group: $group, words: $words, draw: $draw },)*];
    };
}

const MONTH: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

fn stars(k: &mut Kit, x: f32, y: f32, size: f32, full: usize) {
    for n in 0..5 {
        let c = k.c(if n < full { SECOND } else { SURFACE });
        k.shape(ShapeKind::Star5, [x + n as f32 * size * 1.16, y, size, size * 0.96], Fill::Solid(c), 0.0);
    }
}

/// Part of a ring between two shares of a turn.
pub(super) fn sector(from: f32, to: f32, inner: f32) -> shape::Path {
    let at = |t: f32, r: f32| {
        let (s, c) = (t * std::f32::consts::TAU).sin_cos();
        [0.5 + s * r * 0.5, 0.5 - c * r * 0.5]
    };
    let n = ((to - from) * 90.0).ceil().max(2.0) as usize;
    let step = |i: usize| from + (to - from) * i as f32 / n as f32;
    let mut out = vec![shape::Seg::Move(at(from, 1.0))];
    out.extend((1..=n).map(|i| shape::Seg::Line(at(step(i), 1.0))));
    out.extend((0..=n).rev().map(|i| shape::Seg::Line(at(step(i), inner))));
    out.push(shape::Seg::Close);
    out
}

pub(super) fn dial(k: &mut Kit, b: [f32; 4], share: f32, role: usize, back: usize, inner: f32) {
    for (from, to, role) in [(0.0, 1.0, back), (0.0, share, role)] {
        let fill = Fill::Solid(k.c(role));
        k.push(Item::new(b[0], b[1], b[2], b[3], Kind::Shape(Shape { fill, path: sector(from, to, inner), ..Default::default() })));
    }
}

fn swoosh(k: &mut Kit, points: impl Iterator<Item = P>, b: [f32; 4], width: f32, role: usize) {
    let color = k.c(role);
    k.push(Item::new(b[0], b[1], b[2], b[3], Kind::Ink(Ink { points: points.collect(), color, width })));
}

parts! {
    "Headings" "Title and line" "headline underline" |k| {
        k.head(0.0, 0.0, 1000.0, "A clear headline", 84.0, INK);
        k.block([0.0, 118.0, 140.0, 12.0], ACCENT, 6.0);
    };
    "Headings" "Small line above" "eyebrow kicker" |k| {
        k.tag(0.0, 0.0, 900.0, "CHAPTER ONE", 26.0, ACCENT);
        k.head(0.0, 48.0, 1000.0, "Where it all begins", 88.0, INK);
        k.say(0.0, 164.0, 900.0, "One sentence that says what this part is about.", 34.0, QUIET);
    };
    "Headings" "Numbered title" "chapter number" |k| {
        let c = k.c(SURFACE);
        k.words(0.0, 0.0, 320.0, "01", 240.0, c, true);
        k.head(290.0, 116.0, 900.0, "First things first", 76.0, INK);
    };
    "Headings" "Marked words" "highlight marker" |k| {
        let c = k.c(SECOND);
        k.head(0.0, 0.0, 1000.0, "Mark what matters", 84.0, INK);
        if let Some(t) = k.items[0].text_mut() {
            let style = t.style().clone();
            let first = Text { effect: Effect::Highlight(c), ..Text::plain("Mark what matters", style) };
            *t = first;
        }
    };
    "Headings" "Between lines" "elegant centered" |k| {
        k.line([0.0, 60.0], [220.0, 60.0], 3.0, ACCENT);
        k.head(240.0, 14.0, 560.0, "Our story", 72.0, INK).mid();
        k.line([820.0, 60.0], [1040.0, 60.0], 3.0, ACCENT);
    };
    "Headings" "Hollow and full" "outline stacked" |k| {
        for (i, e) in [Effect::Outline, Effect::None, Effect::Outline].into_iter().enumerate() {
            k.head(0.0, i as f32 * 128.0, 1100.0, "BIG NEWS", 140.0, if i == 1 { ACCENT } else { INK }).effect(e);
        }
    };
    "Headings" "Neon sign" "glow" |k| {
        let c = k.c(ACCENT);
        k.block([0.0, 0.0, 820.0, 300.0], INK, 40.0);
        k.head(60.0, 80.0, 700.0, "Open late", 116.0, BG).mid().effect(Effect::Neon(c));
    };
    "Headings" "Echo" "shadow retro" |k| {
        let c = k.c(SECOND);
        k.head(0.0, 0.0, 1100.0, "SUMMER", 190.0, ACCENT).effect(Effect::Echo(c));
    };
    "Headings" "Round stamp" "curved circle badge" |k| {
        k.block([0.0, 0.0, 440.0, 440.0], ACCENT, 220.0);
        k.ring(ShapeKind::Ellipse, [92.0, 92.0, 256.0, 256.0], 4.0, BG, 0.0);
        k.say(20.0, 28.0, 400.0, "MADE WITH CARE · MADE WITH CARE · ", 37.0, BG).mid().strong().spacing(60.0).bent(1.0);
        let c = k.c(BG);
        k.icon(160.0, 160.0, 120.0, "Heart", c);
    };

    "Buttons" "Button" "call to action" |k| templates::component(0, k);
    "Buttons" "Outlined button" "call to action secondary" |k| {
        k.ring(ShapeKind::Rect, [0.0, 0.0, 340.0, 92.0], 4.0, ACCENT, 46.0);
        k.say(20.0, 22.0, 300.0, "Learn more", 34.0, ACCENT).mid().strong();
    };
    "Buttons" "Button with arrow" "call to action next" |k| {
        k.grad([0.0, 0.0, 420.0, 100.0], ACCENT, SECOND, 0.0, 50.0).shade(30.0, 12.0, 0.25);
        let on = k.on(ACCENT);
        k.words(48.0, 25.0, 270.0, "Get started", 36.0, on, false).strong();
        k.block([332.0, 12.0, 76.0, 76.0], BG, 38.0);
        let c = k.c(ACCENT);
        k.icon(352.0, 32.0, 36.0, "Arrow right", c);
    };
    "Buttons" "Two buttons" "pair" |k| {
        k.label(ShapeKind::Rect, [0.0, 0.0, 300.0, 88.0], INK, 20.0, "Buy now", 32.0);
        k.label(ShapeKind::Rect, [324.0, 0.0, 300.0, 88.0], SURFACE, 20.0, "See details", 32.0);
    };
    "Buttons" "Tags" "chips labels keywords" |k| {
        for (i, (x, w, t)) in [(0.0, 170.0, "Fresh"), (190.0, 230.0, "New today"), (440.0, 190.0, "Popular"), (650.0, 150.0, "Local")].into_iter().enumerate() {
            k.label(ShapeKind::Rect, [x, 0.0, w, 60.0], if i == 1 { ACCENT } else { SURFACE }, 30.0, t, 26.0);
        }
    };
    "Buttons" "Social row" "follow links contact" |k| {
        for (i, icon) in ["Heart", "Message", "Globe", "Mail", "Camera"].into_iter().enumerate() {
            let x = i as f32 * 108.0;
            k.block([x, 0.0, 84.0, 84.0], if i == 0 { ACCENT } else { SURFACE }, 42.0);
            let c = if i == 0 { k.on(ACCENT) } else { k.c(INK) };
            k.icon(x + 23.0, 23.0, 38.0, icon, c);
        }
    };
    "Buttons" "Search bar" "web address field" |k| {
        k.block([0.0, 0.0, 760.0, 100.0], BG, 50.0).shade(34.0, 10.0, 0.18);
        k.say(52.0, 26.0, 560.0, "www.yourstore.com", 34.0, QUIET);
        k.block([660.0, 10.0, 80.0, 80.0], ACCENT, 40.0);
        let c = k.on(ACCENT);
        k.icon(682.0, 32.0, 36.0, "Search", c);
    };

    "Cards" "Info card" "icon text" |k| templates::component(2, k);
    "Cards" "Note" "callout info" |k| templates::component(8, k);
    "Cards" "Quote" "saying" |k| templates::component(3, k);
    "Cards" "Card with picture" "article product" |k| {
        k.block([0.0, 0.0, 480.0, 640.0], BG, 36.0).shade(50.0, 18.0, 0.18);
        k.art([20.0, 20.0, 440.0, 300.0], Art::Podium, ShapeKind::Rect, 24.0);
        k.tag(44.0, 350.0, 390.0, "JOURNAL", 22.0, ACCENT);
        k.head(44.0, 388.0, 400.0, "A story worth a click", 42.0, INK).within(100.0);
        k.say(44.0, 500.0, 390.0, "Two short lines that make people curious.", 27.0, QUIET);
    };
    "Cards" "Colored card" "gradient feature" |k| {
        k.grad([0.0, 0.0, 480.0, 560.0], ACCENT, SECOND, 60.0, 44.0);
        k.shape(ShapeKind::Ellipse, [270.0, -40.0, 300.0, 300.0], Fill::Solid([255; 3]), 0.0).faded(0.12);
        k.items[1].x = 180.0;
        k.items[1].y = 0.0;
        let on = k.on(ACCENT);
        k.icon(48.0, 48.0, 84.0, "Rocket", on);
        k.words(48.0, 290.0, 390.0, "Ready in one day", 52.0, on, true);
        k.words(48.0, 420.0, 390.0, "Say in two lines what people get.", 30.0, on, false);
    };
    "Cards" "Quote card" "testimonial review customer" |k| {
        k.block([0.0, 0.0, 720.0, 420.0], SURFACE, 40.0);
        stars(k, 52.0, 48.0, 38.0, 5);
        k.head(52.0, 116.0, 620.0, "“Everything arrived on time and the team was a joy to work with.”", 40.0, INK).within(150.0);
        k.art([52.0, 304.0, 76.0, 76.0], Art::Cora, ShapeKind::Ellipse, 0.0);
        k.say(150.0, 306.0, 500.0, "Maria Santos", 30.0, INK).strong();
        k.say(150.0, 344.0, 500.0, "Customer since 2021", 24.0, QUIET);
    };
    "Cards" "Big quote" "saying statement" |k| {
        let c = k.c(ACCENT);
        k.words(-6.0, -40.0, 300.0, "“", 300.0, c, true);
        k.head(110.0, 90.0, 900.0, "Good service is remembered long after the price is forgotten.", 64.0, INK);
        k.line([110.0, 352.0], [200.0, 352.0], 6.0, ACCENT);
        k.say(224.0, 330.0, 700.0, "Name of the person", 32.0, QUIET);
    };
    "Cards" "Message" "chat bubble talk" |k| {
        k.label(ShapeKind::RoundBubble, [0.0, 0.0, 560.0, 220.0], ACCENT, 0.0, "Do you have this in blue?", 36.0);
        k.label(ShapeKind::Rect, [240.0, 250.0, 480.0, 120.0], SURFACE, 40.0, "Yes! Three are left.", 34.0);
    };
    "Cards" "Glass card" "transparent" |k| {
        k.shape(ShapeKind::Ellipse, [300.0, 0.0, 340.0, 340.0], Fill::Gradient { from: k.c(ACCENT), to: k.c(SECOND), angle: 60.0, radial: false }, 0.0);
        k.shape(ShapeKind::Rect, [0.0, 90.0, 560.0, 330.0], Fill::Solid([255; 3]), 36.0).faded(0.55);
        k.head(44.0, 140.0, 470.0, "Light as glass", 50.0, INK);
        k.say(44.0, 220.0, 460.0, "Looks best on top of a picture or a gradient.", 30.0, INK);
    };
    "Cards" "Do and don't" "compare yes no right wrong" |k| {
        for (i, (name, icon, list)) in [("Do", "Check circle", "Greet every customer\nCheck the date\nAsk when unsure"), ("Don't", "Cross circle", "Leave the counter\nGuess a price\nSkip a break")].into_iter().enumerate() {
            let x = i as f32 * 500.0;
            k.block([x, 0.0, 470.0, 400.0], SURFACE, 32.0);
            let c = k.c(if i == 0 { ACCENT } else { SECOND });
            k.icon(x + 40.0, 40.0, 60.0, icon, c);
            k.head(x + 120.0, 44.0, 320.0, name, 44.0, INK);
            k.say(x + 40.0, 140.0, 400.0, list, 30.0, INK).list(List::Bullets);
        }
    };

    "Numbers" "Key number" "statistic percent kpi" |k| templates::component(1, k);
    "Numbers" "Progress" "bar percent" |k| templates::component(12, k);
    "Numbers" "Dial" "percent ring gauge" |k| {
        dial(k, [0.0, 0.0, 340.0, 340.0], 0.72, ACCENT, SURFACE, 0.76);
        k.head(20.0, 112.0, 300.0, "72%", 88.0, INK).mid();
        k.say(20.0, 360.0, 300.0, "of the goal", 30.0, QUIET).mid();
    };
    "Numbers" "Three dials" "percent rings gauges" |k| {
        for (i, (v, t)) in [(0.9, "Quality"), (0.65, "Speed"), (0.8, "Service")].into_iter().enumerate() {
            let x = i as f32 * 320.0;
            dial(k, [x, 0.0, 240.0, 240.0], v, if i == 1 { SECOND } else { ACCENT }, SURFACE, 0.8);
            k.head(x, 84.0, 240.0, &format!("{:.0}%", v * 100.0), 60.0, INK).mid();
            k.say(x, 262.0, 240.0, t, 30.0, QUIET).mid();
        }
    };
    "Numbers" "Row of numbers" "statistics kpi" |k| {
        for (i, (n, t)) in [("12", "stores"), ("340", "people"), ("98%", "on time"), ("₱4M", "a month")].into_iter().enumerate() {
            let x = i as f32 * 300.0;
            if i > 0 {
                k.line([x - 24.0, 10.0], [x - 24.0, 150.0], 3.0, SURFACE);
            }
            k.head(x, 0.0, 260.0, n, 84.0, if i == 0 { ACCENT } else { INK });
            k.say(x, 112.0, 260.0, t, 30.0, QUIET);
        }
    };
    "Numbers" "Skill bars" "progress levels" |k| {
        for (i, (t, v)) in [("Planning", 0.9), ("Service", 0.75), ("Design", 0.6), ("Languages", 0.45)].into_iter().enumerate() {
            let y = i as f32 * 84.0;
            k.say(0.0, y, 400.0, t, 28.0, INK).strong();
            k.say(500.0, y, 200.0, &format!("{:.0}%", v * 100.0), 26.0, QUIET).right();
            k.block([0.0, y + 46.0, 700.0, 14.0], SURFACE, 7.0);
            k.block([0.0, y + 46.0, 700.0 * v, 14.0], ACCENT, 7.0);
        }
    };
    "Numbers" "One in ten" "people pictogram share" |k| {
        for i in 0..10 {
            let c = k.c(if i < 7 { ACCENT } else { SURFACE });
            k.icon(i as f32 * 84.0, 0.0, 78.0, "Person", c);
        }
        k.head(0.0, 100.0, 840.0, "7 of 10 customers come back", 44.0, INK);
    };
    "Numbers" "Number with chart" "trend kpi growth" |k| {
        k.block([0.0, 0.0, 620.0, 400.0], SURFACE, 36.0);
        k.say(44.0, 38.0, 400.0, "Sales this week", 28.0, QUIET);
        k.head(44.0, 80.0, 360.0, "₱128,400", 64.0, INK);
        k.label(ShapeKind::Rect, [440.0, 44.0, 136.0, 52.0], ACCENT, 26.0, "+12%", 26.0);
        k.chart([30.0, 180.0, 560.0, 200.0], ChartKind::Area, &["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"], &[("Sales", &[12.0, 15.0, 13.0, 18.0, 22.0, 30.0, 26.0])], 18.0);
    };
    "Numbers" "Countdown" "timer days hours" |k| {
        for (i, (n, t)) in [("03", "days"), ("14", "hours"), ("27", "minutes")].into_iter().enumerate() {
            let x = i as f32 * 230.0;
            k.label(ShapeKind::Rect, [x, 0.0, 200.0, 190.0], INK, 28.0, n, 104.0);
            k.say(x, 206.0, 200.0, t, 28.0, QUIET).mid();
        }
    };

    "Lists" "Checklist" "tasks done" |k| templates::component(7, k);
    "Lists" "Numbered list" "steps points" |k| {
        for (i, t) in ["Start with the goal", "Collect what you need", "Work in small steps", "Check the result"].into_iter().enumerate() {
            let y = i as f32 * 96.0;
            k.label(ShapeKind::Ellipse, [0.0, y, 68.0, 68.0], if i == 0 { ACCENT } else { SURFACE }, 0.0, &(i + 1).to_string(), 32.0);
            k.say(96.0, y + 11.0, 700.0, t, 36.0, INK);
        }
    };
    "Lists" "Icon list" "features benefits" |k| {
        for (i, (icon, t, s)) in [("Truck", "Fast delivery", "Ordered today, there tomorrow"), ("Shield", "Safe payment", "Cash, card or wallet"), ("Smile", "Kind support", "Seven days a week")].into_iter().enumerate() {
            let y = i as f32 * 140.0;
            k.block([0.0, y, 104.0, 104.0], SURFACE, 30.0);
            let c = k.c(ACCENT);
            k.icon(27.0, y + 27.0, 50.0, icon, c);
            k.head(136.0, y + 6.0, 640.0, t, 36.0, INK);
            k.say(136.0, y + 56.0, 640.0, s, 28.0, QUIET);
        }
    };
    "Lists" "To-do list" "empty boxes tasks" |k| {
        k.head(0.0, 0.0, 600.0, "To do", 48.0, INK);
        for i in 0..6 {
            let y = 90.0 + i as f32 * 74.0;
            k.ring(ShapeKind::Rect, [0.0, y, 42.0, 42.0], 4.0, ACCENT, 10.0);
            k.line([66.0, y + 42.0], [620.0, y + 42.0], 3.0, SURFACE);
        }
    };
    "Lists" "Contents" "agenda pages" |k| {
        for (i, (t, p)) in [("Welcome", "03"), ("What we do", "08"), ("Our numbers", "14"), ("What comes next", "21")].into_iter().enumerate() {
            let y = i as f32 * 90.0;
            k.head(0.0, y, 640.0, t, 40.0, INK);
            k.say(660.0, y + 2.0, 140.0, p, 36.0, ACCENT).right().strong();
            k.line([0.0, y + 70.0], [800.0, y + 70.0], 2.0, SURFACE);
        }
    };
    "Lists" "Price list" "menu dishes services" |k| {
        for (i, (t, s, p)) in [("Espresso", "Short and strong", "₱80"), ("Flat white", "Double shot, silky milk", "₱130"), ("Cold brew", "Steeped for 16 hours", "₱145")].into_iter().enumerate() {
            let y = i as f32 * 110.0;
            k.head(0.0, y, 500.0, t, 38.0, INK);
            k.head(520.0, y, 180.0, p, 38.0, ACCENT).right();
            k.say(0.0, y + 50.0, 500.0, s, 25.0, QUIET);
        }
    };

    "Diagrams" "Process" "steps arrows flow" |k| templates::component(4, k);
    "Diagrams" "Timeline" "history dates milestones" |k| templates::component(5, k);
    "Diagrams" "Step cards" "process numbers flow" |k| {
        for (i, (t, s)) in [("Order", "Online or by phone"), ("Pack", "Within the hour"), ("Deliver", "To your door"), ("Enjoy", "And tell a friend")].into_iter().enumerate() {
            let x = i as f32 * 330.0;
            k.block([x, 40.0, 290.0, 290.0], SURFACE, 32.0);
            k.label(ShapeKind::Ellipse, [x + 32.0, 0.0, 84.0, 84.0], ACCENT, 0.0, &(i + 1).to_string(), 38.0);
            k.head(x + 32.0, 130.0, 236.0, t, 40.0, INK);
            k.say(x + 32.0, 190.0, 236.0, s, 27.0, QUIET);
            if i < 3 {
                let c = k.c(ACCENT);
                k.icon(x + 291.0, 168.0, 38.0, "Arrow right", c);
            }
        }
    };
    "Diagrams" "Timeline upright" "history dates" |k| {
        k.line([18.0, 18.0], [18.0, 500.0], 5.0, SURFACE);
        for (i, (d, t, s)) in [("2021", "One small shop", "Two people and a dream"), ("2023", "The first branch", "In the next town"), ("2026", "Twelve stores", "And one online")].into_iter().enumerate() {
            let y = i as f32 * 190.0;
            k.block([0.0, y, 36.0, 36.0], if i == 2 { SECOND } else { ACCENT }, 18.0);
            k.say(76.0, y - 5.0, 600.0, d, 30.0, ACCENT).strong();
            k.head(76.0, y + 36.0, 600.0, t, 40.0, INK);
            k.say(76.0, y + 92.0, 600.0, s, 28.0, QUIET);
        }
    };
    "Diagrams" "Cycle" "circle loop repeat" |k| {
        for (i, t) in ["Plan", "Do", "Check", "Improve"].into_iter().enumerate() {
            let from = i as f32 / 4.0 + 0.008;
            let fill = Fill::Solid(k.c(if i % 2 == 0 { ACCENT } else { SECOND }));
            k.push(Item::new(0.0, 0.0, 560.0, 560.0, Kind::Shape(Shape { fill, path: sector(from, from + 0.234, 0.56), ..Default::default() })));
            let (s, c) = ((from + 0.117) * std::f32::consts::TAU).sin_cos();
            let on = k.on(if i % 2 == 0 { ACCENT } else { SECOND });
            k.words(280.0 + s * 218.0 - 90.0, 280.0 - c * 218.0 - 20.0, 180.0, t, 29.0, on, false).mid().strong();
        }
        k.head(170.0, 250.0, 220.0, "Better", 50.0, INK).mid();
    };
    "Diagrams" "Pyramid" "levels hierarchy" |k| {
        for (i, t) in ["Vision", "Goals", "Projects", "Daily work"].into_iter().enumerate() {
            let (top, bottom) = (i as f32 * 90.0, (i + 1) as f32 * 90.0);
            let y = i as f32 * 118.0;
            let w = bottom * 2.0;
            let inset = 90.0 / w;
            let path = vec![shape::Seg::Move([inset, 0.0]), shape::Seg::Line([1.0 - inset, 0.0]), shape::Seg::Line([1.0, 1.0]), shape::Seg::Line([0.0, 1.0]), shape::Seg::Close];
            let role = if i == 0 { SECOND } else { ACCENT };
            let fill = Fill::Solid(k.c(role));
            let _ = top;
            k.push(Item::new(360.0 - bottom, y, w, 108.0, Kind::Shape(Shape { fill, path, ..Default::default() }))).faded(1.0 - i as f32 * 0.12);
            k.say(760.0, y + 32.0, 400.0, t, 34.0, INK).strong();
            k.line([370.0 + bottom, y + 54.0], [740.0, y + 54.0], 2.0, QUIET);
        }
    };
    "Diagrams" "Overlapping circles" "venn common" |k| {
        for (i, (x, y, t)) in [(140.0, 0.0, "Good"), (0.0, 230.0, "Fast"), (280.0, 230.0, "Fair")].into_iter().enumerate() {
            let c = k.c([ACCENT, SECOND, QUIET][i]);
            k.shape(ShapeKind::Ellipse, [x, y, 400.0, 400.0], Fill::Solid(c), 0.0).faded(0.45);
            k.head(x + [100.0, 24.0, 176.0][i], y + [84.0, 210.0, 210.0][i], 200.0, t, 44.0, INK).mid();
        }
        k.head(240.0, 270.0, 200.0, "Us", 56.0, INK).mid();
    };
    "Diagrams" "Four fields" "swot matrix strengths" |k| {
        for (i, (t, s)) in [("Strengths", "What we do well"), ("Weaknesses", "What holds us back"), ("Opportunities", "Where we can grow"), ("Threats", "What we watch out for")].into_iter().enumerate() {
            let (x, y) = ((i % 2) as f32 * 460.0, (i / 2) as f32 * 270.0);
            let role = [ACCENT, SURFACE, SURFACE, SECOND][i];
            k.block([x, y, 444.0, 254.0], role, 28.0);
            let on = if role == SURFACE { k.c(INK) } else { k.on(role) };
            k.words(x + 36.0, y + 34.0, 380.0, t, 40.0, on, true);
            k.words(x + 36.0, y + 96.0, 370.0, s, 28.0, on, false);
        }
    };
    "Diagrams" "Funnel" "sales stages" |k| {
        for (i, (t, n)) in [("Visitors", "10,000"), ("Interested", "3,200"), ("Buyers", "860"), ("Regulars", "240")].into_iter().enumerate() {
            let (a, b) = (640.0 - i as f32 * 130.0, 640.0 - (i + 1) as f32 * 130.0);
            let inset = (a - b) / 2.0 / a;
            let path = vec![shape::Seg::Move([0.0, 0.0]), shape::Seg::Line([1.0, 0.0]), shape::Seg::Line([1.0 - inset, 1.0]), shape::Seg::Line([inset, 1.0]), shape::Seg::Close];
            let fill = Fill::Solid(k.c(if i == 3 { SECOND } else { ACCENT }));
            k.push(Item::new(320.0 - a / 2.0, i as f32 * 112.0, a, 104.0, Kind::Shape(Shape { fill, path, ..Default::default() }))).faded(1.0 - i as f32 * 0.1);
            k.say(690.0, i as f32 * 112.0 + 12.0, 400.0, t, 28.0, QUIET);
            k.head(690.0, i as f32 * 112.0 + 44.0, 400.0, n, 38.0, INK);
        }
    };
    "Diagrams" "Organisation" "chart tree structure boss" |k| {
        k.line([460.0, 110.0], [460.0, 180.0], 4.0, QUIET);
        k.line([150.0, 180.0], [770.0, 180.0], 4.0, QUIET);
        for x in [150.0, 460.0, 770.0] {
            k.line([x, 178.0], [x, 240.0], 4.0, QUIET);
        }
        k.label(ShapeKind::Rect, [300.0, 0.0, 320.0, 110.0], ACCENT, 24.0, "Manager", 34.0);
        for (i, t) in ["Sales", "Stock", "Service"].into_iter().enumerate() {
            k.label(ShapeKind::Rect, [i as f32 * 310.0, 240.0, 290.0, 100.0], SURFACE, 24.0, t, 32.0);
        }
    };

    "People" "Profile" "person photo name" |k| templates::component(6, k);
    "People" "Contact" "phone mail address" |k| templates::component(13, k);
    "People" "Portrait card" "team member photo" |k| {
        k.block([0.0, 0.0, 380.0, 520.0], SURFACE, 40.0);
        k.art([24.0, 24.0, 332.0, 330.0], Art::Ana, ShapeKind::Rect, 28.0);
        k.head(24.0, 374.0, 332.0, "Ana Reyes", 40.0, INK).mid();
        k.say(24.0, 430.0, 332.0, "Store manager", 28.0, QUIET).mid();
    };
    "People" "Team row" "members faces" |k| {
        for (i, (a, n, r)) in [(Art::Ben, "Ben", "Sales"), (Art::Cora, "Cora", "Design"), (Art::Dan, "Dan", "Logistics"), (Art::Eva, "Eva", "Support")].into_iter().enumerate() {
            let x = i as f32 * 280.0;
            k.art([x, 0.0, 220.0, 220.0], a, ShapeKind::Ellipse, 0.0);
            k.head(x, 240.0, 220.0, n, 34.0, INK).mid();
            k.say(x, 286.0, 220.0, r, 26.0, QUIET).mid();
        }
    };
    "People" "Happy customers" "faces reviews crowd" |k| {
        for (i, a) in [Art::Ana, Art::Ben, Art::Cora, Art::Finn].into_iter().enumerate() {
            let c = k.c(BG);
            let item = k.art([i as f32 * 74.0, 0.0, 104.0, 104.0], a, ShapeKind::Ellipse, 0.0);
            if let Kind::Picture(p) = &mut item.kind {
                p.border = Border { width: 6.0, color: c, dash: Dash::Solid };
            }
        }
        stars(k, 350.0, 8.0, 34.0, 5);
        k.say(350.0, 52.0, 500.0, "Loved by 2,000 customers", 30.0, INK);
    };
    "People" "Speaker" "event host person" |k| {
        k.shape(ShapeKind::Ellipse, [0.0, 0.0, 360.0, 360.0], Fill::Gradient { from: k.c(ACCENT), to: k.c(SECOND), angle: 45.0, radial: false }, 0.0);
        k.art([16.0, 16.0, 328.0, 328.0], Art::Finn, ShapeKind::Ellipse, 0.0);
        k.tag(410.0, 90.0, 600.0, "TODAY'S SPEAKER", 24.0, ACCENT);
        k.head(410.0, 130.0, 640.0, "Finn Cruz", 72.0, INK);
        k.say(410.0, 226.0, 600.0, "Founder and baker", 34.0, QUIET);
    };
    "People" "Signature" "sign name" |k| {
        k.head(0.0, 0.0, 500.0, "Ana Reyes", 70.0, INK).font("Segoe Script");
        k.line([0.0, 120.0], [480.0, 120.0], 3.0, QUIET);
        k.say(0.0, 134.0, 480.0, "Ana Reyes, manager", 28.0, QUIET);
    };

    "Promotion" "Price plan" "offer subscription" |k| templates::component(9, k);
    "Promotion" "Sale badge" "discount percent burst" |k| templates::component(11, k);
    "Promotion" "Rating" "stars review" |k| templates::component(15, k);
    "Promotion" "Price tag" "cost offer label" |k| {
        k.block([0.0, 0.0, 520.0, 260.0], ACCENT, 36.0);
        let on = k.on(ACCENT);
        k.words(40.0, 30.0, 300.0, "ONLY", 30.0, on, false).strong().spacing(200.0);
        k.words(40.0, 60.0, 80.0, "₱", 60.0, on, true);
        k.words(96.0, 48.0, 330.0, "149", 170.0, on, true);
        k.words(404.0, 74.0, 100.0, "00", 60.0, on, true);
    };
    "Promotion" "Old and new price" "discount before after" |k| {
        k.say(0.0, 0.0, 400.0, "₱249", 48.0, QUIET).struck();
        k.head(0.0, 50.0, 500.0, "₱199", 150.0, ACCENT);
        k.label(ShapeKind::Rect, [410.0, 90.0, 210.0, 74.0], SECOND, 37.0, "Save ₱50", 32.0);
    };
    "Promotion" "Coupon" "voucher code cut" |k| {
        k.block([0.0, 0.0, 860.0, 260.0], ACCENT, 30.0);
        for x in [-26.0f32, 834.0] {
            k.block([x.clamp(0.0, 860.0 - 52.0), 104.0, 52.0, 52.0], BG, 26.0);
        }
        let on = k.on(ACCENT);
        let line = k.rule([560.0, 30.0], [560.0, 230.0], 4.0, on);
        if let Kind::Line(l) = &mut line.kind {
            l.stroke.dash = Dash::Dashed;
        }
        k.words(80.0, 40.0, 460.0, "20% off", 96.0, on, true);
        k.words(80.0, 164.0, 460.0, "your next order", 34.0, on, false);
        k.words(580.0, 70.0, 230.0, "Code", 28.0, on, false).mid();
        k.words(580.0, 110.0, 230.0, "HELLO20", 40.0, on, true).mid();
    };
    "Promotion" "Product card" "shop price item" |k| {
        k.block([0.0, 0.0, 420.0, 600.0], SURFACE, 36.0);
        k.art([20.0, 20.0, 380.0, 340.0], Art::Bottle, ShapeKind::Rect, 24.0);
        k.head(36.0, 384.0, 350.0, "Daily face cream", 34.0, INK);
        k.say(36.0, 430.0, 350.0, "50 ml", 26.0, QUIET);
        k.head(36.0, 500.0, 220.0, "₱420", 52.0, ACCENT);
        k.block([316.0, 498.0, 72.0, 72.0], ACCENT, 36.0);
        let on = k.on(ACCENT);
        k.icon(334.0, 516.0, 36.0, "Plus", on);
    };
    "Promotion" "Ribbon" "banner new arrival" |k| {
        k.shape(ShapeKind::Rect, [0.0, 26.0, 130.0, 90.0], Fill::Solid(k.c(INK)), 0.0);
        k.shape(ShapeKind::Rect, [530.0, 26.0, 130.0, 90.0], Fill::Solid(k.c(INK)), 0.0);
        k.label(ShapeKind::Rect, [60.0, 0.0, 540.0, 92.0], ACCENT, 0.0, "NEW ARRIVAL", 40.0);
    };
    "Promotion" "Sticker" "round best seller" |k| {
        k.label(ShapeKind::Burst, [0.0, 0.0, 300.0, 300.0], ACCENT, 0.0, "BEST\nSELLER", 42.0).turned(-8.0);
    };
    "Promotion" "Scan me" "qr code link pay" |k| {
        k.block([0.0, 0.0, 380.0, 480.0], ACCENT, 40.0);
        k.shape(ShapeKind::Rect, [30.0, 30.0, 320.0, 320.0], Fill::Solid([255; 3]), 24.0);
        let ink = k.code(58.0, 58.0, 264.0, "https://www.example.com", INK, false);
        if let Kind::Shape(s) = &mut ink.kind {
            s.fill = Fill::Solid([16, 16, 20]);
        }
        let on = k.on(ACCENT);
        k.words(20.0, 378.0, 340.0, "Scan me", 52.0, on, true).mid();
    };
    "Promotion" "Event ticket" "admission pass" |k| {
        k.grad([0.0, 0.0, 900.0, 300.0], ACCENT, SECOND, 10.0, 34.0);
        k.block([640.0, 0.0, 260.0, 300.0], INK, 34.0);
        let on = k.on(ACCENT);
        k.words(48.0, 44.0, 560.0, "ADMIT ONE", 28.0, on, false).strong().spacing(200.0);
        k.words(48.0, 90.0, 570.0, "Night market", 78.0, on, true);
        k.words(48.0, 206.0, 560.0, "Saturday · 6 pm · Main square", 30.0, on, false);
        k.head(650.0, 78.0, 240.0, "No.", 34.0, BG).mid();
        k.head(650.0, 118.0, 240.0, "0247", 76.0, BG).mid();
    };

    "Pictures" "Arch frame" "window photo" |k| {
        k.ring(ShapeKind::Arch, [0.0, 0.0, 440.0, 600.0], 4.0, ACCENT, 0.0);
        k.art([24.0, 24.0, 392.0, 552.0], Art::Dunes, ShapeKind::Arch, 0.0);
    };
    "Pictures" "Instant photo" "polaroid" |k| {
        k.shape(ShapeKind::Rect, [0.0, 0.0, 400.0, 470.0], Fill::Solid([255; 3]), 6.0).shade(34.0, 14.0, 0.25);
        k.art([24.0, 24.0, 352.0, 340.0], Art::Sea, ShapeKind::Rect, 0.0);
        k.words(24.0, 384.0, 352.0, "A good day", 38.0, [50, 50, 56], false).mid().font("Segoe Print");
    };
    "Pictures" "Two over one" "collage grid" |k| {
        k.art([0.0, 0.0, 390.0, 300.0], Art::Leaves, ShapeKind::Rect, 28.0);
        k.art([410.0, 0.0, 390.0, 300.0], Art::Silk, ShapeKind::Rect, 28.0);
        k.art([0.0, 320.0, 800.0, 320.0], Art::Mountains, ShapeKind::Rect, 28.0);
    };
    "Pictures" "Mosaic" "collage grid gallery" |k| {
        for (b, a) in [([0.0, 0.0, 420.0, 640.0], Art::Stairs), ([440.0, 0.0, 300.0, 310.0], Art::Spheres), ([760.0, 0.0, 300.0, 310.0], Art::Paper), ([440.0, 330.0, 620.0, 310.0], Art::City)] {
            k.art(b, a, ShapeKind::Rect, 24.0);
        }
    };
    "Pictures" "Four in a row" "gallery strip" |k| {
        for (i, a) in [Art::Dunes, Art::Sea, Art::Leaves, Art::Mountains].into_iter().enumerate() {
            k.art([i as f32 * 270.0, 0.0, 250.0, 360.0], a, ShapeKind::Rect, 125.0);
        }
    };
    "Pictures" "Photo with caption" "label text" |k| {
        k.art([0.0, 0.0, 700.0, 460.0], Art::Mountains, ShapeKind::Rect, 32.0);
        k.block([36.0, 356.0, 420.0, 150.0], BG, 26.0).shade(30.0, 10.0, 0.2);
        k.head(68.0, 380.0, 370.0, "Name of the place", 34.0, INK);
        k.say(68.0, 430.0, 360.0, "When it was taken", 26.0, QUIET);
    };
    "Pictures" "Round picture" "circle dots" |k| {
        k.shape(ShapeKind::Ellipse, [40.0, 40.0, 460.0, 460.0], Fill::Solid(k.c(SECOND)), 0.0);
        k.art([0.0, 0.0, 460.0, 460.0], Art::Bokeh, ShapeKind::Ellipse, 0.0);
    };
    "Pictures" "Before and after" "compare photos" |k| {
        for (i, (a, t)) in [(Art::Contours, "Before"), (Art::Aurora, "After")].into_iter().enumerate() {
            let x = i as f32 * 410.0;
            k.art([x, 0.0, 400.0, 480.0], a, ShapeKind::Rect, 24.0);
            k.label(ShapeKind::Rect, [x + 24.0, 24.0, 160.0, 56.0], if i == 0 { INK } else { ACCENT }, 28.0, t, 27.0);
        }
    };

    "Devices" "Phone" "smartphone app screen mockup" |k| {
        k.shape(ShapeKind::Rect, [0.0, 0.0, 380.0, 780.0], Fill::Solid([22, 22, 26]), 58.0).shade(60.0, 24.0, 0.3);
        k.art([16.0, 16.0, 348.0, 748.0], Art::Aurora, ShapeKind::Rect, 44.0);
        k.shape(ShapeKind::Rect, [130.0, 32.0, 120.0, 30.0], Fill::Solid([22, 22, 26]), 15.0);
    };
    "Devices" "Laptop" "computer screen mockup" |k| {
        k.shape(ShapeKind::Rect, [90.0, 0.0, 820.0, 540.0], Fill::Solid([28, 28, 33]), 30.0);
        k.art([114.0, 24.0, 772.0, 482.0], Art::Silk, ShapeKind::Rect, 8.0);
        k.shape(ShapeKind::Rect, [0.0, 532.0, 1000.0, 40.0], Fill::Gradient { from: [206, 208, 214], to: [150, 152, 160], angle: 90.0, radial: false }, 18.0);
        k.shape(ShapeKind::Rect, [420.0, 532.0, 160.0, 16.0], Fill::Solid([128, 130, 138]), 8.0);
    };
    "Devices" "Monitor" "desktop screen mockup" |k| {
        k.shape(ShapeKind::Trapezoid, [360.0, 540.0, 240.0, 110.0], Fill::Solid([176, 178, 186]), 0.0);
        k.shape(ShapeKind::Rect, [300.0, 640.0, 360.0, 18.0], Fill::Solid([148, 150, 158]), 9.0);
        k.shape(ShapeKind::Rect, [0.0, 0.0, 960.0, 560.0], Fill::Solid([28, 28, 33]), 26.0);
        k.art([20.0, 20.0, 920.0, 500.0], Art::Mountains, ShapeKind::Rect, 8.0);
    };
    "Devices" "Tablet" "screen mockup" |k| {
        k.shape(ShapeKind::Rect, [0.0, 0.0, 540.0, 720.0], Fill::Solid([28, 28, 33]), 44.0).shade(50.0, 20.0, 0.25);
        k.art([26.0, 26.0, 488.0, 668.0], Art::Leaves, ShapeKind::Rect, 22.0);
    };
    "Devices" "Browser window" "website page screen" |k| {
        k.shape(ShapeKind::Rect, [0.0, 0.0, 960.0, 620.0], Fill::Solid([255; 3]), 24.0).shade(60.0, 22.0, 0.22);
        for (i, c) in [[237, 106, 94], [245, 191, 79], [98, 197, 84]].into_iter().enumerate() {
            k.shape(ShapeKind::Ellipse, [28.0 + i as f32 * 34.0, 24.0, 20.0, 20.0], Fill::Solid(c), 0.0);
        }
        k.shape(ShapeKind::Rect, [170.0, 16.0, 620.0, 36.0], Fill::Solid([238, 239, 243]), 18.0);
        k.words(190.0, 21.0, 580.0, "www.yourstore.com", 19.0, [120, 122, 132], false).mid();
        k.art([0.0, 68.0, 960.0, 552.0], Art::Dunes, ShapeKind::Rect, 0.0);
    };
    "Devices" "Notification" "phone message alert" |k| {
        k.block([0.0, 0.0, 720.0, 170.0], BG, 40.0).shade(50.0, 16.0, 0.22);
        k.block([30.0, 35.0, 100.0, 100.0], ACCENT, 26.0);
        let on = k.on(ACCENT);
        k.icon(56.0, 61.0, 48.0, "Bell", on);
        k.say(160.0, 36.0, 440.0, "Your order is ready", 32.0, INK).strong();
        k.say(160.0, 84.0, 520.0, "Pick it up at the counter today.", 28.0, QUIET);
        k.say(560.0, 38.0, 130.0, "now", 24.0, QUIET).right();
    };
    "Devices" "Music player" "song podcast audio" |k| {
        k.block([0.0, 0.0, 760.0, 240.0], SURFACE, 40.0);
        k.art([28.0, 28.0, 184.0, 184.0], Art::Rings, ShapeKind::Rect, 26.0);
        k.head(244.0, 38.0, 480.0, "Name of the song", 38.0, INK);
        k.say(244.0, 90.0, 480.0, "Artist", 28.0, QUIET);
        k.block([244.0, 150.0, 420.0, 10.0], QUIET, 5.0).faded(0.35);
        k.block([244.0, 150.0, 170.0, 10.0], ACCENT, 5.0);
        k.block([400.0, 140.0, 30.0, 30.0], ACCENT, 15.0);
        k.say(244.0, 176.0, 200.0, "1:24", 22.0, QUIET);
        k.say(464.0, 176.0, 200.0, "3:40", 22.0, QUIET).right();
    };

    "Tables" "Date" "calendar day" |k| templates::component(14, k);
    "Tables" "Table" "rows columns" |k| {
        k.table([0.0, 0.0, 900.0, 320.0], &[&["Item", "Pieces", "Price"], &["Rice, 5 kg", "24", "₱250"], &["Eggs, dozen", "60", "₱108"], &["Coffee, 200 g", "18", "₱165"]], 30.0);
    };
    "Tables" "Month" "calendar days" |k| {
        k.block([0.0, 0.0, 700.0, 620.0], SURFACE, 36.0);
        k.head(44.0, 34.0, 400.0, "March", 48.0, INK);
        for (i, d) in MONTH.iter().enumerate() {
            k.say(36.0 + i as f32 * 90.0, 118.0, 90.0, d, 24.0, ACCENT).mid().strong();
        }
        for d in 0..31 {
            let (c, r) = ((d + 6) % 7, (d + 6) / 7);
            let (x, y) = (36.0 + c as f32 * 90.0, 168.0 + r as f32 * 72.0);
            if d == 13 {
                k.block([x + 15.0, y - 9.0, 60.0, 60.0], ACCENT, 30.0);
            }
            let on = if d == 13 { k.on(ACCENT) } else { k.c(INK) };
            k.words(x, y, 90.0, &(d + 1).to_string(), 28.0, on, false).mid();
        }
    };
    "Tables" "Opening hours" "store times open" |k| {
        k.block([0.0, 0.0, 620.0, 470.0], INK, 36.0);
        let c = k.c(SECOND);
        k.icon(44.0, 46.0, 52.0, "Clock", c);
        k.head(116.0, 44.0, 460.0, "Opening hours", 44.0, BG);
        for (i, (d, h)) in [("Monday to Friday", "8 am – 8 pm"), ("Saturday", "8 am – 6 pm"), ("Sunday", "9 am – 1 pm"), ("Holidays", "Closed")].into_iter().enumerate() {
            let y = 140.0 + i as f32 * 74.0;
            k.say(44.0, y, 320.0, d, 28.0, BG);
            k.say(340.0, y, 236.0, h, 28.0, BG).right().strong();
        }
    };
    "Tables" "Week plan" "schedule shifts" |k| {
        for (i, d) in MONTH.iter().enumerate() {
            let x = i as f32 * 160.0;
            k.block([x, 0.0, 146.0, 420.0], SURFACE, 22.0);
            k.label(ShapeKind::Rect, [x + 12.0, 12.0, 122.0, 60.0], if i > 4 { SECOND } else { ACCENT }, 16.0, d, 28.0);
            k.say(x + 14.0, 96.0, 120.0, "8 – 4", 26.0, INK).mid();
        }
    };
    "Tables" "Compare plans" "features yes no" |k| {
        k.table([0.0, 0.0, 1000.0, 400.0], &[&["", "Basic", "Plus", "Pro"], &["Users", "1", "10", "No limit"], &["Reports", "No", "Yes", "Yes"], &["Phone support", "No", "No", "Yes"]], 30.0);
    };

    "Decoration" "Title bar" "header band" |k| templates::component(10, k);
    "Decoration" "Dot grid" "pattern dots" |k| {
        for r in 0..5 {
            for c in 0..8 {
                k.block([c as f32 * 40.0, r as f32 * 40.0, 12.0, 12.0], ACCENT, 6.0);
            }
        }
    };
    "Decoration" "Confetti" "party celebration" |k| {
        for i in 0..26u32 {
            let a = |m: u32| ((i * 53 + m * 17) as f32 * 12.9898).sin().abs() * 437.5 % 1.0;
            let role = [ACCENT, SECOND, QUIET][(i % 3) as usize];
            let c = k.c(role);
            let kind = [ShapeKind::Rect, ShapeKind::Ellipse, ShapeKind::Triangle][(i / 3 % 3) as usize];
            k.shape(kind, [a(37) * 800.0, a(61) * 420.0, 20.0 + a(13) * 12.0, 14.0 + a(29) * 14.0], Fill::Solid(c), 3.0).turned(a(53) * 360.0);
        }
    };
    "Decoration" "Wave lines" "squiggle" |k| {
        for r in 0..3 {
            swoosh(k, (0..=60).map(|i| [i as f32 / 60.0, 0.5 + 0.5 * (i as f32 * 0.52).sin()]), [0.0, r as f32 * 46.0, 520.0, 34.0], 9.0, if r == 1 { SECOND } else { ACCENT });
        }
    };
    "Decoration" "Hand-drawn circle" "mark sketch" |k| {
        swoosh(k, (0..=80).map(|i| {
            let t = i as f32 / 80.0;
            let (s, c) = (t * 7.4 - 2.4).sin_cos();
            [0.5 + c * (0.47 - t * 0.05), 0.5 + s * (0.4 + t * 0.09)]
        }), [0.0, 0.0, 520.0, 200.0], 9.0, ACCENT);
    };
    "Decoration" "Hand-drawn arrow" "sketch point" |k| {
        swoosh(k, (0..=30).map(|i| {
            let t = i as f32 / 30.0;
            [t, 1.0 - (t * 1.9).sin() * 0.9]
        }), [0.0, 40.0, 340.0, 200.0], 10.0, ACCENT);
        swoosh(k, [[0.0, 0.0], [1.0, 0.6], [0.25, 1.0]].into_iter(), [268.0, 28.0, 84.0, 76.0], 10.0, ACCENT);
    };
    "Decoration" "Sunburst" "rays" |k| {
        for i in 0..16 {
            let fill = Fill::Solid(k.c(if i % 2 == 0 { ACCENT } else { SECOND }));
            let from = i as f32 / 16.0;
            k.push(Item::new(0.0, 0.0, 460.0, 460.0, Kind::Shape(Shape { fill, path: sector(from, from + 0.0315, 0.28), ..Default::default() })));
        }
    };
    "Decoration" "Corner leaves" "botanical plant" |k| {
        for (x, y, s, r, role) in [(0.0, 90.0, 260.0, 0.0, ACCENT), (170.0, 20.0, 180.0, 90.0, SECOND), (190.0, 210.0, 150.0, 0.0, ACCENT)] {
            let c = k.c(role);
            k.shape(ShapeKind::Leaf, [x, y, s, s], Fill::Solid(c), 0.0).turned(r);
        }
    };
    "Decoration" "Fine frame" "border elegant corners" |k| {
        k.ring(ShapeKind::Rect, [0.0, 0.0, 900.0, 600.0], 3.0, ACCENT, 0.0);
        k.ring(ShapeKind::Rect, [18.0, 18.0, 864.0, 564.0], 1.5, ACCENT, 0.0);
        for (x, y) in [(0.0, 0.0), (900.0, 0.0), (0.0, 600.0), (900.0, 600.0)] {
            k.shape(ShapeKind::Diamond, [x - 15.0, y - 15.0, 30.0, 30.0], Fill::Solid(k.c(ACCENT)), 0.0);
        }
    };
    "Decoration" "Tape" "sticky strip" |k| {
        let c = k.c(SECOND);
        k.shape(ShapeKind::Rect, [0.0, 0.0, 300.0, 80.0], Fill::Solid(c), 4.0).faded(0.6).turned(-4.0);
    };
    "Decoration" "Glow" "light gradient" |k| {
        let (a, b) = (k.c(ACCENT), k.c(BG));
        k.shape(ShapeKind::Ellipse, [0.0, 0.0, 700.0, 700.0], Fill::Gradient { from: a, to: b, angle: 0.0, radial: true }, 0.0).faded(0.6);
    };
    "Headings" "Title on a banner" "ribbon headline" |k| {
        k.label(ShapeKind::Banner, [0.0, 0.0, 1000.0, 190.0], ACCENT, 0.0, "", 40.0);
        let on = k.on(ACCENT);
        k.words(170.0, 30.0, 660.0, "Grand opening", 78.0, on, true).mid();
    };
    "Headings" "Boxed letters" "blocks spelled" |k| {
        for (i, l) in "HELLO".chars().enumerate() {
            let role = if i % 2 == 0 { ACCENT } else { SECOND };
            k.label(ShapeKind::Rect, [i as f32 * 176.0, 0.0, 160.0, 160.0], role, 28.0, &l.to_string(), 96.0).turned(if i % 2 == 0 { -4.0 } else { 4.0 });
        }
    };
    "Cards" "Sticky notes" "post it ideas brainstorm" |k| {
        for (i, (role, t, a)) in [(ACCENT, "Ask ten customers", -3.0), (SECOND, "Test the new shelf", 2.0), (SURFACE, "Call the printer", -1.5)].into_iter().enumerate() {
            k.label(ShapeKind::Page, [i as f32 * 320.0, 0.0, 290.0, 290.0], role, 0.0, t, 38.0).turned(a).shade(26.0, 12.0, 0.22);
        }
    };
    "Cards" "Hint with pointer" "tooltip label callout" |k| {
        k.label(ShapeKind::Label, [0.0, 0.0, 460.0, 150.0], INK, 24.0, "Look right here", 38.0);
    };
    "Cards" "Thought" "bubble idea dream" |k| {
        k.label(ShapeKind::Thought, [0.0, 0.0, 620.0, 400.0], SURFACE, 0.0, "", 40.0);
        k.head(110.0, 100.0, 400.0, "What if we simply asked?", 46.0, INK).mid();
    };
    "Cards" "Torn note" "paper message" |k| {
        k.label(ShapeKind::TornPaper, [0.0, 0.0, 560.0, 420.0], SURFACE, 0.0, "", 40.0).shade(34.0, 14.0, 0.2);
        k.head(48.0, 48.0, 460.0, "Do not forget", 50.0, INK);
        k.say(48.0, 134.0, 460.0, "Keys to the back door\nInvoice for March\nFlowers for Lina", 32.0, QUIET).list(List::Bullets);
    };
    "Numbers" "Rings of goals" "radial progress chart" |k| {
        k.chart([0.0, 0.0, 460.0, 460.0], ChartKind::Rings, &["Sales", "Service", "Stock"], &[("Reached", &[86.0, 64.0, 42.0])], 24.0);
        for (i, (t, role)) in [("Sales", ACCENT), ("Service", SECOND), ("Stock", QUIET)].into_iter().enumerate() {
            let y = 120.0 + i as f32 * 80.0;
            k.block([510.0, y + 6.0, 32.0, 32.0], role, 10.0);
            k.say(564.0, y, 260.0, t, 34.0, INK).strong();
        }
    };
    "Numbers" "Goals" "progress bars percent" |k| {
        k.block([0.0, 0.0, 700.0, 460.0], SURFACE, 36.0);
        k.head(44.0, 36.0, 600.0, "Where we are", 44.0, INK);
        let c = k.chart([44.0, 120.0, 612.0, 310.0], ChartKind::Progress, &["Plan", "Build", "Launch"], &[("Done", &[100.0, 68.0, 24.0])], 27.0);
        if let Kind::Chart(c) = &mut c.kind {
            c.unit[1] = "%".into();
        }
    };
    "Numbers" "Radar" "spider web skills compare" |k| {
        k.chart([0.0, 0.0, 720.0, 560.0], ChartKind::Radar, &["Price", "Quality", "Service", "Range", "Location", "Speed"], &[("We", &[8.0, 9.0, 9.0, 6.0, 7.0, 8.0]), ("They", &[9.0, 6.0, 5.0, 8.0, 8.0, 6.0])], 26.0);
    };
    "Numbers" "Rated out of ten" "score scale" |k| {
        for i in 0..10 {
            k.block([i as f32 * 74.0, 0.0, 62.0, 96.0], if i < 8 { ACCENT } else { SURFACE }, 18.0);
        }
        k.head(770.0, -4.0, 300.0, "8/10", 84.0, INK);
    };
    "Diagrams" "Mind map" "ideas branches hub" |k| {
        let leaves = [([0.0, 0.0], "Product"), ([0.0, 220.0], "Price"), ([0.0, 440.0], "Place"), ([1000.0, 0.0], "People"), ([1000.0, 220.0], "Process"), ([1000.0, 440.0], "Promise")];
        for (p, _) in leaves {
            let left = p[0] < 1.0;
            k.link([if left { 510.0 } else { 790.0 }, 275.0], [if left { 300.0 } else { 1000.0 }, p[1] + 55.0], 6.0, QUIET, Way::Curve, Tip::None);
        }
        k.label(ShapeKind::Ellipse, [500.0, 145.0, 300.0, 260.0], ACCENT, 0.0, "The idea", 46.0);
        for (i, (p, t)) in leaves.into_iter().enumerate() {
            k.label(ShapeKind::Pill, [p[0], p[1], 300.0, 110.0], if i % 2 == 0 { SURFACE } else { SECOND }, 0.0, t, 34.0);
        }
    };
    "Diagrams" "Flow chart" "decision yes no process" |k| {
        k.label(ShapeKind::Pill, [300.0, 0.0, 320.0, 100.0], INK, 0.0, "Order comes in", 30.0);
        k.link([460.0, 100.0], [460.0, 170.0], 5.0, QUIET, Way::Straight, Tip::Arrow);
        k.label(ShapeKind::Diamond, [290.0, 170.0, 340.0, 230.0], ACCENT, 0.0, "In stock?", 32.0);
        k.link([290.0, 285.0], [140.0, 480.0], 5.0, QUIET, Way::Corner, Tip::Arrow);
        k.link([630.0, 285.0], [780.0, 480.0], 5.0, QUIET, Way::Corner, Tip::Arrow);
        k.say(170.0, 232.0, 100.0, "Yes", 28.0, INK).strong();
        k.say(660.0, 232.0, 100.0, "No", 28.0, INK).strong();
        k.label(ShapeKind::Rect, [0.0, 480.0, 280.0, 120.0], SURFACE, 22.0, "Pack and send", 30.0);
        k.label(ShapeKind::Rect, [640.0, 480.0, 280.0, 120.0], SURFACE, 22.0, "Order more", 30.0);
    };
    "Diagrams" "Target" "goal circles aim" |k| {
        for (i, (role, t)) in [(SURFACE, "Everyone"), (SECOND, "Interested"), (ACCENT, "Ready")].into_iter().enumerate() {
            let d = 560.0 - i as f32 * 180.0;
            k.shape(ShapeKind::Ellipse, [(560.0 - d) / 2.0, 560.0 - d, d, d], Fill::Solid(k.c(role)), 0.0);
            let on = k.on(role);
            k.words(130.0, 580.0 - d + if i == 2 { 60.0 } else { 14.0 }, 300.0, t, 32.0, on, false).mid().strong();
        }
    };
    "Diagrams" "Stairs" "growth steps up" |k| {
        for (i, t) in ["Learn", "Try", "Improve", "Master"].into_iter().enumerate() {
            let h = 130.0 + i as f32 * 110.0;
            k.block([i as f32 * 230.0, 460.0 - h, 220.0, h], if i == 3 { ACCENT } else { SURFACE }, 16.0);
            let on = k.on(if i == 3 { ACCENT } else { SURFACE });
            k.words(i as f32 * 230.0 + 10.0, 486.0 - h, 200.0, t, 34.0, on, false).mid().strong();
        }
        k.link([30.0, 250.0], [700.0, -40.0], 7.0, SECOND, Way::Curve, Tip::Arrow);
    };
    "Diagrams" "Gears" "teamwork machine parts" |k| {
        for (b, role, icon) in [([0.0, 120.0, 340.0, 340.0], ACCENT, "Person"), ([296.0, 0.0, 250.0, 250.0], SECOND, "Lightning"), ([330.0, 262.0, 200.0, 200.0], INK, "Star")] {
            k.shape(ShapeKind::Gear, b, Fill::Solid(k.c(role)), 0.0);
            let (c, s) = (k.c(role), b[2] * 0.17);
            k.icon(b[0] + (b[2] - s) / 2.0, b[1] + (b[3] - s) / 2.0, s, icon, c);
        }
    };
    "Diagrams" "Project plan" "gantt bars weeks schedule roadmap" |k| {
        for w in 0..6 {
            k.say(300.0 + w as f32 * 140.0, 0.0, 140.0, &format!("Week {}", w + 1), 24.0, QUIET).mid();
            k.line([300.0 + w as f32 * 140.0, 44.0], [300.0 + w as f32 * 140.0, 440.0], 2.0, SURFACE);
        }
        for (i, (t, from, long, role)) in [("Research", 0.0, 2.0, ACCENT), ("Design", 1.0, 2.5, SECOND), ("Build", 2.5, 2.5, INK), ("Launch", 5.0, 1.0, ACCENT)].into_iter().enumerate() {
            let y = 64.0 + i as f32 * 96.0;
            k.say(0.0, y + 14.0, 280.0, t, 32.0, INK).strong();
            k.block([300.0 + from * 140.0 + 6.0, y, long * 140.0 - 12.0, 70.0], role, 35.0);
        }
    };
    "Diagrams" "Data and cloud" "server storage database technology" |k| {
        k.label(ShapeKind::Cloud, [330.0, 0.0, 380.0, 230.0], ACCENT, 0.0, "", 30.0);
        let on = k.on(ACCENT);
        k.words(370.0, 104.0, 300.0, "Cloud", 44.0, on, true).mid();
        for (i, t) in ["Shop", "Stock", "Office"].into_iter().enumerate() {
            let x = i as f32 * 400.0;
            k.link([520.0, 236.0], [x + 120.0, 380.0], 5.0, QUIET, Way::Tree, Tip::Arrow);
            k.shape(ShapeKind::Cylinder, [x + 40.0, 390.0, 160.0, 180.0], Fill::Solid(k.c(if i == 1 { SECOND } else { INK })), 0.0);
            k.say(x, 590.0, 240.0, t, 30.0, INK).mid().strong();
        }
    };
    "People" "Persona" "customer profile target group" |k| {
        k.block([0.0, 0.0, 900.0, 480.0], SURFACE, 40.0);
        k.art([44.0, 44.0, 260.0, 260.0], Art::Eva, ShapeKind::Squircle, 0.0);
        k.head(44.0, 326.0, 280.0, "Lea, 34", 44.0, INK);
        k.say(44.0, 384.0, 280.0, "Shops on Saturdays", 26.0, QUIET);
        for (i, (t, s)) in [("Wants", "Fresh food without a long search"), ("Worries", "Prices that change every week"), ("Finds us", "Through friends and the leaflet")].into_iter().enumerate() {
            let y = 48.0 + i as f32 * 136.0;
            k.tag(370.0, y, 480.0, &t.to_uppercase(), 22.0, ACCENT);
            k.say(370.0, y + 36.0, 480.0, s, 31.0, INK);
        }
    };
    "People" "Speakers in a talk" "chat dialogue conversation" |k| {
        for (i, (art, t)) in [(Art::Ben, "How long will it take?"), (Art::Cora, "Two weeks, maybe less."), (Art::Ben, "Perfect, let us start.")].into_iter().enumerate() {
            let (y, own) = (i as f32 * 150.0, i % 2 == 1);
            k.art([if own { 744.0 } else { 0.0 }, y, 96.0, 96.0], art, ShapeKind::Ellipse, 0.0);
            k.label(ShapeKind::Rect, [if own { 200.0 } else { 120.0 }, y, 520.0, 110.0], if own { ACCENT } else { SURFACE }, 36.0, t, 33.0);
        }
    };
    "Promotion" "Seal of quality" "guarantee premium badge" |k| {
        k.shape(ShapeKind::Seal, [0.0, 0.0, 380.0, 380.0], Fill::Solid(k.c(ACCENT)), 0.0);
        k.ring(ShapeKind::Ellipse, [48.0, 48.0, 284.0, 284.0], 4.0, BG, 0.0);
        let on = k.on(ACCENT);
        k.words(60.0, 112.0, 260.0, "100%", 84.0, on, true).mid();
        k.words(60.0, 212.0, 260.0, "GUARANTEE", 27.0, on, false).mid().strong().spacing(90.0);
        for x in [70.0, 210.0] {
            k.shape(ShapeKind::Bookmark, [x, 360.0, 100.0, 130.0], Fill::Solid(k.c(SECOND)), 0.0).turned(if x < 100.0 { 12.0 } else { -12.0 });
        }
        k.items.rotate_right(2);
    };
    "Promotion" "Shout" "flash sale wow burst" |k| {
        k.shape(ShapeKind::Shout, [16.0, 18.0, 520.0, 420.0], Fill::Solid(k.c(INK)), 0.0);
        k.shape(ShapeKind::Shout, [0.0, 0.0, 520.0, 420.0], Fill::Solid(k.c(SECOND)), 0.0);
        let on = k.on(SECOND);
        k.words(70.0, 142.0, 380.0, "WOW!", 100.0, on, true).mid().turned(-8.0);
    };
    "Promotion" "Loyalty card" "stamps coffee free" |k| {
        k.block([0.0, 0.0, 840.0, 460.0], INK, 40.0);
        k.head(52.0, 40.0, 740.0, "Your tenth coffee is free", 48.0, BG);
        for i in 0..10 {
            let (x, y) = (52.0 + (i % 5) as f32 * 150.0, 140.0 + (i / 5) as f32 * 150.0);
            k.block([x, y, 124.0, 124.0], if i == 9 { SECOND } else { ACCENT }, 62.0).faded(if i < 4 || i == 9 { 1.0 } else { 0.35 });
            let c = k.on(if i == 9 { SECOND } else { ACCENT });
            k.icon(x + 36.0, y + 36.0, 52.0, if i == 9 { "Gift" } else { "Coffee" }, c);
        }
    };
    "Tables" "Week strip" "calendar days plan" |k| {
        for (i, d) in MONTH.into_iter().enumerate() {
            let (x, on) = (i as f32 * 150.0, i == 3);
            k.block([x, 0.0, 134.0, 190.0], if on { ACCENT } else { SURFACE }, 34.0);
            let c = if on { k.on(ACCENT) } else { k.c(INK) };
            k.words(x, 34.0, 134.0, d, 28.0, c, false).mid();
            k.words(x, 82.0, 134.0, &(14 + i).to_string(), 58.0, c, true).mid();
        }
    };
    "Decoration" "Pattern band" "stripes border strip" |k| {
        let fill = Fill::Pattern { pattern: Pattern::Triangles, ink: k.c(BG), paper: k.c(ACCENT), size: 60.0 };
        k.shape(ShapeKind::Rect, [0.0, 0.0, 1200.0, 120.0], fill, 0.0);
    };
    "Decoration" "Playful shapes" "memphis geometric" |k| {
        let dots = Fill::Pattern { pattern: Pattern::Dots, ink: k.c(INK), paper: k.c(SECOND), size: 34.0 };
        k.shape(ShapeKind::HalfCircle, [0.0, 90.0, 320.0, 160.0], dots, 0.0).turned(-20.0);
        k.shape(ShapeKind::Triangle, [340.0, 0.0, 200.0, 180.0], Fill::Solid(k.c(ACCENT)), 0.0).turned(14.0);
        let lines = Fill::Pattern { pattern: Pattern::Stripes, ink: k.c(ACCENT), paper: k.c(SURFACE), size: 26.0 };
        k.shape(ShapeKind::Ellipse, [560.0, 80.0, 180.0, 180.0], lines, 0.0);
        k.ring(ShapeKind::Ellipse, [300.0, 200.0, 110.0, 110.0], 18.0, INK, 0.0);
    };
    "Decoration" "Flowers" "spring garden blossoms" |k| {
        for (x, y, d, role) in [(0.0, 60.0, 260.0, ACCENT), (230.0, 0.0, 180.0, SECOND), (380.0, 130.0, 220.0, ACCENT), (200.0, 210.0, 140.0, SURFACE)] {
            k.shape(ShapeKind::Flower, [x, y, d, d], Fill::Solid(k.c(role)), 0.0).turned(x * 0.1);
            let m = d * 0.26;
            k.shape(ShapeKind::Ellipse, [x + (d - m) / 2.0, y + (d - m) / 2.0, m, m], Fill::Solid(k.c(if role == SECOND { ACCENT } else { SECOND })), 0.0);
        }
    };
    "Decoration" "Sun and clouds" "sky weather summer" |k| {
        k.shape(ShapeKind::Sun, [260.0, 0.0, 300.0, 300.0], Fill::Solid(k.c(SECOND)), 0.0);
        k.shape(ShapeKind::Cloud, [0.0, 130.0, 420.0, 230.0], Fill::Solid(k.c(SURFACE)), 0.0).shade(24.0, 8.0, 0.12);
        k.shape(ShapeKind::Cloud, [450.0, 210.0, 280.0, 150.0], Fill::Solid(k.c(SURFACE)), 0.0).shade(24.0, 8.0, 0.12);
    };
    "Decoration" "Postage stamps" "travel letter mail" |k| {
        for (i, (art, a)) in [(Art::Dunes, -5.0), (Art::Sea, 4.0)].into_iter().enumerate() {
            let x = i as f32 * 330.0;
            k.shape(ShapeKind::Stamp, [x, 0.0, 300.0, 370.0], Fill::Solid([252, 250, 244]), 0.0).turned(a).shade(24.0, 10.0, 0.22);
            k.art([x + 30.0, 30.0, 240.0, 310.0], art, ShapeKind::Rect, 0.0).turned(a);
        }
    };
}

/// The layers of a component for a slide 1920 units wide, and the pictures they need. The corner is at the origin.
pub fn make(i: usize, look: &Look) -> (Vec<Item>, Assets) {
    let mut k = Kit::new(look);
    (PARTS[i].draw)(&mut k);
    let b = bounds_of(&k.items.iter().flat_map(|i| i.corners()).collect::<Vec<_>>());
    let group = (k.items.len() > 1).then(new_id);
    for i in &mut k.items {
        i.x -= b[0];
        i.y -= b[1];
        i.group = group;
    }
    (k.items, k.assets)
}
