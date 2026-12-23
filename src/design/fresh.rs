//! More designs: drawings on graph paper, comics, scrapbooks, quizzes and plans.

use super::art::Art;
use super::chart::ChartKind;
use super::premium::{Pages, flat, icon, on, stars};
use super::templates::*;
use super::text::List;
use super::*;
use ShapeKind::{Banner, Bookmark, Bubble, Cloud, Diamond, Ellipse, Flower, Gear, HalfCircle, Label, Pill, Pin, Rect, RoundBubble, Seal, Shout, Stamp, Star4, Star5, Sun, Thought, Ticket, TornPaper, Triangle};

const COMIC: usize = 27;
const POSTCARD: usize = 28;
const MEMPHIS: usize = 29;
const QUIZ: usize = 31;
const BLUEPRINT: usize = 26;
const HOLIDAY: usize = 30;

/// A colour between two of the look.
fn between(k: &Kit, a: usize, b: usize, t: f32) -> Rgb {
    let (a, b) = (k.c(a), k.c(b));
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8)
}

fn print(k: &Kit, pattern: Pattern, ink: usize, paper: usize, size: f32) -> Fill {
    Fill::Pattern { pattern, ink: k.c(ink), paper: k.c(paper), size }
}

/// A quiet pattern behind everything.
fn paper(k: &mut Kit, pattern: Pattern, role: usize, strength: f32, size: f32) {
    k.back = Fill::Pattern { pattern, ink: between(k, BG, role, strength), paper: k.c(BG), size };
}

/// Comes with a click.
fn later(item: &mut Item) {
    item.on_click = true;
}

// -------------------------------------------------------------------------------------------------------
// Blueprint: plans on graph paper

fn sheet(k: &mut Kit, title: &str, n: usize) {
    paper(k, Pattern::Grid, INK, 0.11, 60.0);
    k.ring(Rect, [40.0, 40.0, 1840.0, 1000.0], 3.0, INK, 0.0);
    k.ring(Rect, [1360.0, 950.0, 520.0, 90.0], 3.0, INK, 0.0);
    k.tag(1390.0, 980.0, 340.0, "PROJECT NORTH", 24.0, INK);
    k.say(1700.0, 978.0, 150.0, &format!("{n} / 6"), 26.0, ACCENT).right().strong();
    if !title.is_empty() {
        k.head(110.0, 100.0, 1500.0, title, 84.0, INK);
    }
}

const BLUEPRINT_PAGES: Pages = &[
    |k| {
        sheet(k, "", 1);
        k.shape(ShapeKind::Cube, [1130.0, 200.0, 560.0, 560.0], Fill::None, 0.0).enters(Entrance::Fade);
        if let Some(Item { kind: Kind::Shape(s), .. }) = k.items.last_mut() {
            s.border = Border { width: 5.0, color: k.look.colors[ACCENT], dash: Dash::Solid };
        }
        k.link([1130.0, 820.0], [1690.0, 820.0], 3.0, INK, Way::Straight, Tip::Arrow);
        k.say(1310.0, 836.0, 200.0, "4.80 m", 30.0, INK).mid();
        k.tag(116.0, 280.0, 800.0, "PROJECT PLAN", 32.0, ACCENT);
        k.head(110.0, 340.0, 960.0, "Built to\nlast", 210.0, INK).leading(0.98).enters(Entrance::Wipe);
        k.say(116.0, 800.0, 860.0, "What we build, who builds it and when it opens.", 38.0, QUIET);
    },
    |k| {
        sheet(k, "The parts", 2);
        for (i, (kind, t, s)) in [(ShapeKind::Cube, "Structure", "Steel frame, ready made and bolted on site"), (Gear, "Machines", "Air, light and water in one room"), (ShapeKind::Shield, "Safety", "Two ways out of every floor")].into_iter().enumerate() {
            let x = 110.0 + i as f32 * 590.0;
            k.ring(Rect, [x, 270.0, 520.0, 600.0], 3.0, INK, 0.0).enters(Entrance::Rise);
            flat(k, kind, [x + 150.0, 330.0, 220.0, 220.0], ACCENT);
            k.head(x + 40.0, 610.0, 440.0, t, 56.0, INK).mid();
            k.say(x + 50.0, 700.0, 420.0, s, 32.0, QUIET).mid();
        }
    },
    |k| {
        sheet(k, "Who decides", 3);
        k.link([960.0, 380.0], [350.0, 560.0], 4.0, INK, Way::Tree, Tip::None);
        k.link([960.0, 380.0], [960.0, 560.0], 4.0, INK, Way::Straight, Tip::None);
        k.link([960.0, 380.0], [1570.0, 560.0], 4.0, INK, Way::Tree, Tip::None);
        k.label(Rect, [710.0, 250.0, 500.0, 130.0], ACCENT, 0.0, "Project lead", 42.0);
        for (i, (t, s)) in [("Design", "Plans and permits"), ("Site", "Crew and deliveries"), ("Budget", "Offers and invoices")].into_iter().enumerate() {
            let x = 130.0 + i as f32 * 610.0;
            k.block([x, 560.0, 440.0, 240.0], SURFACE, 0.0).enters(Entrance::Drop);
            k.head(x + 30.0, 600.0, 380.0, t, 52.0, INK).mid();
            k.say(x + 30.0, 690.0, 380.0, s, 32.0, QUIET).mid();
        }
    },
    |k| {
        sheet(k, "Twelve weeks", 4);
        for w in 0..6 {
            let x = 480.0 + w as f32 * 220.0;
            k.say(x, 250.0, 220.0, &format!("Week {}", w * 2 + 1), 28.0, QUIET);
            k.line([x, 300.0], [x, 880.0], 2.0, QUIET).faded(0.5);
        }
        for (i, (t, from, long, role)) in [("Ground", 0.0, 1.5, ACCENT), ("Frame", 1.0, 2.0, SECOND), ("Roof", 2.5, 1.5, ACCENT), ("Inside", 3.0, 2.5, SECOND), ("Opening", 5.5, 0.5, INK)].into_iter().enumerate() {
            let y = 320.0 + i as f32 * 112.0;
            k.say(116.0, y + 18.0, 340.0, t, 38.0, INK).strong();
            k.block([480.0 + from * 220.0, y, long * 220.0, 80.0], role, 0.0).enters(Entrance::Wipe);
        }
    },
    |k| {
        sheet(k, "What it costs", 5);
        k.chart([110.0, 260.0, 1000.0, 640.0], ChartKind::Stacked, &["Q1", "Q2", "Q3", "Q4"], &[("Material", &[320.0, 480.0, 260.0, 120.0]), ("Work", &[180.0, 300.0, 340.0, 220.0])], 30.0);
        k.head(1200.0, 300.0, 600.0, "₱2.2 M", 130.0, ACCENT);
        k.say(1206.0, 470.0, 580.0, "in total, a tenth of it kept back for surprises", 38.0, INK);
        k.say(1206.0, 660.0, 580.0, "Prices from the three offers of last month.", 30.0, QUIET);
    },
    |k| {
        sheet(k, "", 6);
        flat(k, Seal, [1240.0, 230.0, 460.0, 460.0], ACCENT).enters(Entrance::Spin);
        on(k, 1290.0, 390.0, 360.0, "GO!", 130.0, ACCENT, true).mid();
        k.head(110.0, 300.0, 1080.0, "We need your\nyes today", 140.0, INK).leading(1.02);
        k.say(116.0, 660.0, 900.0, "The crane is booked for Monday at seven.", 40.0, QUIET);
        k.say(116.0, 800.0, 900.0, "name@example.com   ·   +63 900 000 0000", 32.0, INK);
    },
];

// -------------------------------------------------------------------------------------------------------
// Comic

/// A picture box with a thick black edge.
fn panel(k: &mut Kit, b: [f32; 4], fill: Fill) {
    k.shape(Rect, b, fill, 0.0);
    k.ring(Rect, b, 10.0, INK, 0.0);
}

fn shout(k: &mut Kit, b: [f32; 4], text: &str, size: f32, role: usize) {
    flat(k, Shout, [b[0] + 14.0, b[1] + 16.0, b[2], b[3]], INK);
    flat(k, Shout, b, role).enters(Entrance::Pop);
    on(k, b[0] + b[2] * 0.1, b[1] + b[3] * 0.5 - size * 0.62, b[2] * 0.8, text, size, role, true).mid().turned(-6.0).enters(Entrance::Pop);
}

/// Words somebody says: white with a black edge.
fn speech(k: &mut Kit, kind: ShapeKind, b: [f32; 4], text: &str, size: f32) {
    let ink = k.c(INK);
    let item = k.label(kind, b, BG, 30.0, text, size);
    if let Kind::Shape(s) = &mut item.kind {
        s.border = Border { width: 7.0, color: ink, dash: Dash::Solid };
    }
    item.entrance = Entrance::Pop;
}

const COMIC_PAGES: Pages = &[
    |k| {
        k.back = print(k, Pattern::Dots, SECOND, ACCENT, 46.0);
        k.way = Transition::Push;
        shout(k, [190.0, 90.0, 1540.0, 760.0], "THE BIG IDEA", 190.0, BG);
        k.block([560.0, 880.0, 800.0, 110.0], INK, 0.0).turned(-2.0);
        on(k, 580.0, 902.0, 760.0, "A story in five pictures", 48.0, INK, false).mid().strong().turned(-2.0);
    },
    |k| {
        k.way = Transition::Push;
        let dots = print(k, Pattern::Dots, SURFACE, BG, 40.0);
        panel(k, [50.0, 50.0, 1080.0, 980.0], dots);
        panel(k, [1170.0, 50.0, 700.0, 470.0], Fill::Solid(k.c(SECOND)));
        panel(k, [1170.0, 560.0, 700.0, 470.0], Fill::Solid(k.c(ACCENT)));
        k.art([130.0, 440.0, 560.0, 585.0], Art::Ben, ShapeKind::Arch, 0.0);
        speech(k, Bubble, [560.0, 110.0, 520.0, 330.0], "Our queue is longer than the shop!", 50.0);
        k.art([1210.0, 200.0, 300.0, 315.0], Art::Dan, ShapeKind::Arch, 0.0);
        speech(k, Thought, [1440.0, 80.0, 390.0, 260.0], "Lunch…", 46.0);
        shout(k, [1230.0, 610.0, 580.0, 370.0], "HELP!", 104.0, BG);
    },
    |k| {
        k.way = Transition::Push;
        k.back = print(k, Pattern::Stripes, SURFACE, BG, 90.0);
        flat(k, Ellipse, [1130.0, 180.0, 720.0, 720.0], ACCENT);
        icon(k, 1310.0, 360.0, 360.0, "Idea", INK);
        k.head(100.0, 130.0, 1000.0, "Then somebody had an idea", 124.0, INK).leading(1.02);
        k.say(106.0, 580.0, 900.0, "What if people could pay before they reach the counter?", 48.0, INK);
        speech(k, Label, [106.0, 790.0, 720.0, 180.0], "Simple. Cheap. Done in a week.", 40.0);
    },
    |k| {
        k.way = Transition::Push;
        k.back = print(k, Pattern::Dots, SURFACE, BG, 40.0);
        k.head(90.0, 70.0, 1500.0, "And the numbers went…", 90.0, INK);
        panel(k, [90.0, 230.0, 1050.0, 770.0], Fill::Solid(k.c(BG)));
        k.chart([140.0, 280.0, 950.0, 670.0], ChartKind::Columns, &["Mon", "Tue", "Wed", "Thu", "Fri"], &[("Minutes", &[24.0, 19.0, 12.0, 7.0, 3.0])], 32.0);
        shout(k, [1160.0, 260.0, 710.0, 560.0], "DOWN!", 140.0, SECOND);
        k.say(1200.0, 850.0, 640.0, "From 24 minutes to 3", 42.0, INK).mid().strong();
    },
    |k| {
        k.way = Transition::Push;
        k.back = print(k, Pattern::Dots, ACCENT, SECOND, 46.0);
        shout(k, [330.0, 110.0, 1260.0, 720.0], "THE END", 200.0, BG);
        speech(k, RoundBubble, [1290.0, 700.0, 520.0, 280.0], "…or only the beginning?", 46.0);
        k.block([110.0, 880.0, 700.0, 100.0], INK, 0.0);
        on(k, 130.0, 902.0, 660.0, "name@example.com", 42.0, INK, false).mid();
    },
];

// -------------------------------------------------------------------------------------------------------
// Scrapbook

fn photo(k: &mut Kit, b: [f32; 4], art: Art, turn: f32) {
    k.shape(Rect, b, Fill::Solid([255; 3]), 4.0).turned(turn).shade(40.0, 14.0, 0.25);
    let m = b[2] * 0.05;
    // The picture sits a little higher than the middle, and turns with the card around the same point.
    k.art([b[0] + m, b[1] + m, b[2] - 2.0 * m, b[3] - 2.0 * m], art, Rect, 0.0).turned(turn);
}

fn tape(k: &mut Kit, x: f32, y: f32, turn: f32) {
    let fill = print(k, Pattern::Stripes, SURFACE, SECOND, 22.0);
    k.shape(Rect, [x, y, 210.0, 56.0], fill, 0.0).turned(turn).faded(0.85);
}

const SCRAP_PAGES: Pages = &[
    |k| {
        paper(k, Pattern::Dots, QUIET, 0.22, 44.0);
        photo(k, [1000.0, 140.0, 760.0, 600.0], Art::Sea, 4.0);
        tape(k, 1290.0, 110.0, -8.0);
        k.shape(Stamp, [880.0, 620.0, 300.0, 360.0], Fill::Solid([255; 3]), 0.0).turned(-7.0).shade(24.0, 10.0, 0.22);
        k.art([912.0, 652.0, 236.0, 296.0], Art::Mountains, Rect, 0.0).turned(-7.0);
        k.head(110.0, 270.0, 820.0, "Ten days\nby the sea", 150.0, INK).leading(1.02);
        k.say(116.0, 620.0, 700.0, "A travel diary by Lina and Tom", 40.0, QUIET);
        k.link([130.0, 780.0], [760.0, 860.0], 6.0, ACCENT, Way::Curve, Tip::Arrow);
    },
    |k| {
        paper(k, Pattern::Dots, QUIET, 0.22, 44.0);
        k.head(110.0, 90.0, 1200.0, "Where we went", 96.0, INK);
        let stops = [(180.0, 700.0, "Harbor"), (640.0, 420.0, "Old town"), (1080.0, 690.0, "Lighthouse"), (1540.0, 380.0, "Island")];
        for w in stops.windows(2) {
            k.link([w[0].0 + 60.0, w[0].1 + 120.0], [w[1].0 + 60.0, w[1].1 + 120.0], 7.0, QUIET, Way::Curve, Tip::None);
            if let Some(Item { kind: Kind::Line(l), .. }) = k.items.last_mut() {
                l.stroke.dash = Dash::Dashed;
            }
        }
        for (i, (x, y, t)) in stops.into_iter().enumerate() {
            flat(k, Pin, [x, y, 120.0, 150.0], if i % 2 == 0 { ACCENT } else { SECOND }).enters(Entrance::Drop);
            k.head(x - 130.0, y + 170.0, 380.0, t, 46.0, INK).mid();
            k.say(x - 130.0, y + 232.0, 380.0, &format!("Day {}", i * 3 + 1), 30.0, QUIET).mid();
        }
    },
    |k| {
        paper(k, Pattern::Dots, QUIET, 0.22, 44.0);
        photo(k, [110.0, 130.0, 560.0, 560.0], Art::Dunes, -4.0);
        photo(k, [680.0, 340.0, 560.0, 560.0], Art::City, 3.0);
        photo(k, [1250.0, 130.0, 560.0, 560.0], Art::Leaves, -2.0);
        for (x, y, a) in [(280.0, 100.0, 6.0), (860.0, 310.0, -5.0), (1420.0, 100.0, 4.0)] {
            tape(k, x, y, a);
        }
        for (x, y, t) in [(140.0, 750.0, "Sand in every shoe"), (700.0, 940.0, "Lights at nine"), (1280.0, 750.0, "The green path")] {
            k.head(x, y, 500.0, t, 44.0, INK).mid();
        }
    },
    |k| {
        paper(k, Pattern::Dots, QUIET, 0.22, 44.0);
        flat(k, TornPaper, [110.0, 110.0, 820.0, 860.0], SURFACE).turned(-1.5).shade(40.0, 14.0, 0.2);
        k.head(180.0, 180.0, 680.0, "What to pack", 76.0, INK);
        k.say(180.0, 330.0, 680.0, "A hat that stays on\nShoes for wet stones\nA book you may lose\nCoins for the ferry\nSpace for shells", 42.0, INK).list(List::Bullets).leading(1.65);
        photo(k, [1060.0, 180.0, 720.0, 640.0], Art::Podium, 3.0);
        tape(k, 1320.0, 150.0, -4.0);
        k.say(1080.0, 880.0, 680.0, "We used half of it.", 40.0, QUIET).mid().slanted();
    },
    |k| {
        k.backdrop(Art::Sea, 1.0);
        flat(k, TornPaper, [460.0, 250.0, 1000.0, 520.0], BG).turned(-1.5).shade(50.0, 18.0, 0.3);
        k.head(520.0, 350.0, 880.0, "See you there", 112.0, INK).mid();
        k.say(520.0, 530.0, 880.0, "All photos: www.example.com", 38.0, QUIET).mid();
    },
];

// -------------------------------------------------------------------------------------------------------
// Memphis: a playful workshop

fn toys(k: &mut Kit) {
    let (dots, lines, zig) = (print(k, Pattern::Dots, INK, SECOND, 40.0), print(k, Pattern::Stripes, ACCENT, BG, 34.0), print(k, Pattern::Zigzag, INK, SURFACE, 40.0));
    k.shape(HalfCircle, [1500.0, 60.0, 520.0, 260.0], dots, 0.0).turned(35.0);
    k.shape(Ellipse, [1580.0, 720.0, 300.0, 300.0], lines, 0.0);
    k.shape(Triangle, [1290.0, 830.0, 230.0, 210.0], zig, 0.0).turned(-18.0);
    flat(k, Rect, [1430.0, 420.0, 150.0, 150.0], ACCENT).turned(20.0);
    k.ring(Ellipse, [1690.0, 430.0, 150.0, 150.0], 24.0, INK, 0.0);
}

const MEMPHIS_PAGES: Pages = &[
    |k| {
        toys(k);
        k.label(Pill, [110.0, 180.0, 330.0, 74.0], INK, 0.0, "Workshop", 34.0);
        k.head(104.0, 300.0, 1200.0, "Play first,\nplan later", 180.0, INK).leading(1.0).enters(Entrance::Rise);
        k.say(112.0, 730.0, 1000.0, "Half a day of making things with paper, scissors and no phones.", 42.0, QUIET);
    },
    |k| {
        k.head(110.0, 100.0, 1400.0, "The morning", 110.0, INK);
        for (i, (h, t, s)) in [("9:00", "Hello", "Names and a silly question"), ("9:30", "Make", "Ten ideas in ten minutes"), ("10:45", "Break", "Coffee, and fruit"), ("11:00", "Show", "Everyone, one minute each")].into_iter().enumerate() {
            let (x, y) = (110.0 + (i % 2) as f32 * 870.0, 310.0 + (i / 2) as f32 * 350.0);
            let role = [ACCENT, SECOND, SURFACE, INK][i];
            k.block([x + 16.0, y + 16.0, 830.0, 300.0], INK, 0.0);
            k.block([x, y, 830.0, 300.0], role, 0.0).enters(Entrance::Pop);
            on(k, x + 44.0, y + 40.0, 400.0, h, 88.0, role, true);
            on(k, x + 380.0, y + 56.0, 420.0, t, 56.0, role, true);
            on(k, x + 380.0, y + 142.0, 410.0, s, 34.0, role, false);
        }
    },
    |k| {
        k.back = Fill::Solid(k.c(SECOND));
        let fill = print(k, Pattern::Waves, ACCENT, SECOND, 70.0);
        k.shape(Rect, [0.0, 0.0, 1920.0, 220.0], fill, 0.0);
        let fill = print(k, Pattern::Waves, ACCENT, SECOND, 70.0);
        k.shape(Rect, [0.0, 860.0, 1920.0, 220.0], fill, 0.0);
        on(k, 160.0, 380.0, 1600.0, "Every wrong answer is a door", 140.0, SECOND, true).mid().leading(1.05);
    },
    |k| {
        k.head(110.0, 100.0, 1400.0, "Three rules", 110.0, INK);
        for (i, (kind, t)) in [(Flower, "Say yes, and…"), (Star4, "Draw it, even badly"), (ShapeKind::Clover, "Keep nothing secret")].into_iter().enumerate() {
            let x = 110.0 + i as f32 * 590.0;
            flat(k, kind, [x + 60.0, 320.0, 400.0, 400.0], [ACCENT, SECOND, INK][i]).enters(Entrance::Spin);
            on(k, x + 60.0, 445.0, 400.0, &(i + 1).to_string(), 120.0, [ACCENT, SECOND, INK][i], true).mid();
            k.head(x, 780.0, 520.0, t, 50.0, INK).mid();
        }
    },
    |k| {
        toys(k);
        k.head(104.0, 320.0, 1200.0, "Thank you\nfor playing", 170.0, INK).leading(1.0);
        k.say(112.0, 730.0, 1000.0, "Take your paper home. The scissors stay here.", 42.0, QUIET);
    },
];

// -------------------------------------------------------------------------------------------------------
// Quiz night: answers come with a click

fn question(k: &mut Kit, n: usize, ask: &str, answers: [&str; 4], right: usize) {
    k.back = Fill::Gradient { from: k.c(SURFACE), to: k.c(BG), angle: 90.0, radial: false };
    k.way = Transition::Zoom;
    k.label(Pill, [110.0, 90.0, 350.0, 80.0], SECOND, 0.0, &format!("Question {n}"), 38.0);
    k.head(110.0, 230.0, 1700.0, ask, 96.0, INK).leading(1.05);
    for (i, t) in answers.into_iter().enumerate() {
        let (x, y) = (110.0 + (i % 2) as f32 * 870.0, 600.0 + (i / 2) as f32 * 200.0);
        k.block([x, y, 830.0, 160.0], BG, 80.0).enters(Entrance::Rise);
        k.ring(Rect, [x, y, 830.0, 160.0], 5.0, ACCENT, 80.0);
        k.label(Ellipse, [x + 28.0, y + 28.0, 104.0, 104.0], ACCENT, 0.0, ["A", "B", "C", "D"][i], 46.0);
        k.say(x + 170.0, y + 50.0, 560.0, t, 46.0, INK).strong();
    }
    let (x, y) = (110.0 + (right % 2) as f32 * 870.0, 600.0 + (right / 2) as f32 * 200.0);
    later(k.ring(Rect, [x - 8.0, y - 8.0, 846.0, 176.0], 14.0, SECOND, 88.0).enters(Entrance::Pop));
    // Comes along with the ring, on the same click.
    flat(k, ShapeKind::Check, [x + 720.0, y + 40.0, 80.0, 80.0], SECOND).enters(Entrance::Pop);
}

const QUIZ_PAGES: Pages = &[
    |k| {
        k.back = Fill::Gradient { from: k.c(ACCENT), to: k.c(BG), angle: 0.0, radial: true };
        k.way = Transition::Zoom;
        for (x, y, s, a) in [(160.0, 160.0, 130.0, 12.0), (1660.0, 110.0, 170.0, -14.0), (260.0, 780.0, 170.0, -20.0), (1500.0, 800.0, 120.0, 18.0)] {
            flat(k, Star5, [x, y, s, s], SECOND).turned(a).enters(Entrance::Spin);
        }
        k.head(160.0, 270.0, 1600.0, "Quiz night", 280.0, INK).mid().enters(Entrance::Pop);
        k.say(260.0, 640.0, 1400.0, "Phones away, pens out. Four answers, only one is right.", 46.0, INK).mid();
        k.label(Pill, [710.0, 790.0, 500.0, 120.0], SECOND, 0.0, "Click to begin", 48.0);
    },
    |k| question(k, 1, "Which planet has the shortest day?", ["Mars", "Jupiter", "Venus", "Earth"], 1),
    |k| question(k, 2, "How many hearts does an octopus have?", ["One", "Two", "Three", "Eight"], 2),
    |k| question(k, 3, "Which fruit floats because it is a quarter air?", ["Apple", "Grape", "Mango", "Cherry"], 0),
    |k| {
        k.way = Transition::Zoom;
        k.head(110.0, 80.0, 1700.0, "The winners", 120.0, INK).mid();
        for (n, x, h, role, name) in [("2", 380.0, 360.0, SURFACE, "Team Blue"), ("1", 770.0, 520.0, SECOND, "Team Gold"), ("3", 1160.0, 250.0, ACCENT, "Team Pink")] {
            later(k.block([x, 1080.0 - h, 380.0, h], role, 0.0).enters(Entrance::Rise));
            on(k, x, 1110.0 - h, 380.0, n, 150.0, role, true).mid();
            k.head(x, 1000.0 - h, 380.0, name, 48.0, INK).mid();
        }
        flat(k, ShapeKind::Crown, [870.0, 320.0, 180.0, 130.0], SECOND).enters(Entrance::Drop);
    },
];

// -------------------------------------------------------------------------------------------------------
// Strategy: one idea per page, with the diagrams that go with it

const STRATEGY_PAGES: Pages = &[
    |k| {
        k.block([0.0, 0.0, 720.0, 1080.0], ACCENT, 0.0);
        let fill = Fill::Pattern { pattern: Pattern::Triangles, ink: between(k, ACCENT, BG, 0.16), paper: k.c(ACCENT), size: 120.0 };
        k.shape(Rect, [0.0, 0.0, 720.0, 1080.0], fill, 0.0);
        k.tag(820.0, 270.0, 900.0, "STRATEGY REVIEW", 30.0, ACCENT);
        k.head(814.0, 340.0, 1000.0, "Where we play and how we win", 130.0, INK).leading(1.02);
        k.say(820.0, 800.0, 900.0, "Management meeting   ·   March 2026", 34.0, QUIET);
    },
    |k| {
        k.head(110.0, 90.0, 1500.0, "Strengths and risks", 84.0, INK);
        for (i, (t, s)) in [("Strengths", "Fresh goods every day\nStaff who stay for years"), ("Weaknesses", "Slow website\nLittle parking"), ("Chances", "Delivery in the evening\nTwo empty shops nearby"), ("Risks", "Higher rent\nA new rival in June")].into_iter().enumerate() {
            let (x, y) = (110.0 + (i % 2) as f32 * 860.0, 250.0 + (i / 2) as f32 * 380.0);
            let role = [ACCENT, SURFACE, SURFACE, SECOND][i];
            k.block([x, y, 840.0, 360.0], role, 28.0).enters(Entrance::Fade);
            on(k, x + 50.0, y + 40.0, 700.0, t, 58.0, role, true);
            on(k, x + 50.0, y + 140.0, 740.0, s, 38.0, role, false).list(List::Bullets).leading(1.5);
        }
    },
    |k| {
        k.head(110.0, 90.0, 1500.0, "We and the others", 84.0, INK);
        k.chart([110.0, 230.0, 900.0, 760.0], ChartKind::Radar, &["Price", "Quality", "Service", "Range", "Location", "Speed"], &[("We", &[7.0, 9.0, 9.0, 6.0, 7.0, 5.0]), ("Next best", &[9.0, 6.0, 5.0, 8.0, 8.0, 7.0])], 32.0);
        k.head(1130.0, 330.0, 680.0, "We win on service, and lose on speed", 72.0, INK).leading(1.05);
        k.say(1134.0, 640.0, 660.0, "Three hundred customers gave points from one to ten. Speed is the one thing we can change this year.", 36.0, QUIET);
    },
    |k| {
        k.head(110.0, 90.0, 1500.0, "From visitor to regular", 84.0, INK);
        k.chart([110.0, 250.0, 980.0, 720.0], ChartKind::Funnel, &["Walk past", "Come in", "Buy", "Come back"], &[("People", &[10000.0, 4200.0, 2600.0, 1500.0])], 34.0);
        k.block([1170.0, 300.0, 640.0, 600.0], SURFACE, 36.0);
        k.head(1230.0, 360.0, 520.0, "58%", 170.0, ACCENT);
        k.say(1234.0, 590.0, 520.0, "of buyers come back within a month. Every point more is worth ₱90,000 a year.", 38.0, INK);
    },
    |k| {
        k.head(110.0, 90.0, 1500.0, "Three moves", 84.0, INK);
        for (i, (t, s, d)) in [("Faster", "A second counter and payment by phone", "by June"), ("Closer", "Delivery within three kilometres", "by August"), ("Warmer", "A card that knows what you like", "by October")].into_iter().enumerate() {
            let x = 110.0 + i as f32 * 580.0;
            k.label(ShapeKind::Step, [x, 270.0, 600.0, 190.0], [ACCENT, SECOND, INK][i], 0.0, t, 56.0).enters(Entrance::Pan);
            k.say(x + 20.0, 520.0, 480.0, s, 42.0, INK);
            k.say(x + 20.0, 760.0, 480.0, d, 36.0, ACCENT).strong();
        }
    },
    |k| {
        k.head(110.0, 90.0, 1500.0, "How far we are", 84.0, INK);
        k.chart([110.0, 260.0, 1000.0, 660.0], ChartKind::Progress, &["Second counter", "Payment by phone", "Delivery", "Customer card"], &[("Done", &[90.0, 65.0, 30.0, 10.0])], 38.0);
        if let Some(Item { kind: Kind::Chart(c), .. }) = k.items.last_mut() {
            c.unit[1] = "%".into();
        }
        k.block([1220.0, 260.0, 590.0, 660.0], ACCENT, 36.0);
        on(k, 1280.0, 330.0, 470.0, "Next step", 60.0, ACCENT, true);
        on(k, 1280.0, 450.0, 470.0, "Choose the delivery partner\nHire two people\nMeet again on May 4", 38.0, ACCENT, false).list(List::Numbers).leading(1.5);
    },
];

// -------------------------------------------------------------------------------------------------------
// Social media

const OPENING_STORY: Pages = &[|k| {
    k.back = print(k, Pattern::Confetti, SECOND, ACCENT, 130.0);
    flat(k, Seal, [120.0, 330.0, 840.0, 840.0], BG).shade(60.0, 20.0, 0.3);
    k.ring(Ellipse, [220.0, 430.0, 640.0, 640.0], 6.0, ACCENT, 0.0);
    icon(k, 460.0, 500.0, 160.0, "Store", ACCENT);
    k.head(250.0, 690.0, 580.0, "We are\nopen!", 150.0, INK).mid().leading(0.98);
    k.label(Banner, [60.0, 1230.0, 960.0, 180.0], INK, 0.0, "", 40.0);
    on(k, 230.0, 1268.0, 620.0, "Saturday, 9 am", 68.0, INK, true).mid();
    k.block([100.0, 1470.0, 880.0, 320.0], ACCENT, 40.0);
    on(k, 120.0, 1500.0, 840.0, "The first 50 guests get a free bag", 46.0, ACCENT, false).mid().strong();
    on(k, 120.0, 1700.0, 840.0, "Main Street 12", 40.0, ACCENT, false).mid();
}];

const COMIC_SALE: Pages = &[|k| {
    k.back = print(k, Pattern::Dots, ACCENT, SECOND, 44.0);
    shout(k, [50.0, 120.0, 980.0, 700.0], "KA-BOOM!", 150.0, BG);
    k.block([140.0, 800.0, 800.0, 170.0], INK, 0.0).turned(-3.0);
    on(k, 150.0, 822.0, 780.0, "Prices cut in half", 78.0, INK, true).mid().turned(-3.0);
}];

const WEEK_POST: Pages = &[|k| {
    k.block([0.0, 0.0, 1080.0, 330.0], ACCENT, 0.0);
    on(k, 80.0, 80.0, 920.0, "This week", 130.0, ACCENT, true);
    for (i, (d, n, t, s)) in [("MON", "14", "Pasta evening", "All you can eat from 6 pm"), ("WED", "16", "Live piano", "Free entry, 8 pm"), ("FRI", "18", "Fish market", "Fresh from the boat"), ("SUN", "20", "Family brunch", "Kids eat free until noon")].into_iter().enumerate() {
        let y = 370.0 + i as f32 * 232.0;
        k.block([70.0, y, 190.0, 200.0], if i % 2 == 0 { SECOND } else { SURFACE }, 36.0);
        let role = if i % 2 == 0 { SECOND } else { SURFACE };
        on(k, 70.0, y + 28.0, 190.0, d, 32.0, role, false).mid().strong();
        on(k, 70.0, y + 72.0, 190.0, n, 92.0, role, true).mid();
        k.head(310.0, y + 38.0, 700.0, t, 60.0, INK);
        k.say(312.0, y + 118.0, 700.0, s, 38.0, QUIET);
    }
}];

const BEFORE_AFTER: Pages = &[|k| {
    k.art([0.0, 0.0, 536.0, 1080.0], Art::Contours, Rect, 0.0);
    k.art([544.0, 0.0, 536.0, 1080.0], Art::House, Rect, 0.0);
    k.label(Pill, [118.0, 70.0, 300.0, 84.0], BG, 0.0, "Before", 42.0);
    k.label(Pill, [662.0, 70.0, 300.0, 84.0], ACCENT, 0.0, "After", 42.0);
    k.label(Ellipse, [450.0, 450.0, 180.0, 180.0], BG, 0.0, "", 40.0).shade(40.0, 10.0, 0.3);
    flat(k, ShapeKind::ArrowRight, [492.0, 500.0, 96.0, 80.0], ACCENT);
    k.block([0.0, 880.0, 1080.0, 200.0], INK, 0.0);
    on(k, 60.0, 910.0, 960.0, "From an empty lot to a home", 60.0, INK, true).mid();
    on(k, 60.0, 996.0, 960.0, "in seven months", 36.0, INK, false).mid();
}];

const POLL_STORY: Pages = &[|k| {
    k.back = Fill::Gradient { from: k.c(ACCENT), to: k.c(SECOND), angle: 90.0, radial: false };
    on(k, 90.0, 260.0, 900.0, "Which one should we bake next?", 110.0, ACCENT, true).mid().leading(1.05);
    for (i, (art, t, share)) in [(Art::Cake, "Berry cake", 0.62), (Art::Gifts, "A surprise", 0.38)].into_iter().enumerate() {
        let y = 760.0 + i as f32 * 440.0;
        k.block([90.0, y, 900.0, 390.0], BG, 56.0).shade(40.0, 14.0, 0.2);
        k.art([130.0, y + 40.0, 310.0, 310.0], art, Rect, 40.0);
        k.head(490.0, y + 70.0, 460.0, t, 58.0, INK);
        k.block([490.0, y + 200.0, 440.0, 44.0], SURFACE, 22.0);
        k.block([490.0, y + 200.0, 440.0 * share, 44.0], if i == 0 { ACCENT } else { SECOND }, 22.0);
        k.say(490.0, y + 266.0, 440.0, &format!("{:.0}%", share * 100.0), 44.0, INK).strong();
    }
}];

const FLOWER_POST: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SURFACE));
    for (x, y, d, role, a) in [(-90.0, -80.0, 400.0, ACCENT, 10.0), (270.0, -140.0, 300.0, SECOND, 30.0), (800.0, -90.0, 380.0, ACCENT, 0.0), (-110.0, 740.0, 360.0, SECOND, 20.0), (190.0, 900.0, 290.0, ACCENT, 5.0), (600.0, 930.0, 260.0, SECOND, 40.0), (790.0, 740.0, 420.0, ACCENT, 15.0)] {
        flat(k, Flower, [x, y, d, d], role).turned(a);
        let m = d * 0.24;
        flat(k, Ellipse, [x + (d - m) / 2.0, y + (d - m) / 2.0, m, m], BG);
    }
    k.head(120.0, 370.0, 840.0, "For the best mom", 124.0, INK).mid().leading(1.02);
    k.say(170.0, 660.0, 740.0, "Bouquets from ₱350, only this Sunday", 38.0, INK).mid();
}];

// -------------------------------------------------------------------------------------------------------
// Print

const YARD_SALE: Pages = &[|k| {
    let fill = print(k, Pattern::Stripes, BG, ACCENT, 190.0);
    k.shape(Rect, [0.0, 0.0, 1754.0, 620.0], fill, 0.0);
    // The awning of a shop.
    for i in 0..7 {
        flat(k, HalfCircle, [i as f32 * 250.6, 620.0, 250.6, 125.0], if i % 2 == 0 { ACCENT } else { SECOND }).turned(180.0);
    }
    k.label(Pill, [477.0, 220.0, 800.0, 170.0], BG, 0.0, "Sunday 9 – 3", 86.0);
    k.head(80.0, 860.0, 1594.0, "Garage\nsale", 420.0, INK).mid().leading(0.9);
    for (i, (ic, t)) in [("Book", "Books"), ("Music", "Records"), ("Home", "Furniture"), ("Gift", "Toys")].into_iter().enumerate() {
        let x = 150.0 + i as f32 * 380.0;
        flat(k, Ellipse, [x + 30.0, 1720.0, 250.0, 250.0], SURFACE);
        icon(k, x + 95.0, 1785.0, 120.0, ic, ACCENT);
        k.head(x, 1995.0, 310.0, t, 56.0, INK).mid();
    }
    k.block([0.0, 2200.0, 1754.0, 280.0], INK, 0.0);
    on(k, 80.0, 2275.0, 1594.0, "Garden Street 8, follow the balloons", 74.0, INK, true).mid();
}];

const SPRING_POSTER: Pages = &[|k| {
    k.back = Fill::Gradient { from: k.c(SURFACE), to: k.c(BG), angle: 90.0, radial: false };
    flat(k, Sun, [1130.0, 130.0, 460.0, 460.0], SECOND);
    flat(k, Cloud, [120.0, 260.0, 640.0, 330.0], BG);
    k.head(120.0, 760.0, 1514.0, "Spring\nmarket", 390.0, INK).leading(0.92);
    k.say(136.0, 1530.0, 1400.0, "Plants, honey, bread and music", 76.0, QUIET);
    k.say(136.0, 1650.0, 1400.0, "April 12 and 13, from 8 in the morning", 60.0, ACCENT).strong();
    for (i, (x, h, d)) in [(60.0, 420.0, 330.0), (360.0, 560.0, 270.0), (640.0, 380.0, 360.0), (980.0, 520.0, 300.0), (1290.0, 440.0, 380.0)].into_iter().enumerate() {
        let (top, role) = (2480.0 - h, if i % 2 == 0 { ACCENT } else { SECOND });
        k.line([x + d / 2.0, top + d / 2.0], [x + d / 2.0, 2480.0], 18.0, INK);
        flat(k, Flower, [x, top, d, d], role).turned(i as f32 * 17.0);
        let m = d * 0.26;
        flat(k, Ellipse, [x + (d - m) / 2.0, top + (d - m) / 2.0, m, m], BG);
    }
}];

const SAFETY: Pages = &[|k| {
    let fill = Fill::Pattern { pattern: Pattern::Stripes, ink: [24, 22, 20], paper: [255, 200, 20], size: 110.0 };
    k.shape(Rect, [0.0, 0.0, 1240.0, 150.0], fill.clone(), 0.0);
    k.shape(Rect, [0.0, 1604.0, 1240.0, 150.0], fill, 0.0);
    k.shape(Triangle, [370.0, 230.0, 500.0, 440.0], Fill::Solid([255, 200, 20]), 0.0);
    k.shape(Rect, [597.0, 390.0, 46.0, 140.0], Fill::Solid([24, 22, 20]), 23.0);
    k.shape(Ellipse, [594.0, 560.0, 52.0, 52.0], Fill::Solid([24, 22, 20]), 0.0);
    k.head(70.0, 720.0, 1100.0, "Wet floor", 210.0, INK).mid();
    k.say(120.0, 1000.0, 1000.0, "Please walk slowly and hold on to the rail.", 58.0, INK).mid();
    for (i, (ic, t)) in [("Warning", "Slippery"), ("Person", "One at a time"), ("Phone", "Help: 100")].into_iter().enumerate() {
        let x = 90.0 + i as f32 * 360.0;
        k.block([x, 1240.0, 340.0, 280.0], SURFACE, 30.0);
        icon(k, x + 120.0, 1275.0, 100.0, ic, INK);
        k.say(x, 1415.0, 340.0, t, 40.0, INK).mid().strong();
    }
}];

const HOURS_SIGN: Pages = &[|k| {
    k.back = Fill::Solid(k.c(INK));
    k.ring(Rect, [50.0, 50.0, 1140.0, 1654.0], 6.0, SECOND, 50.0);
    icon(k, 545.0, 130.0, 150.0, "Clock", SECOND);
    on(k, 100.0, 310.0, 1040.0, "We are open", 140.0, INK, true).mid();
    for (i, (d, h)) in [("Monday – Friday", "8 am – 8 pm"), ("Saturday", "8 am – 9 pm"), ("Sunday", "9 am – 6 pm"), ("Holidays", "Closed")].into_iter().enumerate() {
        let y = 600.0 + i as f32 * 170.0;
        on(k, 150.0, y, 540.0, d, 56.0, INK, false);
        let c = k.c(SECOND);
        k.words(640.0, y, 450.0, h, 56.0, c, false).right().strong();
        k.line([150.0, y + 116.0], [1090.0, y + 116.0], 3.0, QUIET).faded(0.5);
    }
    k.label(Pill, [270.0, 1370.0, 700.0, 150.0], SECOND, 0.0, "Order any time online", 48.0);
    on(k, 100.0, 1560.0, 1040.0, "www.example.com", 40.0, INK, false).mid();
}];

const RAFFLE: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SURFACE));
    flat(k, Ticket, [60.0, 60.0, 1980.0, 780.0], ACCENT);
    let fill = Fill::Pattern { pattern: Pattern::Dots, ink: between(k, ACCENT, BG, 0.22), paper: k.c(ACCENT), size: 40.0 };
    k.shape(Rect, [1500.0, 120.0, 420.0, 660.0], fill, 20.0);
    k.line([1440.0, 110.0], [1440.0, 790.0], 5.0, BG);
    if let Some(Item { kind: Kind::Line(l), .. }) = k.items.last_mut() {
        l.stroke.dash = Dash::Dashed;
    }
    on(k, 240.0, 150.0, 1140.0, "Raffle ticket", 170.0, ACCENT, true);
    on(k, 248.0, 390.0, 1100.0, "First prize: a weekend by the sea", 58.0, ACCENT, false);
    on(k, 248.0, 560.0, 1100.0, "Name  ________________________", 44.0, ACCENT, false);
    on(k, 248.0, 660.0, 1100.0, "Phone ________________________", 44.0, ACCENT, false);
    k.label(Seal, [1550.0, 170.0, 320.0, 320.0], SECOND, 0.0, "₱50", 88.0);
    on(k, 1500.0, 560.0, 420.0, "No. {Number}", 58.0, ACCENT, true).mid();
}];

const HOT_DEAL: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SECOND));
    flat(k, Shout, [326.0, 20.0, 560.0, 560.0], ACCENT);
    on(k, 40.0, 50.0, 330.0, "Hot\ndeal", 112.0, SECOND, true).leading(0.95);
    on(k, 44.0, 330.0, 300.0, "{Name}", 44.0, SECOND, false).strong();
    on(k, 44.0, 500.0, 300.0, "Until Sunday", 32.0, SECOND, false);
    on(k, 420.0, 232.0, 400.0, "{Price}", 104.0, ACCENT, true).mid().turned(-6.0).within(140.0);
}];

// -------------------------------------------------------------------------------------------------------
// Cards

const BOARDING: Pages = &[|k| {
    k.block([0.0, 0.0, 2100.0, 170.0], ACCENT, 0.0);
    on(k, 80.0, 44.0, 1000.0, "BOARDING PASS", 60.0, ACCENT, true).spacing(120.0);
    on(k, 1560.0, 52.0, 460.0, "Party of the year", 44.0, ACCENT, false).right();
    for (x, small, big) in [(80.0, "FROM", "WORK"), (820.0, "TO", "BEACH")] {
        k.tag(x, 250.0, 500.0, small, 30.0, QUIET);
        k.head(x - 6.0, 300.0, 620.0, big, 140.0, INK);
    }
    k.link([600.0, 385.0], [770.0, 385.0], 8.0, ACCENT, Way::Straight, Tip::Arrow);
    for (x, a, b) in [(80.0, "PASSENGER", "You + 1"), (500.0, "DATE", "June 21"), (850.0, "GATE", "Beach bar"), (1230.0, "TIME", "5 pm")] {
        k.tag(x, 600.0, 350.0, a, 26.0, QUIET);
        k.head(x, 640.0, 370.0, b, 56.0, INK);
    }
    k.line([1480.0, 200.0], [1480.0, 870.0], 5.0, QUIET);
    if let Some(Item { kind: Kind::Line(l), .. }) = k.items.last_mut() {
        l.stroke.dash = Dash::Dashed;
    }
    k.code(1600.0, 250.0, 380.0, "https://www.example.com/party", INK, true);
    k.say(1540.0, 680.0, 500.0, "Scan to say yes", 40.0, INK).mid().strong();
    let fill = print(k, Pattern::Waves, SECOND, BG, 60.0);
    k.shape(Rect, [0.0, 800.0, 1400.0, 100.0], fill, 0.0);
}];

const POLKA_CARD: Pages = &[|k| {
    k.back = print(k, Pattern::Dots, BG, ACCENT, 110.0);
    k.block([250.0, 200.0, 1300.0, 800.0], BG, 60.0).shade(50.0, 20.0, 0.25);
    k.ring(Rect, [285.0, 235.0, 1230.0, 730.0], 5.0, SECOND, 40.0);
    k.head(330.0, 400.0, 1140.0, "Just because", 150.0, INK).mid();
    k.say(420.0, 640.0, 960.0, "you are you, and that is enough reason for a card.", 50.0, QUIET).mid();
    flat(k, ShapeKind::Heart, [820.0, 125.0, 160.0, 148.0], SECOND);
}];

const SHAPE_CARD: Pages = &[
    |k| {
        let (a, b) = (print(k, Pattern::Stripes, INK, SECOND, 26.0), print(k, Pattern::Dots, INK, SURFACE, 26.0));
        k.shape(ShapeKind::Quarter, [750.0, 0.0, 300.0, 300.0], a, 0.0);
        k.shape(Rect, [750.0, 300.0, 300.0, 300.0], b, 0.0);
        flat(k, Ellipse, [800.0, 350.0, 200.0, 200.0], ACCENT);
        k.head(70.0, 190.0, 660.0, "Mira Santos", 90.0, INK);
        k.say(74.0, 320.0, 600.0, "Illustration and murals", 34.0, QUIET);
        k.say(74.0, 480.0, 600.0, "hello@example.com", 30.0, ACCENT).strong();
    },
    |k| {
        k.back = print(k, Pattern::Confetti, INK, ACCENT, 90.0);
        k.label(Pill, [225.0, 215.0, 600.0, 170.0], BG, 0.0, "Say hello!", 78.0);
    },
];

const HOLIDAY_CARD: Pages = &[|k| {
    k.back = Fill::Pattern { pattern: Pattern::Dots, ink: between(k, BG, INK, 0.2), paper: k.c(BG), size: 90.0 };
    flat(k, Ellipse, [-200.0, 960.0, 2200.0, 700.0], INK);
    for (i, (y, w)) in [(690.0, 560.0), (500.0, 450.0), (330.0, 330.0)].into_iter().enumerate() {
        flat(k, Triangle, [1300.0 - w / 2.0, y, w, 330.0], if i == 1 { SURFACE } else { ACCENT });
    }
    flat(k, Rect, [1260.0, 1010.0, 80.0, 90.0], QUIET);
    flat(k, Star5, [1230.0, 230.0, 140.0, 134.0], SECOND);
    for (x, y) in [(1230.0, 560.0), (1370.0, 640.0), (1160.0, 800.0), (1320.0, 860.0), (1450.0, 930.0)] {
        flat(k, Ellipse, [x, y, 44.0, 44.0], SECOND);
    }
    k.head(100.0, 260.0, 900.0, "Warm days,\ncold nights", 140.0, INK).leading(1.02);
    k.say(108.0, 610.0, 760.0, "Happy holidays from all of us", 50.0, INK);
}];

// -------------------------------------------------------------------------------------------------------
// Documents

const MINUTES: Pages = &[|k| {
    k.block([0.0, 0.0, 26.0, 1754.0], ACCENT, 0.0);
    k.head(110.0, 90.0, 800.0, "Meeting notes", 92.0, INK);
    for (i, (a, b)) in [("Date", "March 4, 2026"), ("Place", "Room 2"), ("Leads", "Name"), ("Writes", "Name")].into_iter().enumerate() {
        let x = 110.0 + i as f32 * 265.0;
        k.tag(x, 240.0, 250.0, &a.to_uppercase(), 20.0, ACCENT);
        k.say(x, 272.0, 250.0, b, 28.0, INK).strong();
    }
    k.line([110.0, 350.0], [1160.0, 350.0], 2.0, QUIET);
    k.head(110.0, 390.0, 1000.0, "What we talked about", 42.0, INK);
    k.say(110.0, 460.0, 1050.0, "Results of February and what they mean\nThe new counter at the entrance\nHolidays in summer", 30.0, INK).list(List::Bullets).leading(1.6);
    k.head(110.0, 680.0, 1000.0, "What we decided", 42.0, INK);
    k.block([110.0, 750.0, 1050.0, 190.0], SURFACE, 20.0);
    k.say(150.0, 784.0, 970.0, "The counter is built in May. The offer of the second company is accepted.", 32.0, INK).leading(1.5);
    k.head(110.0, 1000.0, 1000.0, "Who does what", 42.0, INK);
    k.table([110.0, 1070.0, 1050.0, 380.0], &[&["Task", "Who", "Until"], &["Sign the offer", "Ana", "March 8"], &["Tell the staff", "Ben", "March 11"], &["Move the shelves", "Cora", "May 2"], &["", "", ""]], 28.0);
    k.say(110.0, 1600.0, 1050.0, "Next meeting: April 1 at 9 am", 32.0, ACCENT).strong();
}];

const ONE_PAGER: Pages = &[|k| {
    k.block([0.0, 0.0, 1754.0, 190.0], INK, 0.0);
    on(k, 80.0, 50.0, 1100.0, "Project on one page", 72.0, INK, true);
    k.label(Pill, [1390.0, 60.0, 290.0, 74.0], SECOND, 0.0, "On track", 36.0);
    k.tag(80.0, 240.0, 500.0, "GOAL", 24.0, ACCENT);
    k.say(80.0, 280.0, 740.0, "Open the second store before the summer, with a team that knows every shelf.", 36.0, INK);
    k.tag(80.0, 490.0, 500.0, "PROGRESS", 24.0, ACCENT);
    k.chart([80.0, 530.0, 740.0, 330.0], ChartKind::Progress, &["Building", "Staff", "Goods"], &[("Done", &[80.0, 55.0, 25.0])], 28.0);
    k.tag(80.0, 920.0, 500.0, "RISKS", 24.0, ACCENT);
    k.say(80.0, 960.0, 740.0, "The lift comes two weeks late\nTwo positions are still open", 32.0, INK).list(List::Bullets).leading(1.5);
    k.tag(920.0, 240.0, 500.0, "PLAN", 24.0, ACCENT);
    k.block([920.0, 285.0, 754.0, 460.0], SURFACE, 28.0);
    for m in 0..4 {
        let x = 1090.0 + m as f32 * 143.0;
        k.say(x, 305.0, 143.0, ["Mar", "Apr", "May", "Jun"][m], 24.0, QUIET);
        k.line([x, 345.0], [x, 720.0], 2.0, QUIET).faded(0.4);
    }
    for (i, (t, from, long, role)) in [("Rebuild", 0.0, 1.6, ACCENT), ("Hire", 0.6, 1.6, SECOND), ("Train", 2.0, 1.0, ACCENT), ("Open", 3.2, 0.6, INK)].into_iter().enumerate() {
        let y = 362.0 + i as f32 * 90.0;
        k.say(950.0, y + 10.0, 140.0, t, 28.0, INK).strong();
        k.block([1090.0 + from * 143.0, y, long * 143.0, 58.0], role, 29.0);
    }
    for (i, (n, t)) in [("₱3.1M", "of ₱4M spent"), ("14", "of 22 people"), ("98", "days left")].into_iter().enumerate() {
        let x = 920.0 + i as f32 * 258.0;
        k.block([x, 790.0, 238.0, 230.0], if i == 0 { ACCENT } else { SURFACE }, 28.0);
        on(k, x + 10.0, 835.0, 218.0, n, 62.0, if i == 0 { ACCENT } else { SURFACE }, true).mid();
        on(k, x + 10.0, 930.0, 218.0, t, 26.0, if i == 0 { ACCENT } else { SURFACE }, false).mid();
    }
    k.say(920.0, 1080.0, 754.0, "Questions: name@example.com", 28.0, QUIET);
}];

const FLOW_SHEET: Pages = &[|k| {
    k.head(80.0, 60.0, 1300.0, "How we handle a return", 72.0, INK);
    k.line([80.0, 180.0], [1674.0, 180.0], 4.0, ACCENT);
    for (a, b, way) in [([877.0, 340.0], [877.0, 410.0], Way::Straight), ([697.0, 530.0], [360.0, 760.0], Way::Corner), ([1057.0, 530.0], [1394.0, 760.0], Way::Corner), ([360.0, 890.0], [360.0, 980.0], Way::Straight), ([1394.0, 890.0], [1394.0, 980.0], Way::Straight), ([560.0, 1045.0], [690.0, 1045.0], Way::Straight), ([1194.0, 1045.0], [1064.0, 1045.0], Way::Straight)] {
        k.link(a, b, 5.0, QUIET, way, Tip::Arrow);
    }
    k.label(Pill, [677.0, 230.0, 400.0, 110.0], INK, 0.0, "Customer brings it back", 30.0);
    k.label(Diamond, [697.0, 410.0, 360.0, 240.0], ACCENT, 0.0, "Receipt?", 38.0);
    k.say(480.0, 478.0, 200.0, "Yes", 34.0, INK).right().strong();
    k.say(1074.0, 478.0, 200.0, "No", 34.0, INK).strong();
    for (x, y, t, role) in [(160.0, 760.0, "Check the goods", SURFACE), (1194.0, 760.0, "Ask the manager", SURFACE), (160.0, 980.0, "Money back", SURFACE), (1194.0, 980.0, "Give a voucher", SURFACE), (690.0, 980.0, "File the form", SECOND)] {
        k.label(Rect, [x, y, if x == 690.0 { 374.0 } else { 400.0 }, 130.0], role, 24.0, t, 36.0);
    }
}];

const HABITS: Pages = &[|k| {
    k.block([0.0, 0.0, 1240.0, 330.0], ACCENT, 0.0);
    flat(k, Bookmark, [1030.0, 0.0, 120.0, 210.0], SECOND);
    on(k, 80.0, 80.0, 900.0, "Habit tracker", 110.0, ACCENT, true);
    on(k, 84.0, 230.0, 900.0, "Month: ______________", 34.0, ACCENT, false);
    for d in 0..31 {
        k.say(370.0 + d as f32 * 25.6, 380.0, 25.6, &(d + 1).to_string(), 14.0, QUIET).mid();
    }
    for (i, t) in ["Drink water", "Walk", "Read", "Stretch", "No sugar", "Sleep by 11", "Call a friend", "Tidy up", "", ""].into_iter().enumerate() {
        let y = 420.0 + i as f32 * 92.0;
        k.say(80.0, y + 14.0, 280.0, if t.is_empty() { "…" } else { t }, 30.0, INK).strong();
        // One picture of 31 boxes keeps the page light.
        let fill = Fill::Pattern { pattern: Pattern::Grid, ink: between(k, SURFACE, INK, 0.35), paper: k.c(if i % 2 == 0 { SURFACE } else { BG }), size: 25.6 };
        k.shape(Rect, [370.0, y, 793.6, 76.8], fill, 0.0);
    }
    k.head(80.0, 1390.0, 600.0, "Notes", 44.0, INK);
    for l in 0..4 {
        k.line([80.0, 1510.0 + l as f32 * 62.0], [1163.0, 1510.0 + l as f32 * 62.0], 2.0, QUIET).faded(0.5);
    }
    stars(k, 880.0, 1396.0, 44.0, SECOND);
}];

/// Every design of this file.
pub(super) fn templates() -> Vec<Template> {
    let t = |name, group, words, look, size, pages| Template { name, group, words, source: Source::Pages(look, size, pages) };
    let (deck, social, print, cards, papers) = ("Presentations", "Social media", "Print", "Cards", "Documents");
    vec![
        t("Blueprint", deck, "engineering construction plan project technical architecture", BLUEPRINT, 0, BLUEPRINT_PAGES),
        t("Comic story", deck, "cartoon fun pop art superhero", COMIC, 0, COMIC_PAGES),
        t("Travel scrapbook", deck, "photos diary holiday album", POSTCARD, 0, SCRAP_PAGES),
        t("Playful workshop", deck, "memphis geometric creative training", MEMPHIS, 0, MEMPHIS_PAGES),
        t("Quiz night", deck, "game questions trivia school party", QUIZ, 0, QUIZ_PAGES),
        t("Strategy review", deck, "business swot funnel plan management", 6, 0, STRATEGY_PAGES),
        t("Grand opening story", social, "shop store new confetti", COMIC, 8, OPENING_STORY),
        t("Comic sale", social, "discount offer pop art post", COMIC, 6, COMIC_SALE),
        t("Events this week", social, "calendar restaurant program post", POSTCARD, 7, WEEK_POST),
        t("Before and after", social, "compare renovation post", 6, 6, BEFORE_AFTER),
        t("Poll story", social, "vote question choice", 7, 8, POLL_STORY),
        t("Mother's day", social, "flowers spring love post", 7, 6, FLOWER_POST),
        t("Garage sale", print, "yard flea market poster", COMIC, 5, YARD_SALE),
        t("Spring market", print, "flowers garden poster event", 4, 5, SPRING_POSTER),
        t("Safety notice", print, "warning wet floor sign caution", 5, 2, SAFETY),
        t("Opening hours", print, "open closed sign store door", 3, 2, HOURS_SIGN),
        t("Raffle ticket", print, "lottery number event list bulk", POSTCARD, 16, RAFFLE),
        t("Hot deal label", print, "price tag shelf retail list bulk", COMIC, 17, HOT_DEAL),
        t("Boarding pass", cards, "invitation travel ticket party summer", POSTCARD, 16, BOARDING),
        t("Polka dot card", cards, "greeting friend love", 7, 15, POLKA_CARD),
        t("Playful business card", cards, "contact creative geometric", MEMPHIS, 11, SHAPE_CARD),
        t("Holiday card", cards, "christmas winter tree snow greeting", HOLIDAY, 15, HOLIDAY_CARD),
        t("Meeting notes", papers, "minutes protocol tasks", 6, 2, MINUTES),
        t("Project on a page", papers, "status report plan gantt", 16, 3, ONE_PAGER),
        t("Flow chart", papers, "process steps decision diagram", 0, 3, FLOW_SHEET),
        t("Habit tracker", papers, "month routine goals health", CLASSROOM, 2, HABITS),
    ]
}

const CLASSROOM: usize = 23;
