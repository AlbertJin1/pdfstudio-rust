//! Designs with painted pictures, each with a layout of its own.

use super::art::Art;
use super::chart::ChartKind;
use super::parts::{dial, sector};
use super::shape::Seg;
use super::templates::*;
use super::text::List;
use super::*;
use ShapeKind::{Arch, Blob, Burst, Ellipse, HalfCircle, Leaf, Quarter, Rect, Ring, Star4, Star5};

pub(super) type Pages = &'static [fn(&mut Kit)];

const AURORA: usize = 14;
const MAISON: usize = 15;
const ATLAS: usize = 16;
const SOLSTICE: usize = 17;
const NOIR: usize = 18;
const BOTANICA: usize = 19;
const NEON: usize = 20;
const STUDIO: usize = 21;
const FIESTA: usize = 22;
const CLASSROOM: usize = 23;
const ROSE: usize = 24;
const REGENT: usize = 25;

/// Icon in a colour of the look.
pub(super) fn icon(k: &mut Kit, x: f32, y: f32, size: f32, name: &str, role: usize) {
    let c = k.c(role);
    k.icon(x, y, size, name, c);
}

/// A shape in one colour of the look.
pub(super) fn flat<'a>(k: &'a mut Kit, kind: ShapeKind, b: [f32; 4], role: usize) -> &'a mut Item {
    let fill = Fill::Solid(k.c(role));
    k.shape(kind, b, fill, 0.0)
}

/// Text on a coloured surface.
pub(super) fn on<'a>(k: &'a mut Kit, x: f32, y: f32, w: f32, text: &str, size: f32, surface: usize, heading: bool) -> &'a mut Item {
    let c = k.on(surface);
    k.words(x, y, w, text, size, c, heading)
}

pub(super) fn stars(k: &mut Kit, x: f32, y: f32, size: f32, role: usize) {
    for n in 0..5 {
        flat(k, Star5, [x + n as f32 * size * 1.16, y, size, size * 0.96], role);
    }
}

// -------------------------------------------------------------------------------------------------------
// Aurora: a keynote on dark glass

fn aurora_foot(k: &mut Kit, page: &str) {
    k.tag(120.0, 992.0, 700.0, "AURORA KEYNOTE", 20.0, QUIET);
    k.say(1500.0, 990.0, 300.0, page, 22.0, QUIET).right();
}

const AURORA_PAGES: Pages = &[
    |k| {
        k.backdrop(Art::Aurora, 1.0);
        k.glass([120.0, 110.0, 330.0, 64.0], 32.0);
        flat(k, Ellipse, [146.0, 134.0, 16.0, 16.0], SECOND);
        k.tag(178.0, 126.0, 270.0, "KEYNOTE 2026", 22.0, INK);
        k.head(114.0, 330.0, 1500.0, "The shape of\nwhat comes next", 176.0, INK).leading(1.0).enters(Entrance::Rise);
        k.say(120.0, 730.0, 1100.0, "A short line that tells the room why this hour is worth it.", 38.0, INK).faded(0.85);
        k.line([120.0, 930.0], [1800.0, 930.0], 2.0, INK).faded(0.3);
        for (i, (a, b)) in [("Speaker", "First Last"), ("Date", "October 14, 2026"), ("Place", "Main stage")].into_iter().enumerate() {
            let x = 120.0 + i as f32 * 480.0;
            k.say(x, 956.0, 200.0, a, 24.0, INK).faded(0.6);
            k.say(x + 110.0, 955.0, 360.0, b, 26.0, INK).strong();
        }
    },
    |k| {
        k.head(120.0, 130.0, 620.0, "Today", 150.0, INK);
        k.say(120.0, 330.0, 500.0, "Four ideas, forty minutes, and time for your questions.", 34.0, QUIET);
        k.art([120.0, 560.0, 520.0, 380.0], Art::Rings, Rect, 40.0);
        for (i, (t, s)) in [("Why now", "What changed in the last year"), ("The idea", "One product instead of five"), ("The proof", "What our first customers say"), ("The road", "Dates you can plan with")].into_iter().enumerate() {
            let y = 130.0 + i as f32 * 210.0;
            k.block([800.0, y, 1000.0, 180.0], SURFACE, 36.0).enters(Entrance::Pan);
            k.head(850.0, y + 44.0, 150.0, &format!("0{}", i + 1), 72.0, if i % 2 == 0 { ACCENT } else { SECOND });
            k.head(1020.0, y + 40.0, 700.0, t, 46.0, INK);
            k.say(1020.0, y + 102.0, 700.0, s, 28.0, QUIET);
        }
    },
    |k| {
        k.backdrop(Art::Silk, 0.8);
        k.tag(210.0, 250.0, 1500.0, "WHY NOW", 28.0, SECOND).mid();
        k.head(210.0, 330.0, 1500.0, "People do not want more tools. They want their afternoon back.", 118.0, INK).mid().leading(1.08).enters(Entrance::Fade);
    },
    |k| {
        k.head(120.0, 120.0, 1300.0, "Three things we got right", 84.0, INK);
        for (i, (ic, t, s)) in [("Lightning", "Fast", "Opens before you have let go of the mouse button."), ("Shield", "Private", "Everything stays on your own computer."), ("Magic", "Simple", "One page of instructions, and you will not need it.")].into_iter().enumerate() {
            let x = 120.0 + i as f32 * 573.0;
            if i == 0 {
                k.grad([x, 320.0, 533.0, 600.0], ACCENT, SECOND, 60.0, 44.0).enters(Entrance::Rise);
            } else {
                k.block([x, 320.0, 533.0, 600.0], SURFACE, 44.0).enters(Entrance::Rise);
            }
            icon(k, x + 52.0, 376.0, 96.0, ic, if i == 0 { INK } else { SECOND });
            k.head(x + 52.0, 640.0, 430.0, t, 60.0, INK);
            k.say(x + 52.0, 730.0, 430.0, s, 32.0, if i == 0 { INK } else { QUIET });
        }
        aurora_foot(k, "4");
    },
    |k| {
        k.backdrop(Art::Aurora, 0.35);
        let c = k.c(ACCENT);
        k.head(96.0, 210.0, 1100.0, "10×", 560.0, INK).leading(0.95).effect(Effect::Echo(c)).enters(Entrance::Pop);
        k.head(1130.0, 380.0, 670.0, "faster than the way we did it before", 72.0, INK);
        k.say(1130.0, 650.0, 620.0, "Measured with 40 teams over three months, from the first click to the finished file.", 32.0, QUIET);
        aurora_foot(k, "5");
    },
    |k| {
        k.head(120.0, 120.0, 900.0, "Growing every month", 84.0, INK);
        k.block([120.0, 290.0, 1180.0, 650.0], SURFACE, 40.0);
        k.chart([160.0, 330.0, 1100.0, 570.0], ChartKind::Area, &["Jan", "Feb", "Mar", "Apr", "May", "Jun"], &[("Active teams", &[120.0, 180.0, 260.0, 410.0, 620.0, 940.0])], 26.0);
        for (i, (n, t)) in [("940", "active teams"), ("96%", "stay after a year"), ("4.9", "average rating")].into_iter().enumerate() {
            let y = 290.0 + i as f32 * 223.0;
            k.block([1340.0, y, 460.0, 204.0], SURFACE, 36.0);
            k.head(1384.0, y + 30.0, 380.0, n, 84.0, if i == 0 { SECOND } else { INK });
            k.say(1388.0, y + 134.0, 380.0, t, 28.0, QUIET);
        }
    },
    |k| {
        k.head(120.0, 120.0, 1300.0, "The road ahead", 84.0, INK);
        k.grad([120.0, 520.0, 1680.0, 8.0], ACCENT, SECOND, 0.0, 4.0);
        for (i, (d, t, s)) in [("October", "Preview", "For everyone in this room"), ("December", "Release", "All languages, all stores"), ("March", "Teams", "Share and work together"), ("June", "Open", "Build your own parts")].into_iter().enumerate() {
            let x = 120.0 + i as f32 * 430.0;
            flat(k, Ellipse, [x, 502.0, 44.0, 44.0], if i == 0 { SECOND } else { ACCENT }).enters(Entrance::Pop);
            k.say(x, 420.0, 390.0, d, 34.0, SECOND).strong();
            k.head(x, 600.0, 390.0, t, 52.0, INK);
            k.say(x, 676.0, 360.0, s, 30.0, QUIET);
        }
        aurora_foot(k, "7");
    },
    |k| {
        k.backdrop(Art::Aurora, 1.0);
        k.head(120.0, 240.0, 1680.0, "Thank you", 240.0, INK).mid().enters(Entrance::Rise);
        k.say(420.0, 540.0, 1080.0, "Try it today, and tell us what is missing.", 40.0, INK).mid();
        k.glass([510.0, 680.0, 900.0, 220.0], 44.0);
        k.shape(Rect, [540.0, 710.0, 160.0, 160.0], Fill::Solid([255; 3]), 20.0);
        let code = k.code(554.0, 724.0, 132.0, "https://www.example.com", INK, false);
        if let Kind::Shape(s) = &mut code.kind {
            s.fill = Fill::Solid([14, 14, 30]);
        }
        k.head(740.0, 734.0, 620.0, "www.example.com", 48.0, INK);
        k.say(740.0, 806.0, 620.0, "hello@example.com", 32.0, INK).faded(0.8);
    },
];

// -------------------------------------------------------------------------------------------------------
// Maison: a quiet luxury brand

fn maison_mark(k: &mut Kit, title: &str, page: &str) {
    k.tag(120.0, 84.0, 700.0, title, 20.0, QUIET).spacing(280.0);
    k.say(1600.0, 82.0, 200.0, page, 24.0, QUIET).right();
    k.line([120.0, 130.0], [1800.0, 130.0], 1.5, SURFACE);
}

const MAISON_PAGES: Pages = &[
    |k| {
        k.art([1000.0, 0.0, 920.0, 1080.0], Art::Bottle, Rect, 0.0).enters(Entrance::Fade);
        k.tag(120.0, 120.0, 760.0, "SINCE 1998", 22.0, ACCENT).spacing(400.0);
        k.head(114.0, 380.0, 860.0, "Maison\nArlette", 170.0, INK).leading(1.0);
        k.line([120.0, 770.0], [300.0, 770.0], 3.0, ACCENT);
        k.say(120.0, 810.0, 640.0, "Brand book, second edition", 34.0, QUIET);
        k.tag(120.0, 960.0, 760.0, "MANILA · CEBU · DAVAO", 20.0, QUIET).spacing(280.0);
    },
    |k| {
        maison_mark(k, "OUR STORY", "2");
        k.ring(Arch, [96.0, 196.0, 588.0, 788.0], 2.0, ACCENT, 0.0);
        k.art([120.0, 220.0, 540.0, 740.0], Art::Silk, Arch, 0.0);
        k.head(800.0, 240.0, 960.0, "We make few things, and we make them slowly.", 86.0, INK).slanted();
        k.say(800.0, 580.0, 440.0, "It began at a kitchen table with a single recipe and a borrowed scale. Twenty years later the recipe has not changed.", 30.0, QUIET).leading(1.5);
        k.say(1300.0, 580.0, 440.0, "Every bottle still passes through the same pair of hands before it leaves the house.", 30.0, QUIET).leading(1.5);
        k.head(800.0, 880.0, 500.0, "Arlette", 60.0, ACCENT).font("Segoe Script");
    },
    |k| {
        maison_mark(k, "WHAT WE BELIEVE", "3");
        for (i, (n, t, s)) in [("I", "Patience", "Good things need their time. We would rather be late than ordinary."), ("II", "Honesty", "We say what is inside, where it comes from and what it costs."), ("III", "Beauty", "Even the box should be too lovely to throw away.")].into_iter().enumerate() {
            let x = 120.0 + i as f32 * 580.0;
            k.head(x, 280.0, 400.0, n, 150.0, ACCENT);
            k.line([x, 500.0], [x + 500.0, 500.0], 1.5, QUIET);
            k.head(x, 540.0, 500.0, t, 64.0, INK);
            k.say(x, 650.0, 470.0, s, 32.0, QUIET).leading(1.5);
        }
    },
    |k| {
        maison_mark(k, "OUR COLORS", "4");
        k.head(120.0, 200.0, 900.0, "Warm, earthy, calm", 90.0, INK);
        for (i, (role, name, note)) in [(BG, "Linen", "Pages and boxes"), (SURFACE, "Sand", "Cards and bands"), (ACCENT, "Cognac", "One accent per page"), (SECOND, "Moss", "Only for contrast"), (INK, "Espresso", "All text")].into_iter().enumerate() {
            let x = 120.0 + i as f32 * 340.0;
            flat(k, Arch, [x, 400.0, 300.0, 400.0], role);
            if i == 0 {
                k.ring(Arch, [x, 400.0, 300.0, 400.0], 2.0, SURFACE, 0.0);
            }
            k.head(x, 830.0, 300.0, name, 40.0, INK);
            k.say(x, 890.0, 300.0, note, 26.0, QUIET);
        }
    },
    |k| {
        maison_mark(k, "THE COLLECTION", "5");
        for (i, (a, n, p, y)) in [(Art::Bottle, "No. 1, for the morning", "₱2,400", 200.0), (Art::Spheres, "No. 2, for the evening", "₱2,900", 270.0), (Art::Podium, "The travel set", "₱3,200", 200.0)].into_iter().enumerate() {
            let x = 120.0 + i as f32 * 580.0;
            k.art([x, y, 520.0, 560.0], a, Arch, 0.0).enters(Entrance::Rise);
            k.head(x, y + 590.0, 400.0, n, 36.0, INK).within(50.0);
            k.head(x + 320.0, y + 590.0, 200.0, p, 34.0, ACCENT).right();
        }
    },
    |k| {
        k.backdrop(Art::Marble, 1.0);
        k.block([420.0, 200.0, 1080.0, 680.0], BG, 0.0).shade(80.0, 24.0, 0.18);
        k.ring(Rect, [444.0, 224.0, 1032.0, 632.0], 1.5, ACCENT, 0.0);
        k.head(540.0, 340.0, 840.0, "“It smells like the house I grew up in.”", 92.0, INK).slanted().mid();
        k.tag(540.0, 720.0, 840.0, "A CUSTOMER, 2025", 22.0, QUIET).mid().spacing(300.0);
    },
    |k| {
        k.back = Fill::Solid(k.c(SECOND));
        k.ring(Ellipse, [810.0, 200.0, 300.0, 300.0], 2.5, ACCENT, 0.0);
        on(k, 810.0, 262.0, 300.0, "M", 150.0, SECOND, true).mid();
        on(k, 360.0, 580.0, 1200.0, "Until soon", 110.0, SECOND, true).mid();
        on(k, 360.0, 750.0, 1200.0, "hello@example.com   ·   www.example.com", 32.0, SECOND, false).mid().faded(0.8);
    },
];

// -------------------------------------------------------------------------------------------------------
// Atlas: a pitch for investors

fn atlas_head(k: &mut Kit, tag: &str, title: &str) {
    k.tag(120.0, 96.0, 900.0, tag, 22.0, ACCENT);
    k.head(120.0, 140.0, 1500.0, title, 76.0, INK);
}

const ATLAS_PAGES: Pages = &[
    |k| {
        k.art([980.0, 60.0, 880.0, 960.0], Art::City, Rect, 48.0).enters(Entrance::Fade);
        k.block([120.0, 110.0, 64.0, 64.0], ACCENT, 18.0);
        icon(k, 136.0, 126.0, 32.0, "Globe", BG);
        k.head(206.0, 118.0, 400.0, "Atlas", 42.0, INK);
        k.head(114.0, 340.0, 840.0, "Groceries for every street", 140.0, INK).leading(1.02);
        k.say(120.0, 800.0, 700.0, "Seed round, autumn 2026", 36.0, QUIET);
        k.block([830.0, 730.0, 460.0, 220.0], BG, 36.0).shade(60.0, 20.0, 0.25).enters(Entrance::Rise);
        k.head(876.0, 756.0, 380.0, "+212%", 90.0, ACCENT);
        k.say(880.0, 866.0, 380.0, "orders since last year", 28.0, QUIET);
    },
    |k| {
        atlas_head(k, "THE PROBLEM", "Buying food takes too long");
        for (i, (n, t, s)) in [("52", "minutes", "is what a weekly shop takes, without the way there"), ("1 in 3", "families", "live more than two kilometers from a real market"), ("18%", "of vegetables", "are thrown away before anybody buys them")].into_iter().enumerate() {
            let y = 320.0 + i as f32 * 215.0;
            k.line([120.0, y], [1800.0, y], 2.0, SURFACE);
            k.head(120.0, y + 38.0, 560.0, n, 130.0, if i == 0 { ACCENT } else { INK });
            k.head(720.0, y + 72.0, 400.0, t, 48.0, INK);
            k.say(1120.0, y + 62.0, 660.0, s, 34.0, QUIET);
        }
    },
    |k| {
        k.block([0.0, 0.0, 860.0, 1080.0], SURFACE, 0.0);
        k.art([130.0, 110.0, 600.0, 860.0], Art::Phone, Rect, 44.0).enters(Entrance::Rise);
        k.tag(980.0, 170.0, 800.0, "OUR ANSWER", 22.0, ACCENT);
        k.head(980.0, 214.0, 820.0, "A market in your pocket", 84.0, INK);
        for (i, (t, s)) in [("Order in one minute", "Your usual basket is already there"), ("Delivered in one hour", "By a neighbour, not a warehouse"), ("Paid at the door", "Cash, card or wallet")].into_iter().enumerate() {
            let y = 500.0 + i as f32 * 150.0;
            k.block([980.0, y, 88.0, 88.0], ACCENT, 28.0);
            icon(k, 1003.0, y + 23.0, 42.0, "Check", BG);
            k.head(1100.0, y + 2.0, 700.0, t, 40.0, INK);
            k.say(1100.0, y + 54.0, 700.0, s, 30.0, QUIET);
        }
    },
    |k| {
        atlas_head(k, "THE MARKET", "Large, and still offline");
        for (r, role) in [(700.0f32, SURFACE), (480.0, SECOND), (270.0, ACCENT)] {
            flat(k, Ellipse, [180.0 + (700.0 - r) / 2.0, 300.0 + 700.0 - r, r, r], role);
        }
        on(k, 330.0, 370.0, 400.0, "₱900 B", 56.0, SURFACE, true).mid();
        on(k, 330.0, 590.0, 400.0, "₱120 B", 52.0, SECOND, true).mid();
        on(k, 330.0, 826.0, 400.0, "₱8 B", 60.0, ACCENT, true).mid();
        for (i, (role, t, s)) in [(QUIET, "All food sold in stores", "Everything people eat at home in a year"), (SECOND, "Cities we can reach", "Twelve cities with more than 300,000 people"), (ACCENT, "Our goal for 2029", "One home in fifteen orders once a week")].into_iter().enumerate() {
            let y = 390.0 + i as f32 * 190.0;
            k.block([1040.0, y + 8.0, 12.0, 110.0], role, 6.0);
            k.head(1090.0, y, 700.0, t, 46.0, INK);
            k.say(1090.0, y + 66.0, 700.0, s, 32.0, QUIET);
        }
    },
    |k| {
        atlas_head(k, "TRACTION", "Growing without discounts");
        k.block([120.0, 300.0, 1120.0, 660.0], SURFACE, 40.0);
        k.say(170.0, 340.0, 600.0, "Orders per month, thousands", 28.0, QUIET);
        k.chart([150.0, 400.0, 1060.0, 530.0], ChartKind::Columns, &["Jan", "Mar", "May", "Jul", "Sep"], &[("Orders", &[8.0, 14.0, 21.0, 34.0, 52.0])], 26.0);
        for (i, (n, t, role)) in [("₱640", "average basket", SURFACE), ("71%", "order again within a month", SURFACE), ("0.9%", "of orders are late", ACCENT)].into_iter().enumerate() {
            let y = 300.0 + i as f32 * 227.0;
            k.block([1280.0, y, 520.0, 206.0], role, 36.0);
            on(k, 1326.0, y + 30.0, 440.0, n, 80.0, role, true);
            on(k, 1328.0, y + 130.0, 440.0, t, 28.0, role, false).faded(0.8);
        }
    },
    |k| {
        atlas_head(k, "HOW WE EARN", "Three simple sources");
        for (i, (p, t, s)) in [("12%", "Commission", "From the store, for each order it gets through us"), ("₱39", "Delivery", "Paid by the customer, free from ₱800"), ("₱4,900", "Subscription", "Per store and month, for stock and reports")].into_iter().enumerate() {
            let x = 120.0 + i as f32 * 573.0;
            let role = if i == 1 { ACCENT } else { SURFACE };
            k.block([x, 330.0, 533.0, 600.0], role, 44.0).enters(Entrance::Rise);
            on(k, x + 50.0, 390.0, 430.0, t, 38.0, role, false).strong();
            on(k, x + 50.0, 500.0, 440.0, p, 124.0, role, true).within(150.0);
            on(k, x + 50.0, 720.0, 430.0, s, 32.0, role, false).faded(0.85);
        }
    },
    |k| {
        atlas_head(k, "THE TEAM", "People who have done this before");
        for (i, (a, n, r, s)) in [(Art::Ana, "Ana Reyes", "Chief executive", "Ten years in retail"), (Art::Ben, "Ben Torres", "Technology", "Built three apps"), (Art::Cora, "Cora Lim", "Operations", "Ran 200 riders"), (Art::Dan, "Dan Uy", "Finance", "Two exits")].into_iter().enumerate() {
            let x = 120.0 + i as f32 * 430.0;
            k.art([x, 310.0, 390.0, 420.0], a, Rect, 40.0).enters(Entrance::Rise);
            k.head(x, 756.0, 390.0, n, 40.0, INK);
            k.say(x, 812.0, 390.0, r, 30.0, ACCENT).strong();
            k.say(x, 856.0, 390.0, s, 28.0, QUIET);
        }
    },
    |k| {
        k.back = Fill::Solid(k.c(ACCENT));
        on(k, 120.0, 150.0, 900.0, "WE ARE RAISING", 26.0, ACCENT, false).strong().spacing(200.0);
        on(k, 108.0, 220.0, 1000.0, "₱25 M", 290.0, ACCENT, true).enters(Entrance::Pop);
        on(k, 120.0, 600.0, 760.0, "for eighteen months, to open in six more cities and to reach the point where each city pays for itself.", 38.0, ACCENT, false).faded(0.9);
        k.block([1120.0, 150.0, 680.0, 780.0], BG, 48.0);
        for (i, (share, t, role)) in [(0.5, "New cities", ACCENT), (0.3, "Product", SECOND), (0.2, "Team", INK)].into_iter().enumerate() {
            let y = 720.0 + i as f32 * 58.0;
            k.block([1200.0, y + 6.0, 28.0, 28.0], role, 14.0);
            k.say(1250.0, y, 300.0, t, 30.0, INK);
            k.say(1540.0, y, 180.0, &format!("{:.0}%", share * 100.0), 30.0, INK).right().strong();
        }
        for (from, to, role) in [(0.0, 0.5, ACCENT), (0.5, 0.8, SECOND), (0.8, 1.0, INK)] {
            let fill = Fill::Solid(k.c(role));
            k.push(Item::new(1230.0, 210.0, 460.0, 460.0, Kind::Shape(Shape { fill, path: sector(from + 0.004, to - 0.004, 0.62), ..Default::default() })));
        }
    },
];

// -------------------------------------------------------------------------------------------------------
// Solstice: an annual report

const SOLSTICE_PAGES: Pages = &[
    |k| {
        k.backdrop(Art::Dunes, 1.0);
        k.head(90.0, 60.0, 1740.0, "2026", 560.0, INK).leading(0.95).enters(Entrance::Fade);
        k.block([120.0, 800.0, 760.0, 200.0], BG, 30.0);
        k.head(166.0, 830.0, 680.0, "Annual report", 72.0, INK);
        k.say(168.0, 924.0, 680.0, "Name of the company", 32.0, QUIET);
    },
    |k| {
        k.art([120.0, 120.0, 620.0, 840.0], Art::Eva, Rect, 310.0);
        k.tag(860.0, 150.0, 800.0, "A LETTER FROM THE FOUNDER", 22.0, ACCENT);
        k.head(860.0, 200.0, 920.0, "A year of small steps in the right direction", 74.0, INK);
        k.say(860.0, 430.0, 900.0, "This year we opened fewer stores than planned and served more people than ever. We learned to say no, to repair instead of replace, and to pay suppliers on the day we promised.\n\nWhat follows is a plain account of what worked, what did not, and what we will do about it.", 32.0, INK).leading(1.5);
        k.head(860.0, 830.0, 600.0, "Eva Santos", 64.0, ACCENT).font("Segoe Script");
    },
    |k| {
        k.head(120.0, 90.0, 1200.0, "The year at a glance", 80.0, INK);
        k.block([120.0, 250.0, 820.0, 720.0], ACCENT, 44.0);
        on(k, 176.0, 300.0, 700.0, "Revenue", 36.0, ACCENT, false).strong();
        on(k, 170.0, 370.0, 740.0, "₱48.2 M", 176.0, ACCENT, true).within(230.0);
        k.chart([150.0, 640.0, 760.0, 300.0], ChartKind::Line, &["Q1", "Q2", "Q3", "Q4"], &[("Revenue", &[9.8, 11.2, 12.6, 14.6])], 24.0);
        if let Some(Item { kind: Kind::Chart(c), .. }) = k.items.last_mut() {
            (c.colors[0], c.ink, c.grid) = (k.look.colors[BG], k.look.colors[BG], false);
        }
        for (b, role, n, t) in [([980.0, 250.0, 400.0, 340.0], SECOND, "1.2 M", "customers"), ([1420.0, 250.0, 380.0, 340.0], SURFACE, "14", "stores"), ([980.0, 630.0, 820.0, 340.0], INK, "386", "people work with us, 41 more than a year ago")] {
            k.block(b, role, 44.0);
            on(k, b[0] + 44.0, b[1] + 50.0, b[2] - 80.0, n, 110.0, role, true);
            on(k, b[0] + 46.0, b[1] + 200.0, b[2] - 90.0, t, 34.0, role, false);
        }
    },
    |k| {
        k.head(120.0, 90.0, 1300.0, "Income and costs", 80.0, INK);
        k.say(120.0, 200.0, 1300.0, "Million pesos. Costs rose more slowly than sales for the third year.", 32.0, QUIET);
        k.chart([100.0, 290.0, 1720.0, 690.0], ChartKind::Columns, &["2021", "2022", "2023", "2024", "2025", "2026"], &[("Income", &[18.0, 22.0, 27.0, 33.0, 41.0, 48.2]), ("Costs", &[17.0, 20.0, 24.0, 28.0, 33.0, 37.0])], 28.0);
    },
    |k| {
        k.head(120.0, 90.0, 1300.0, "Results by region", 80.0, INK);
        k.table([120.0, 260.0, 1680.0, 640.0], &[&["Region", "Stores", "Sales", "Change"], &["Northern Mindanao", "6", "₱21.4 M", "+18%"], &["Davao", "4", "₱14.9 M", "+11%"], &["Caraga", "2", "₱6.8 M", "+24%"], &["Online", "–", "₱5.1 M", "+63%"]], 36.0);
        k.say(120.0, 940.0, 1600.0, "Compared with the year before.", 26.0, QUIET);
    },
    |k| {
        k.art([0.0, 0.0, 900.0, 1080.0], Art::Leaves, Rect, 0.0);
        k.tag(1010.0, 140.0, 800.0, "PEOPLE AND PLANET", 22.0, ACCENT);
        k.head(1010.0, 190.0, 800.0, "Less waste, more shade", 84.0, INK);
        for (i, (n, t)) in [("−38%", "plastic bags given out"), ("2,400", "trees planted with schools"), ("100%", "of unsold bread is donated")].into_iter().enumerate() {
            let y = 480.0 + i as f32 * 165.0;
            k.head(1010.0, y, 420.0, n, 92.0, ACCENT);
            k.say(1440.0, y + 34.0, 380.0, t, 32.0, INK);
            k.line([1010.0, y + 138.0], [1800.0, y + 138.0], 2.0, SURFACE);
        }
    },
    |k| {
        k.backdrop(Art::Sea, 1.0);
        k.block([120.0, 560.0, 1100.0, 400.0], BG, 44.0);
        k.head(180.0, 610.0, 980.0, "What we promise for next year", 54.0, INK);
        k.say(180.0, 720.0, 980.0, "Open two stores, close none\nRaise every wage by at least six percent\nAnswer every letter", 34.0, INK).list(List::Numbers);
    },
];

// -------------------------------------------------------------------------------------------------------
// Noir: a portfolio

const NOIR_PAGES: Pages = &[
    |k| {
        k.head(80.0, 40.0, 1800.0, "PORT\nFOLIO", 395.0, ACCENT).leading(0.86).spacing(-30.0);
        k.art([1290.0, 90.0, 510.0, 640.0], Art::Finn, Rect, 0.0).enters(Entrance::Rise);
        k.say(1290.0, 760.0, 510.0, "First Last", 44.0, INK).strong();
        k.say(1290.0, 818.0, 510.0, "Designer and art director\nSelected work 2020–2026", 30.0, QUIET);
        k.line([100.0, 980.0], [1800.0, 980.0], 3.0, INK);
        k.say(100.0, 1000.0, 600.0, "www.example.com", 26.0, INK);
    },
    |k| {
        k.head(100.0, 120.0, 1700.0, "I make brands easy to recognise and hard to forget.", 132.0, INK).leading(1.02);
        for (i, (t, s)) in [("Based in", "Cagayan de Oro"), ("Working since", "2014"), ("Best at", "Identity, packaging, type")].into_iter().enumerate() {
            let x = 100.0 + i as f32 * 580.0;
            k.block([x, 760.0, 540.0, 6.0], if i == 0 { ACCENT } else { SURFACE }, 0.0);
            k.say(x, 800.0, 540.0, t, 28.0, QUIET);
            k.say(x, 848.0, 540.0, s, 42.0, INK).strong();
        }
    },
    |k| {
        k.head(100.0, 80.0, 900.0, "Selected work", 80.0, INK);
        for (b, a, t) in [([100.0, 250.0, 800.0, 560.0], Art::Bauhaus, "Festival poster"), ([940.0, 80.0, 440.0, 440.0], Art::Blocks, "Toy shop"), ([1420.0, 80.0, 400.0, 440.0], Art::Rings, "Jewelry"), ([940.0, 600.0, 880.0, 350.0], Art::Stairs, "Museum")] {
            k.art(b, a, Rect, 0.0).enters(Entrance::Fade);
            k.say(b[0], b[1] + b[3] + 14.0, b[2], t, 30.0, INK).strong();
        }
    },
    |k| {
        k.art([0.0, 0.0, 1920.0, 640.0], Art::Podium, Rect, 0.0);
        k.head(100.0, 690.0, 1000.0, "Project name", 116.0, INK);
        k.say(104.0, 860.0, 860.0, "What the client asked for, what you did instead, and why it worked better. Two sentences are enough.", 32.0, QUIET);
        for (i, (t, s)) in [("Client", "Name"), ("Year", "2025"), ("Role", "Art direction")].into_iter().enumerate() {
            let y = 716.0 + i as f32 * 92.0;
            k.say(1250.0, y, 200.0, t, 28.0, QUIET);
            k.say(1450.0, y, 370.0, s, 30.0, INK).strong();
            k.line([1250.0, y + 62.0], [1820.0, y + 62.0], 2.0, SURFACE);
        }
    },
    |k| {
        k.back = Fill::Solid(k.c(ACCENT));
        for (i, t) in ["Identity", "Packaging", "Posters", "Type", "Websites"].into_iter().enumerate() {
            let y = 80.0 + i as f32 * 186.0;
            on(k, 100.0, y, 1400.0, t, 136.0, ACCENT, true);
            on(k, 1500.0, y + 62.0, 320.0, &format!("0{}", i + 1), 44.0, ACCENT, false).right().strong();
            k.line([100.0, y + 176.0], [1820.0, y + 176.0], 3.0, BG);
        }
    },
    |k| {
        let c = k.c(ACCENT);
        k.head(80.0, 150.0, 1800.0, "LET'S\nTALK", 440.0, INK).leading(0.88).effect(Effect::Splice(c));
        k.say(1330.0, 700.0, 500.0, "hello@example.com\n+63 900 000 0000\n@yourname", 38.0, INK).leading(1.6);
    },
];

// -------------------------------------------------------------------------------------------------------
// Botanica: wellness

fn sprig(k: &mut Kit, x: f32, y: f32, s: f32) {
    flat(k, Leaf, [x, y + s * 0.35, s, s], ACCENT);
    flat(k, Leaf, [x + s * 0.72, y, s * 0.7, s * 0.7], SECOND).turned(90.0);
}

const BOTANICA_PAGES: Pages = &[
    |k| {
        k.art([1080.0, 90.0, 700.0, 900.0], Art::Leaves, Arch, 0.0).enters(Entrance::Rise);
        k.ring(Arch, [1050.0, 60.0, 760.0, 960.0], 2.5, ACCENT, 0.0);
        k.tag(130.0, 200.0, 760.0, "A GUIDE TO SLOW MORNINGS", 24.0, ACCENT);
        k.head(124.0, 270.0, 880.0, "Breathe in, begin again", 146.0, INK).leading(1.04);
        k.say(130.0, 740.0, 720.0, "Seven small habits for a calmer day.", 38.0, QUIET);
        sprig(k, 130.0, 850.0, 90.0);
    },
    |k| {
        k.block([0.0, 0.0, 1920.0, 1080.0], SURFACE, 0.0);
        k.block([90.0, 90.0, 1740.0, 900.0], BG, 60.0);
        sprig(k, 890.0, 170.0, 80.0);
        k.head(310.0, 330.0, 1300.0, "Rest is not a reward. It is where good work begins.", 100.0, INK).mid().enters(Entrance::Fade);
        k.say(310.0, 720.0, 1300.0, "From our first workshop, spring 2019", 32.0, QUIET).mid();
    },
    |k| {
        k.head(130.0, 110.0, 1200.0, "The morning routine", 88.0, INK);
        for (i, (ic, t, s, m)) in [("Sun", "Light", "Open the curtains before the phone", "1 min"), ("Drop", "Water", "One full glass, warm", "2 min"), ("Leaf", "Move", "Stretch from toes to fingers", "10 min"), ("Coffee", "Savor", "Breakfast without a screen", "15 min")].into_iter().enumerate() {
            let x = 130.0 + i as f32 * 425.0;
            flat(k, Ellipse, [x, 330.0, 320.0, 320.0], if i % 2 == 0 { SURFACE } else { ACCENT }).enters(Entrance::Pop);
            icon(k, x + 100.0, 430.0, 120.0, ic, if i % 2 == 0 { ACCENT } else { BG });
            k.head(x, 690.0, 320.0, t, 52.0, INK).mid();
            k.say(x, 764.0, 320.0, s, 29.0, QUIET).mid();
            k.say(x, 860.0, 320.0, m, 28.0, SECOND).mid().strong();
        }
    },
    |k| {
        k.art([130.0, 130.0, 760.0, 820.0], Art::Bottle, Rect, 60.0);
        k.head(1000.0, 140.0, 800.0, "What is inside", 88.0, INK);
        for (i, (t, s, v)) in [("Coconut oil", "Pressed cold in Quezon", 0.55), ("Calamansi", "Peel, for the scent", 0.25), ("Aloe", "From our own garden", 0.15), ("Nothing else", "No colors, no perfume", 0.05)].into_iter().enumerate() {
            let y = 330.0 + i as f32 * 158.0;
            k.head(1000.0, y, 560.0, t, 44.0, INK);
            k.say(1000.0, y + 58.0, 560.0, s, 28.0, QUIET);
            k.head(1600.0, y + 6.0, 200.0, &format!("{:.0}%", v * 100.0), 44.0, ACCENT).right();
            k.block([1000.0, y + 112.0, 800.0, 10.0], SURFACE, 5.0);
            k.block([1000.0, y + 112.0, 800.0 * v, 10.0], ACCENT, 5.0);
        }
    },
    |k| {
        k.head(130.0, 110.0, 1200.0, "One week, seven habits", 88.0, INK);
        for (i, (d, t)) in [("Mon", "Early to bed"), ("Tue", "Walk to work"), ("Wed", "Cook at home"), ("Thu", "Call a friend"), ("Fri", "Read ten pages"), ("Sat", "Garden"), ("Sun", "Do nothing")].into_iter().enumerate() {
            let x = 130.0 + i as f32 * 240.0;
            let role = if i == 6 { ACCENT } else { SURFACE };
            k.block([x, 320.0 + (i % 2) as f32 * 60.0, 220.0, 540.0], role, 110.0).enters(Entrance::Rise);
            on(k, x, 390.0 + (i % 2) as f32 * 60.0, 220.0, d, 44.0, role, true).mid();
            on(k, x + 25.0, 560.0 + (i % 2) as f32 * 60.0, 170.0, t, 32.0, role, false).mid();
        }
    },
    |k| {
        k.back = Fill::Solid(k.c(ACCENT));
        k.art([140.0, 200.0, 680.0, 680.0], Art::Cora, Ellipse, 0.0);
        stars(k, 940.0, 270.0, 44.0, SECOND);
        on(k, 940.0, 360.0, 840.0, "“I sleep better, and my family says I am nicer at breakfast.”", 74.0, ACCENT, true);
        on(k, 940.0, 740.0, 840.0, "Cora, joined in January", 34.0, ACCENT, false).faded(0.85);
    },
    |k| {
        k.block([0.0, 0.0, 1920.0, 1080.0], SURFACE, 0.0);
        k.block([90.0, 90.0, 1740.0, 900.0], BG, 60.0);
        sprig(k, 890.0, 180.0, 80.0);
        k.head(310.0, 350.0, 1300.0, "See you tomorrow morning", 110.0, INK).mid();
        k.label(Rect, [760.0, 690.0, 400.0, 100.0], ACCENT, 50.0, "Join the workshop", 34.0);
        k.say(310.0, 840.0, 1300.0, "www.example.com", 32.0, QUIET).mid();
    },
];

// -------------------------------------------------------------------------------------------------------
// Neon: a product drop

const NEON_PAGES: Pages = &[
    |k| {
        k.backdrop(Art::Bokeh, 0.55);
        let c = k.c(ACCENT);
        k.head(100.0, 270.0, 1720.0, "DROP 01", 330.0, INK).mid().effect(Effect::Neon(c)).enters(Entrance::Pop);
        k.tag(100.0, 170.0, 1720.0, "ONE NIGHT · 200 PAIRS", 30.0, SECOND).mid().spacing(300.0);
        k.head(100.0, 740.0, 1720.0, "Friday, 10 pm", 74.0, INK).mid();
        k.ring(Rect, [710.0, 880.0, 500.0, 90.0], 4.0, SECOND, 45.0);
        k.say(710.0, 902.0, 500.0, "Set a reminder", 34.0, SECOND).mid().strong();
    },
    |k| {
        k.art([960.0, 0.0, 960.0, 1080.0], Art::Rings, Rect, 0.0);
        k.head(100.0, 120.0, 820.0, "Made for the night shift", 124.0, INK).leading(1.0);
        k.say(104.0, 620.0, 740.0, "Light that you wear. It charges while you walk and glows until sunrise.", 38.0, QUIET);
        k.label(Rect, [104.0, 860.0, 300.0, 84.0], ACCENT, 0.0, "See it move", 32.0);
    },
    |k| {
        k.head(100.0, 90.0, 1300.0, "Small numbers, big glow", 92.0, INK);
        for (i, (n, u, t, role)) in [("180", "g", "lighter than a cup of coffee", ACCENT), ("12", "h", "of light from one charge", SECOND), ("0", "", "cables, buttons or apps", INK)].into_iter().enumerate() {
            let x = 100.0 + i as f32 * 580.0;
            k.block([x, 320.0, 550.0, 620.0], SURFACE, 0.0);
            k.block([x, 320.0, 550.0, 10.0], role, 0.0);
            k.head(x + 44.0, 420.0, 480.0, &format!("{n}{u}"), 190.0, role).within(260.0);
            k.say(x + 50.0, 740.0, 440.0, t, 38.0, INK);
        }
    },
    |k| {
        k.backdrop(Art::Bokeh, 0.3);
        k.tag(100.0, 170.0, 1720.0, "DOORS OPEN IN", 30.0, SECOND).mid().spacing(300.0);
        for (i, (n, t)) in [("02", "days"), ("14", "hours"), ("37", "minutes"), ("09", "seconds")].into_iter().enumerate() {
            let x = 190.0 + i as f32 * 395.0;
            k.block([x, 330.0, 355.0, 400.0], SURFACE, 40.0);
            k.head(x, 400.0, 355.0, n, 200.0, if i == 3 { ACCENT } else { INK }).mid();
            k.say(x, 760.0, 355.0, t, 34.0, QUIET).mid();
        }
    },
    |k| {
        k.head(100.0, 90.0, 1300.0, "Pick your pair", 92.0, INK);
        for (i, (t, p, s, role)) in [("Glow", "₱2,900", "One color\nBox and laces\nFree delivery", SURFACE), ("Glow+", "₱3,900", "Three colors\nSigned box\nFree delivery\nEarly access", ACCENT), ("Studio", "₱6,500", "Made to measure\nYour name inside\nVisit the workshop", SURFACE)].into_iter().enumerate() {
            let x = 100.0 + i as f32 * 580.0;
            let y = if i == 1 { 270.0 } else { 320.0 };
            k.block([x, y, 550.0, 1240.0 - 2.0 * y], role, 36.0).enters(Entrance::Rise);
            on(k, x + 50.0, y + 44.0, 450.0, t, 46.0, role, true);
            on(k, x + 50.0, y + 120.0, 460.0, p, 104.0, role, true).within(140.0);
            on(k, x + 50.0, y + 290.0, 450.0, s, 34.0, role, false).list(List::Bullets);
        }
    },
    |k| {
        k.backdrop(Art::Bokeh, 0.55);
        let c = k.c(SECOND);
        k.head(100.0, 330.0, 1720.0, "SEE YOU THERE", 210.0, INK).mid().effect(Effect::Neon(c));
        k.say(100.0, 690.0, 1720.0, "Warehouse 9, Pier Road  ·  Friday, 10 pm", 40.0, INK).mid();
    },
];

// -------------------------------------------------------------------------------------------------------
// Studio: Swiss and geometric

const STUDIO_PAGES: Pages = &[
    |k| {
        k.art([960.0, 0.0, 960.0, 1080.0], Art::Bauhaus, Rect, 0.0);
        k.head(90.0, 80.0, 860.0, "Form\nfollows\npeople", 180.0, INK).leading(0.98);
        k.line([100.0, 830.0], [860.0, 830.0], 6.0, INK);
        k.say(100.0, 860.0, 380.0, "Design review\nAutumn 2026", 32.0, INK);
        k.say(500.0, 860.0, 380.0, "Name of the studio\nCity", 32.0, INK);
    },
    |k| {
        k.back = Fill::Solid(k.c(SECOND));
        flat(k, HalfCircle, [1180.0, 540.0, 740.0, 540.0], INK);
        flat(k, Ellipse, [1500.0, 120.0, 300.0, 300.0], BG);
        on(k, 90.0, 90.0, 1300.0, "Take away until only the useful is left.", 150.0, SECOND, true).leading(1.0);
    },
    |k| {
        k.head(90.0, 80.0, 700.0, "Three rules", 92.0, INK);
        for (i, (t, s)) in [("Grid", "Everything sits on twelve columns. When it does not, there is a reason."), ("Contrast", "Large next to small, full next to empty. Never medium next to medium."), ("One color", "Color is a signal. If everything shouts, nobody listens.")].into_iter().enumerate() {
            let y = 300.0 + i as f32 * 240.0;
            k.line([100.0, y], [1820.0, y], 4.0, INK);
            match i {
                0 => {
                    for c in 0..9 {
                        k.block([100.0 + (c % 3) as f32 * 52.0, y + 36.0 + (c / 3) as f32 * 52.0, 42.0, 42.0], INK, 0.0);
                    }
                }
                1 => {
                    flat(k, Ellipse, [100.0, y + 36.0, 146.0, 146.0], INK);
                    flat(k, Ellipse, [262.0, y + 146.0, 36.0, 36.0], INK);
                }
                _ => _ = flat(k, Quarter, [100.0, y + 36.0, 146.0, 146.0], ACCENT),
            }
            k.head(420.0, y + 34.0, 560.0, t, 64.0, INK);
            k.say(1040.0, y + 42.0, 760.0, s, 34.0, INK);
        }
    },
    |k| {
        for (i, (a, x, w)) in [(Art::Stairs, 0.0, 640.0), (Art::Paper, 640.0, 640.0), (Art::Blocks, 1280.0, 640.0)].into_iter().enumerate() {
            k.art([x, 0.0, w, 760.0], a, Rect, 0.0).enters(Entrance::Fade);
            k.head(x + 40.0, 800.0, 560.0, ["Space", "Paper", "Play"][i], 72.0, INK);
            k.say(x + 40.0, 904.0, 540.0, ["A museum for small things", "A magazine without ads", "Blocks for all ages"][i], 32.0, QUIET);
        }
    },
    |k| {
        k.block([0.0, 0.0, 960.0, 540.0], ACCENT, 0.0);
        k.block([960.0, 540.0, 960.0, 540.0], INK, 0.0);
        k.block([0.0, 540.0, 960.0, 540.0], SURFACE, 0.0);
        for (x, y, n, t, role) in [(90.0, 90.0, "24", "projects this year", ACCENT), (1050.0, 90.0, "9", "people in one room", BG), (90.0, 630.0, "31%", "of our work is unpaid, on purpose", SURFACE), (1050.0, 630.0, "0", "slides with more than forty words", INK)] {
            on(k, x - 6.0, y, 800.0, n, 220.0, role, true).leading(1.0);
            on(k, x, y + 280.0, 760.0, t, 40.0, role, false);
        }
    },
    |k| {
        k.head(90.0, 80.0, 1000.0, "How we work", 92.0, INK);
        for (i, (t, s)) in [("Listen", "Two weeks of questions"), ("Sketch", "A hundred bad ideas"), ("Choose", "One good one"), ("Make", "And make it again")].into_iter().enumerate() {
            let x = 100.0 + i as f32 * 430.0;
            let h = 200.0 + i as f32 * 110.0;
            let role = [SURFACE, INK, SECOND, ACCENT][i];
            k.block([x, 820.0 - h, 430.0, h], role, 0.0).enters(Entrance::Rise);
            on(k, x + 30.0, 820.0 - h + 24.0, 370.0, &(i + 1).to_string(), 110.0, role, true);
            k.head(x, 850.0, 410.0, t, 48.0, INK);
            k.say(x, 918.0, 400.0, s, 30.0, QUIET);
        }
    },
    |k| {
        k.back = Fill::Solid(k.c(ACCENT));
        flat(k, Quarter, [1380.0, 540.0, 540.0, 540.0], SECOND);
        flat(k, Ring, [1500.0, 110.0, 320.0, 320.0], BG);
        on(k, 90.0, 90.0, 1300.0, "Thanks.", 300.0, ACCENT, true);
        on(k, 100.0, 800.0, 900.0, "studio@example.com\nwww.example.com", 44.0, ACCENT, false);
    },
];

// -------------------------------------------------------------------------------------------------------
// Market day: retail

fn price_tile(k: &mut Kit, b: [f32; 4], name: &str, unit: &str, price: &str, role: usize) {
    k.block(b, role, 36.0).enters(Entrance::Rise);
    on(k, b[0] + 36.0, b[1] + 30.0, b[2] - 72.0, name, 40.0, role, true);
    on(k, b[0] + 36.0, b[1] + 84.0, b[2] - 72.0, unit, 26.0, role, false).faded(0.8);
    on(k, b[0] + 34.0, b[1] + b[3] - 140.0, b[2] - 60.0, price, 104.0, role, true).within(130.0);
}

const FIESTA_PAGES: Pages = &[
    |k| {
        k.back = Fill::Solid(k.c(ACCENT));
        flat(k, Ellipse, [980.0, -60.0, 1200.0, 1200.0], SURFACE);
        k.art([1080.0, 170.0, 760.0, 760.0], Art::Groceries, Ellipse, 0.0).enters(Entrance::Pop);
        on(k, 110.0, 130.0, 900.0, "WEEKLY STORE MEETING", 28.0, ACCENT, false).strong().spacing(180.0);
        on(k, 104.0, 230.0, 900.0, "Fresh week, fresh start", 156.0, ACCENT, true).leading(0.98);
        k.label(Rect, [110.0, 880.0, 420.0, 90.0], BG, 45.0, "Week 24, June", 36.0);
        k.label(Burst, [1500.0, 740.0, 290.0, 290.0], SECOND, 0.0, "New\nprices!", 46.0).turned(10.0);
    },
    |k| {
        k.head(110.0, 90.0, 1300.0, "Offers from Monday", 96.0, INK);
        price_tile(k, [110.0, 270.0, 540.0, 700.0], "Mango basket", "3 kg", "₱299", ACCENT);
        k.art([150.0, 450.0, 460.0, 340.0], Art::Groceries, Rect, 28.0);
        for (i, (n, u, p, role)) in [("Rice", "5 kg bag", "₱245", SURFACE), ("Eggs", "Tray of 30", "₱229", SECOND), ("Coffee", "200 g", "₱149", SURFACE), ("Fish", "Per kilo", "₱199", SURFACE)].into_iter().enumerate() {
            price_tile(k, [690.0 + (i % 2) as f32 * 570.0, 270.0 + (i / 2) as f32 * 360.0, 540.0, 340.0], n, u, p, role);
        }
    },
    |k| {
        k.head(110.0, 90.0, 1300.0, "Last week by branch", 96.0, INK);
        k.block([110.0, 270.0, 1120.0, 700.0], SURFACE, 40.0);
        k.chart([150.0, 310.0, 1040.0, 620.0], ChartKind::Bars, &["Carmen", "Cogon", "Bulua", "Agora", "Puerto"], &[("Sales, thousands", &[182.0, 164.0, 141.0, 128.0, 97.0])], 30.0);
        k.block([1270.0, 270.0, 540.0, 700.0], SECOND, 40.0);
        icon(k, 1320.0, 320.0, 110.0, "Trophy", BG);
        on(k, 1320.0, 480.0, 450.0, "Carmen wins again", 66.0, SECOND, true);
        on(k, 1320.0, 690.0, 440.0, "Thank you to the whole team. Pizza is on the way.", 36.0, SECOND, false);
    },
    |k| {
        k.head(110.0, 90.0, 1300.0, "Before we open", 96.0, INK);
        for (i, (ic, t, s)) in [("Leaf", "Fruit and vegetables", "Turn, trim, spray with water"), ("Price tag", "Price signs", "New ones up, old ones gone"), ("Shopping cart", "Carts", "Clean handles, all wheels turn"), ("Clock", "Dates", "Oldest to the front"), ("Smile", "Counter", "Change ready, smile ready"), ("Lightning", "Fridges", "Between 2 and 5 degrees")].into_iter().enumerate() {
            let (x, y) = (110.0 + (i % 2) as f32 * 860.0, 280.0 + (i / 2) as f32 * 235.0);
            k.block([x, y, 830.0, 205.0], SURFACE, 36.0).enters(Entrance::Rise);
            k.block([x + 36.0, y + 42.0, 120.0, 120.0], if i % 2 == 0 { ACCENT } else { SECOND }, 36.0);
            icon(k, x + 68.0, y + 74.0, 56.0, ic, BG);
            k.head(x + 190.0, y + 48.0, 600.0, t, 44.0, INK);
            k.say(x + 190.0, y + 108.0, 600.0, s, 30.0, QUIET);
        }
    },
    |k| {
        k.art([110.0, 120.0, 820.0, 840.0], Art::Burger, Rect, 60.0);
        k.label(Burst, [690.0, 40.0, 300.0, 300.0], SECOND, 0.0, "NEW", 72.0).turned(-10.0);
        k.head(1040.0, 200.0, 780.0, "The hot counter opens", 116.0, INK).leading(1.0);
        k.say(1040.0, 580.0, 740.0, "From Wednesday we sell warm meals between 10 and 2. Everybody helps for the first three days.", 36.0, QUIET);
        k.head(1040.0, 800.0, 500.0, "₱89", 150.0, ACCENT);
    },
    |k| {
        k.back = Fill::Solid(k.c(SECOND));
        flat(k, Ellipse, [-300.0, 500.0, 900.0, 900.0], ACCENT);
        flat(k, Ellipse, [1500.0, -300.0, 800.0, 800.0], SURFACE);
        on(k, 210.0, 330.0, 1500.0, "Have a great week!", 190.0, SECOND, true).mid().leading(1.0);
        on(k, 210.0, 780.0, 1500.0, "Questions? Ask your shift leader.", 40.0, SECOND, false).mid();
    },
];

// -------------------------------------------------------------------------------------------------------
// Classroom

const CLASSROOM_PAGES: Pages = &[
    |k| {
        k.backdrop(Art::Terrazzo, 0.5);
        k.block([260.0, 190.0, 1400.0, 700.0], BG, 60.0).shade(60.0, 20.0, 0.14);
        k.label(Rect, [790.0, 150.0, 340.0, 84.0], SECOND, 42.0, "Lesson 5", 36.0).turned(-2.0);
        k.head(340.0, 330.0, 1240.0, "How plants drink water", 124.0, INK).mid().leading(1.15);
        k.say(340.0, 700.0, 1240.0, "Science, grade 4", 38.0, QUIET).mid();
        icon(k, 1480.0, 700.0, 110.0, "Leaf", ACCENT);
    },
    |k| {
        k.head(130.0, 100.0, 1300.0, "Today we will", 88.0, INK);
        for (i, (t, role)) in [("find out what roots do", ACCENT), ("watch a flower change color", SECOND), ("draw our own plant", ACCENT)].into_iter().enumerate() {
            let y = 330.0 + i as f32 * 200.0;
            k.block([130.0, y, 1300.0, 160.0], SURFACE, 44.0).enters(Entrance::Pan);
            k.label(Ellipse, [160.0, y + 25.0, 110.0, 110.0], role, 0.0, &(i + 1).to_string(), 54.0);
            k.say(320.0, y + 48.0, 1080.0, t, 48.0, INK);
        }
        icon(k, 1520.0, 420.0, 280.0, "Idea", SECOND);
    },
    |k| {
        k.head(130.0, 100.0, 1300.0, "New words", 88.0, INK);
        for (i, (ic, t, s)) in [("Drop", "root", "the part that drinks"), ("Arrow up", "stem", "the straw of the plant"), ("Sun", "leaf", "where food is made")].into_iter().enumerate() {
            let x = 130.0 + i as f32 * 570.0;
            k.block([x, 320.0, 520.0, 600.0], [SURFACE, ACCENT, SURFACE][i], 50.0).enters(Entrance::Rise);
            icon(k, x + 170.0, 390.0, 180.0, ic, if i == 1 { BG } else { ACCENT });
            on(k, x + 20.0, 620.0, 480.0, t, 80.0, [SURFACE, ACCENT, SURFACE][i], true).mid();
            on(k, x + 40.0, 780.0, 440.0, s, 36.0, [SURFACE, ACCENT, SURFACE][i], false).mid();
        }
    },
    |k| {
        k.art([1060.0, 120.0, 740.0, 840.0], Art::Leaves, Rect, 60.0);
        k.head(130.0, 130.0, 860.0, "Try it yourself", 88.0, INK);
        k.say(130.0, 330.0, 840.0, "Fill a glass with water\nAdd ten drops of food color\nPut in a white flower\nWait until tomorrow\nWhat happened? Draw it!", 44.0, INK).list(List::Numbers);
        k.label(Rect, [130.0, 850.0, 480.0, 90.0], SECOND, 45.0, "Work in pairs", 38.0);
    },
    |k| {
        k.back = Fill::Solid(k.c(ACCENT));
        on(k, 130.0, 110.0, 1660.0, "Quick quiz", 60.0, ACCENT, true).mid();
        on(k, 130.0, 240.0, 1660.0, "Which part drinks the water?", 104.0, ACCENT, true).mid();
        for (i, t) in ["A   the leaf", "B   the flower", "C   the root", "D   the stem"].into_iter().enumerate() {
            let (x, y) = (230.0 + (i % 2) as f32 * 750.0, 560.0 + (i / 2) as f32 * 190.0);
            k.block([x, y, 710.0, 150.0], BG, 75.0).enters(Entrance::Pop);
            k.say(x + 60.0, y + 42.0, 620.0, t, 50.0, INK).strong();
        }
    },
    |k| {
        k.head(130.0, 100.0, 1300.0, "Homework", 88.0, INK);
        for (i, (t, d, role)) in [("Look at one plant at home", "Tuesday", SECOND), ("Draw it and name the parts", "Wednesday", ACCENT), ("Bring a seed to class", "Friday", SECOND)].into_iter().enumerate() {
            let x = 150.0 + i as f32 * 560.0;
            k.block([x, 330.0, 500.0, 500.0], role, 12.0).turned([-3.0, 2.0, -1.5][i]).shade(30.0, 14.0, 0.18);
            on(k, x + 50.0, 440.0, 400.0, t, 52.0, role, true).turned([-3.0, 2.0, -1.5][i]);
            on(k, x + 50.0, 740.0, 400.0, d, 36.0, role, false).turned([-3.0, 2.0, -1.5][i]);
        }
        k.say(130.0, 930.0, 1500.0, "Page 42 in the book helps.", 34.0, QUIET);
    },
];

// -------------------------------------------------------------------------------------------------------
// Social media

const LAUNCH_POST: Pages = &[|k| {
    k.art([0.0, 280.0, 1080.0, 800.0], Art::Bottle, Rect, 0.0);
    k.tag(80.0, 62.0, 920.0, "NEW IN", 26.0, ACCENT).spacing(400.0).mid();
    k.head(80.0, 108.0, 920.0, "Morning No. 1", 104.0, INK).mid();
    k.block([80.0, 890.0, 920.0, 120.0], BG, 60.0);
    k.say(130.0, 928.0, 500.0, "Face cream with calamansi", 32.0, INK);
    k.head(660.0, 920.0, 290.0, "₱1,200", 44.0, ACCENT).right();
}];

const QUOTE_POST: Pages = &[|k| {
    k.backdrop(Art::Silk, 1.0);
    k.glass([90.0, 90.0, 900.0, 900.0], 60.0);
    k.head(150.0, 130.0, 300.0, "“", 260.0, SECOND).leading(1.0);
    k.head(150.0, 360.0, 780.0, "Start before you feel ready.", 124.0, INK).leading(1.05);
    k.line([150.0, 850.0], [270.0, 850.0], 6.0, SECOND);
    k.say(300.0, 826.0, 620.0, "Name of the person", 36.0, INK);
}];

const REVIEW_POST: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SURFACE));
    flat(k, Ellipse, [-220.0, -260.0, 760.0, 760.0], ACCENT);
    k.block([90.0, 250.0, 900.0, 640.0], BG, 60.0).shade(60.0, 24.0, 0.16);
    k.art([420.0, 130.0, 240.0, 240.0], Art::Ana, Ellipse, 0.0);
    stars(k, 405.0, 410.0, 48.0, SECOND);
    k.head(150.0, 500.0, 780.0, "“The best bread in town, and they remember my name.”", 60.0, INK).mid().within(230.0);
    k.say(150.0, 770.0, 780.0, "Ana, customer since 2019", 34.0, QUIET).mid();
    k.say(90.0, 950.0, 900.0, "Thank you for 1,000 reviews!", 38.0, INK).mid().strong();
}];

const TIPS_CAROUSEL: Pages = &[
    |k| {
        k.back = Fill::Solid(k.c(ACCENT));
        flat(k, Ellipse, [420.0, 640.0, 900.0, 900.0], SECOND);
        on(k, 90.0, 110.0, 800.0, "SWIPE  →", 32.0, ACCENT, false).strong().spacing(200.0);
        on(k, 84.0, 210.0, 900.0, "5 ways to save on food", 160.0, ACCENT, true).leading(1.0);
        k.art([520.0, 800.0, 480.0, 480.0], Art::Groceries, Ellipse, 0.0);
    },
    |k| {
        k.head(76.0, 60.0, 500.0, "1", 460.0, ACCENT).leading(0.95);
        k.head(90.0, 560.0, 900.0, "Plan the week on Sunday", 104.0, INK);
        k.say(90.0, 830.0, 860.0, "Ten minutes with a pen save an hour in the store and a bag of things nobody needed.", 44.0, QUIET);
        k.block([90.0, 1240.0, 900.0, 12.0], SURFACE, 6.0);
        k.block([90.0, 1240.0, 180.0, 12.0], ACCENT, 6.0);
    },
    |k| {
        k.back = Fill::Solid(k.c(SURFACE));
        k.head(76.0, 60.0, 500.0, "2", 460.0, SECOND).leading(0.95);
        k.head(90.0, 560.0, 900.0, "Look down, not straight ahead", 104.0, INK);
        k.say(90.0, 830.0, 860.0, "The cheaper brands stand on the lowest shelf. They are often made in the same factory.", 44.0, INK);
        k.block([90.0, 1240.0, 900.0, 12.0], BG, 6.0);
        k.block([90.0, 1240.0, 360.0, 12.0], ACCENT, 6.0);
    },
    |k| {
        k.back = Fill::Solid(k.c(INK));
        on(k, 90.0, 330.0, 900.0, "Save this post for your next shopping trip", 124.0, INK, true).leading(1.02);
        k.label(Rect, [90.0, 960.0, 460.0, 110.0], ACCENT, 55.0, "Follow for more", 42.0);
        on(k, 90.0, 1200.0, 900.0, "@yourstore", 42.0, INK, false);
    },
];

const FLASH_STORY: Pages = &[|k| {
    k.backdrop(Art::Bokeh, 0.6);
    let (a, b) = (k.c(ACCENT), k.c(SECOND));
    k.tag(80.0, 220.0, 920.0, "24 HOURS ONLY", 44.0, SECOND).mid().spacing(260.0);
    k.head(40.0, 330.0, 1000.0, "FLASH\nSALE", 300.0, INK).mid().leading(0.92).effect(Effect::Glitch(a, b));
    k.label(Ellipse, [290.0, 980.0, 500.0, 500.0], ACCENT, 0.0, "−40%", 150.0).shade(90.0, 0.0, 0.5);
    k.say(80.0, 1550.0, 920.0, "on everything that glows", 50.0, INK).mid();
    k.label(Rect, [240.0, 1670.0, 600.0, 120.0], INK, 60.0, "Shop now", 50.0);
}];

const EVENT_STORY: Pages = &[|k| {
    k.backdrop(Art::Dunes, 1.0);
    k.tag(80.0, 200.0, 920.0, "OPEN AIR", 40.0, ACCENT).mid().spacing(400.0);
    k.head(60.0, 270.0, 960.0, "Sunset\nsessions", 210.0, INK).mid().leading(0.98);
    k.block([90.0, 1360.0, 900.0, 380.0], BG, 60.0);
    k.head(140.0, 1420.0, 260.0, "22", 190.0, ACCENT).leading(1.0).mid();
    k.say(140.0, 1630.0, 260.0, "August", 40.0, QUIET).mid();
    k.line([440.0, 1430.0], [440.0, 1670.0], 3.0, SURFACE);
    k.head(490.0, 1430.0, 460.0, "Lakeside park", 52.0, INK);
    k.say(490.0, 1510.0, 460.0, "Doors open at 5 pm\nBring a blanket", 40.0, QUIET);
}];

const COFFEE_POST: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SURFACE));
    k.shape(Arch, [120.0, 150.0, 840.0, 1200.0], Fill::Solid(k.c(BG)), 0.0);
    k.art([200.0, 560.0, 680.0, 640.0], Art::Cup, Rect, 340.0);
    k.head(160.0, 270.0, 760.0, "Good morning", 116.0, INK).mid();
    k.say(200.0, 420.0, 680.0, "Your first cup is on us before 8 am.", 40.0, QUIET).mid();
    k.label(Ellipse, [770.0, 1010.0, 250.0, 250.0], ACCENT, 0.0, "Free\ncoffee", 48.0).turned(12.0);
}];

const HOUSE_POST: Pages = &[|k| {
    k.art([0.0, 0.0, 1080.0, 700.0], Art::House, Rect, 0.0);
    k.label(Rect, [70.0, 70.0, 260.0, 76.0], ACCENT, 38.0, "For sale", 36.0);
    k.head(70.0, 740.0, 940.0, "A bright home near the sea", 72.0, INK).within(90.0);
    for (i, (ic, t)) in [("Home", "3 rooms"), ("Drop", "2 baths"), ("Truck", "Garage")].into_iter().enumerate() {
        let x = 70.0 + i as f32 * 230.0;
        icon(k, x, 866.0, 44.0, ic, ACCENT);
        k.say(x + 58.0, 866.0, 170.0, t, 32.0, INK);
    }
    k.head(70.0, 950.0, 520.0, "₱4.8 M", 78.0, ACCENT);
    k.label(Rect, [690.0, 950.0, 320.0, 90.0], INK, 45.0, "Book a visit", 34.0);
}];

const HIRING_POST: Pages = &[|k| {
    k.back = Fill::Solid(k.c(ACCENT));
    k.art([430.0, 520.0, 650.0, 610.0], Art::Ben, Rect, 0.0);
    flat(k, Rect, [0.0, 1130.0, 1080.0, 220.0], INK);
    on(k, 74.0, 80.0, 930.0, "We are hiring", 176.0, ACCENT, true).leading(0.98);
    for (i, t) in ["Cashier", "Driver", "Shift leader"].into_iter().enumerate() {
        k.label(Rect, [80.0, 640.0 + i as f32 * 120.0, 380.0, 94.0], if i == 0 { SECOND } else { BG }, 47.0, t, 40.0);
    }
    on(k, 80.0, 1175.0, 920.0, "Send your résumé to jobs@example.com or bring it to any store.", 40.0, INK, false);
}];

const THUMBNAIL: Pages = &[|k| {
    k.art([620.0, 0.0, 660.0, 720.0], Art::Finn, Rect, 0.0);
    let path = vec![Seg::Move([0.0, 0.0]), Seg::Line([1.0, 0.0]), Seg::Line([0.84, 1.0]), Seg::Line([0.0, 1.0]), Seg::Close];
    let fill = Fill::Solid(k.c(BG));
    k.push(Item::new(0.0, 0.0, 800.0, 720.0, Kind::Shape(Shape { fill, path, ..Default::default() })));
    let c = k.c(ACCENT);
    k.head(50.0, 60.0, 700.0, "I TRIED IT FOR 30 DAYS", 132.0, INK).leading(1.0).within(430.0).effect(Effect::Block(c));
    k.label(Rect, [54.0, 540.0, 420.0, 110.0], ACCENT, 0.0, "HONEST REVIEW", 44.0).turned(-2.0);
}];

const PODCAST: Pages = &[|k| {
    k.backdrop(Art::Contours, 1.0);
    k.art([240.0, 350.0, 600.0, 600.0], Art::Dan, Ellipse, 0.0);
    k.ring(Ellipse, [200.0, 310.0, 680.0, 680.0], 8.0, ACCENT, 0.0);
    k.head(60.0, 70.0, 960.0, "Night talk", 170.0, INK).mid();
    k.block([240.0, 890.0, 600.0, 120.0], ACCENT, 60.0);
    icon(k, 290.0, 922.0, 56.0, "Microphone", BG);
    k.say(360.0, 922.0, 440.0, "with Dan Uy", 44.0, BG).strong().mid();
}];

const GIVEAWAY: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SURFACE));
    k.art([0.0, 330.0, 1080.0, 750.0], Art::Gifts, Rect, 0.0);
    let c = k.c(BG);
    k.head(60.0, 60.0, 960.0, "GIVEAWAY", 176.0, ACCENT).mid().effect(Effect::Sticker(c)).within(230.0);
    k.say(60.0, 280.0, 960.0, "Win one of three gift boxes", 44.0, INK).mid();
    k.block([90.0, 880.0, 900.0, 140.0], BG, 70.0).shade(40.0, 12.0, 0.18);
    for (i, (ic, t)) in [("Heart", "Like"), ("Person", "Follow"), ("Message", "Tag a friend")].into_iter().enumerate() {
        let x = [150.0, 370.0, 630.0][i];
        icon(k, x, 922.0, 54.0, ic, ACCENT);
        k.say(x + 72.0, 924.0, 260.0, t, 40.0, INK).strong();
    }
}];

const BURGER_POST: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SECOND));
    let c = k.c(ACCENT);
    k.head(20.0, 40.0, 1040.0, "BIG BITE", 260.0, BG).mid().within(330.0).effect(Effect::Echo(c));
    flat(k, Ellipse, [140.0, 380.0, 800.0, 800.0], ACCENT);
    k.art([190.0, 430.0, 700.0, 700.0], Art::Burger, Ellipse, 0.0);
    k.label(Burst, [740.0, 300.0, 290.0, 290.0], BG, 0.0, "₱149", 72.0).turned(12.0);
    k.block([90.0, 1140.0, 900.0, 140.0], INK, 70.0);
    on(k, 90.0, 1180.0, 900.0, "Today from 11 am, while they last", 42.0, INK, false).mid().strong();
}];

const FITNESS_STORY: Pages = &[|k| {
    k.art([0.0, 780.0, 1080.0, 1140.0], Art::Dumbbell, Rect, 0.0);
    k.head(60.0, 160.0, 960.0, "NO MORE EXCUSES", 190.0, INK).leading(0.95);
    k.block([60.0, 1500.0, 960.0, 250.0], ACCENT, 0.0);
    on(k, 110.0, 1540.0, 860.0, "First month ₱499", 78.0, ACCENT, true);
    on(k, 110.0, 1650.0, 860.0, "Open 24 hours, no contract", 42.0, ACCENT, false);
}];

const RECIPE_POST: Pages = &[|k| {
    k.art([0.0, 0.0, 1080.0, 560.0], Art::Cake, Rect, 0.0);
    k.block([60.0, 470.0, 960.0, 820.0], BG, 50.0).shade(50.0, 16.0, 0.16);
    k.head(120.0, 520.0, 840.0, "Sunday cake", 100.0, INK);
    for (i, (ic, t)) in [("Clock", "45 min"), ("People", "8 slices"), ("Smile", "Easy")].into_iter().enumerate() {
        let x = 120.0 + i as f32 * 280.0;
        icon(k, x, 668.0, 44.0, ic, ACCENT);
        k.say(x + 60.0, 669.0, 210.0, t, 34.0, INK);
    }
    k.line([120.0, 750.0], [960.0, 750.0], 2.0, SURFACE);
    k.say(120.0, 790.0, 400.0, "You need", 36.0, ACCENT).strong();
    k.say(120.0, 850.0, 400.0, "4 eggs\n200 g sugar\n250 g flour\n100 g butter\n1 lemon", 34.0, INK).list(List::Bullets);
    k.say(540.0, 790.0, 420.0, "How it goes", 36.0, ACCENT).strong();
    k.say(540.0, 850.0, 420.0, "Beat eggs and sugar\nFold in the flour\nAdd butter and lemon\nBake at 180 °C", 34.0, INK).list(List::Numbers);
}];

const COVER_PHOTO: Pages = &[|k| {
    k.backdrop(Art::Mountains, 1.0);
    k.head(120.0, 170.0, 1400.0, "Out there since 2012", 132.0, INK).within(170.0);
    k.say(126.0, 340.0, 1000.0, "Guided hikes, small groups, big views", 42.0, INK).strong();
    k.label(Rect, [126.0, 440.0, 320.0, 84.0], ACCENT, 42.0, "Plan a trip", 34.0);
}];

const PROFILE_BANNER: Pages = &[|k| {
    k.backdrop(Art::Aurora, 0.8);
    k.head(620.0, 96.0, 900.0, "I help teams say less and mean more", 66.0, INK);
    k.say(624.0, 270.0, 880.0, "Writer and trainer   ·   www.example.com", 28.0, INK).faded(0.85);
}];

const EMAIL_HEADER: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SURFACE));
    k.art([760.0, 0.0, 440.0, 400.0], Art::Gifts, Rect, 0.0);
    k.tag(60.0, 74.0, 640.0, "FOR OUR REGULARS", 20.0, ACCENT);
    k.head(58.0, 112.0, 680.0, "A little something to say thanks", 66.0, INK);
    k.label(Rect, [60.0, 300.0, 220.0, 60.0], ACCENT, 30.0, "Open it", 26.0);
}];

const LOGO: Pages = &[
    |k| {
        flat(k, Ellipse, [170.0, 90.0, 660.0, 660.0], ACCENT);
        k.say(200.0, 112.0, 600.0, "HAND ROASTED · SMALL BATCHES ·", 58.0, BG).mid().strong().spacing(60.0).bent(0.86);
        icon(k, 380.0, 320.0, 240.0, "Coffee", BG);
        k.head(60.0, 790.0, 880.0, "Harbor Coffee", 100.0, INK).mid();
    },
    |k| {
        k.back = Fill::Solid(k.c(INK));
        flat(k, Leaf, [330.0, 230.0, 240.0, 240.0], ACCENT);
        flat(k, Leaf, [500.0, 330.0, 170.0, 170.0], SECOND).turned(90.0);
        on(k, 60.0, 560.0, 880.0, "GREENWAY", 120.0, INK, true).mid().spacing(120.0).within(160.0);
        on(k, 60.0, 720.0, 880.0, "FOOD · GARDEN · HOME", 32.0, INK, false).mid().spacing(300.0);
    },
];

// -------------------------------------------------------------------------------------------------------
// Print

fn dish(k: &mut Kit, x: f32, y: f32, w: f32, name: &str, note: &str, price: &str) {
    k.head(x, y, w - 150.0, name, 34.0, INK);
    k.head(x + w - 150.0, y, 150.0, price, 34.0, ACCENT).right();
    k.say(x, y + 46.0, w - 120.0, note, 24.0, QUIET);
}

const FINE_MENU: Pages = &[|k| {
    k.ring(Rect, [50.0, 50.0, 1140.0, 1654.0], 2.0, ACCENT, 0.0);
    k.ring(Rect, [64.0, 64.0, 1112.0, 1626.0], 1.0, ACCENT, 0.0);
    k.tag(120.0, 130.0, 1000.0, "DINNER", 24.0, ACCENT).mid().spacing(500.0);
    k.head(120.0, 170.0, 1000.0, "Regent", 170.0, INK).mid();
    k.line([540.0, 400.0], [700.0, 400.0], 2.0, ACCENT);
    for (s, (t, dishes)) in [("To begin", [("Kinilaw", "Tuna, coconut vinegar, green mango", "₱420"), ("Pumpkin soup", "Roasted seeds, ginger oil", "₱310")]), ("From the fire", [("Grilled sea bass", "Banana leaf, burnt butter", "₱890"), ("Beef cheek", "Eight hours, red wine, turnip", "₱980")]), ("To finish", [("Dark chocolate", "Sea salt, olive oil", "₱340"), ("Mango tart", "Warm, with calamansi cream", "₱360")])].into_iter().enumerate() {
        let y = 460.0 + s as f32 * 370.0;
        k.head(120.0, y, 1000.0, t, 52.0, ACCENT).mid().slanted();
        for (i, (n, d, p)) in dishes.into_iter().enumerate() {
            dish(k, 200.0, y + 100.0 + i as f32 * 115.0, 840.0, n, d, p);
        }
    }
    k.say(120.0, 1600.0, 1000.0, "Please tell us about allergies.", 24.0, QUIET).mid();
}];

const MENU_BOARD: Pages = &[|k| {
    k.back = Fill::Solid(k.c(INK));
    k.art([0.0, 0.0, 560.0, 1240.0], Art::Cup, Rect, 0.0);
    on(k, 640.0, 70.0, 1040.0, "Coffee & more", 124.0, INK, true);
    for (c, (t, list)) in [("Hot", [("Espresso", "80"), ("Americano", "95"), ("Cappuccino", "120"), ("Latte", "130"), ("Mocha", "145")]), ("Iced", [("Cold brew", "140"), ("Iced latte", "135"), ("Coconut latte", "155"), ("Lemon tea", "90"), ("Chocolate", "125")])].into_iter().enumerate() {
        let x = 640.0 + c as f32 * 540.0;
        k.label(Rect, [x, 290.0, 200.0, 76.0], ACCENT, 38.0, t, 38.0);
        for (i, (n, p)) in list.into_iter().enumerate() {
            let y = 410.0 + i as f32 * 118.0;
            on(k, x, y, 340.0, n, 44.0, INK, false);
            on(k, x + 340.0, y, 140.0, p, 44.0, INK, false).right().strong();
            k.line([x, y + 82.0], [x + 480.0, y + 82.0], 2.0, QUIET);
        }
    }
    on(k, 640.0, 1090.0, 1000.0, "Oat milk +20   ·   Extra shot +30", 36.0, INK, false).faded(0.8);
}];

const DEALS_FLYER: Pages = &[|k| {
    k.block([0.0, 0.0, 1240.0, 520.0], ACCENT, 0.0);
    k.art([740.0, 60.0, 440.0, 400.0], Art::Groceries, Rect, 40.0);
    on(k, 70.0, 70.0, 660.0, "MONDAY TO SUNDAY", 26.0, ACCENT, false).strong().spacing(180.0);
    on(k, 64.0, 120.0, 680.0, "Deals of the week", 136.0, ACCENT, true).leading(1.0);
    for (i, (n, u, p, old)) in [("Rice", "5 kg bag", "₱245", "₱289"), ("Eggs", "Tray of 30", "₱229", "₱255"), ("Mangoes", "Per kilo", "₱99", "₱130"), ("Coffee", "200 g", "₱149", "₱175"), ("Bangus", "Per kilo", "₱199", "₱230"), ("Dish soap", "1 liter", "₱89", "₱110")].into_iter().enumerate() {
        let (x, y) = (60.0 + (i % 3) as f32 * 380.0, 570.0 + (i / 3) as f32 * 480.0);
        k.block([x, y, 360.0, 456.0], SURFACE, 30.0);
        k.frame([x + 18.0, y + 18.0, 324.0, 180.0], Rect, 20.0);
        k.head(x + 24.0, y + 212.0, 320.0, n, 40.0, INK);
        k.say(x + 24.0, y + 262.0, 320.0, u, 24.0, QUIET);
        k.head(x + 22.0, y + 310.0, 240.0, p, 88.0, ACCENT).within(110.0);
        k.say(x + 250.0, y + 268.0, 90.0, old, 28.0, QUIET).struck().right();
    }
    k.block([0.0, 1554.0, 1240.0, 200.0], INK, 0.0);
    on(k, 70.0, 1594.0, 700.0, "Your neighborhood store", 48.0, INK, true);
    on(k, 70.0, 1660.0, 760.0, "Main Street 12   ·   open 7 am to 9 pm", 30.0, INK, false);
    k.shape(Rect, [1040.0, 1584.0, 140.0, 140.0], Fill::Solid([255; 3]), 14.0);
    k.code(1052.0, 1596.0, 116.0, "https://www.example.com", INK, false);
}];

const TRAVEL_POSTER: Pages = &[|k| {
    k.back = Fill::Solid(k.c(BG));
    k.art([110.0, 110.0, 1534.0, 1760.0], Art::Mountains, Rect, 0.0);
    k.head(110.0, 1900.0, 1534.0, "KITANGLAD", 250.0, INK).mid().spacing(40.0).within(320.0);
    k.line([110.0, 2230.0], [1644.0, 2230.0], 4.0, INK);
    k.say(110.0, 2260.0, 760.0, "Bukidnon, Philippines", 50.0, INK);
    k.say(884.0, 2260.0, 760.0, "2,899 m above the sea", 50.0, INK).right();
}];

const EXHIBITION: Pages = &[|k| {
    k.art([0.0, 0.0, 1754.0, 1500.0], Art::Bauhaus, Rect, 0.0);
    k.head(100.0, 1540.0, 1560.0, "Circle Square Line", 270.0, INK).leading(0.94).within(560.0);
    k.line([110.0, 2130.0], [1644.0, 2130.0], 8.0, INK);
    k.say(110.0, 2170.0, 700.0, "Early modern posters\nfrom 1919 to 1933", 48.0, INK);
    k.say(944.0, 2170.0, 700.0, "City gallery\nMay 3 to July 28", 48.0, INK).right();
}];

const CONCERT: Pages = &[|k| {
    k.backdrop(Art::Rings, 0.9);
    let c = k.c(ACCENT);
    k.head(90.0, 180.0, 1574.0, "ECHOES", 400.0, INK).mid().within(480.0).effect(Effect::Echo(c));
    k.tag(90.0, 110.0, 1574.0, "ELECTRONIC NIGHT", 60.0, SECOND).mid().spacing(400.0);
    k.block([130.0, 1910.0, 1494.0, 430.0], BG, 60.0).faded(0.86);
    k.head(200.0, 1960.0, 900.0, "Saturday\nNovember 7", 116.0, INK);
    k.say(1050.0, 1980.0, 510.0, "Harbor hall\nDoors 9 pm\n₱600 at the door", 54.0, INK).right();
}];

const ROLL_UP: Pages = &[|k| {
    k.art([0.0, 0.0, 850.0, 820.0], Art::Podium, Rect, 0.0);
    k.shape(Ellipse, [-250.0, 690.0, 1350.0, 420.0], Fill::Solid(k.c(BG)), 0.0);
    k.head(70.0, 800.0, 710.0, "Made here, made well", 122.0, INK).leading(1.0);
    for (i, (ic, t)) in [("Leaf", "Local ingredients"), ("Award", "Family recipe since 1987"), ("Truck", "Delivered to your door")].into_iter().enumerate() {
        let y = 1190.0 + i as f32 * 140.0;
        k.block([70.0, y, 100.0, 100.0], ACCENT, 50.0);
        icon(k, 97.0, y + 27.0, 46.0, ic, BG);
        k.say(200.0, y + 24.0, 600.0, t, 40.0, INK);
    }
    k.block([0.0, 1680.0, 850.0, 320.0], ACCENT, 0.0);
    k.shape(Rect, [70.0, 1740.0, 200.0, 200.0], Fill::Solid([255; 3]), 20.0);
    let code = k.code(88.0, 1758.0, 164.0, "https://www.example.com", INK, false);
    if let Kind::Shape(s) = &mut code.kind {
        s.fill = Fill::Solid([20, 20, 24]);
    }
    on(k, 310.0, 1766.0, 500.0, "Come and taste", 58.0, ACCENT, true);
    on(k, 310.0, 1850.0, 500.0, "www.example.com", 34.0, ACCENT, false);
}];

const SHELF_LABEL: Pages = &[|k| {
    k.block([0.0, 0.0, 900.0, 130.0], ACCENT, 0.0);
    on(k, 40.0, 30.0, 820.0, "SPECIAL PRICE", 60.0, ACCENT, true);
    k.head(40.0, 160.0, 560.0, "{Name}", 54.0, INK);
    k.say(40.0, 230.0, 560.0, "{Unit}", 32.0, QUIET);
    k.head(34.0, 300.0, 580.0, "{Price}", 190.0, ACCENT).within(240.0);
    k.say(40.0, 538.0, 560.0, "Before {Old price}", 28.0, QUIET);
    k.code(640.0, 330.0, 220.0, "https://www.example.com/{Code}", INK, false);
}];

const VOUCHER: Pages = &[|k| {
    k.art([1300.0, 0.0, 800.0, 900.0], Art::Gifts, Rect, 0.0);
    k.ring(Rect, [50.0, 50.0, 1200.0, 800.0], 3.0, ACCENT, 0.0);
    k.tag(120.0, 130.0, 1060.0, "GIFT VOUCHER", 34.0, ACCENT).spacing(400.0);
    k.head(112.0, 200.0, 1100.0, "₱1,000", 260.0, INK).within(320.0);
    k.say(120.0, 530.0, 500.0, "For", 30.0, QUIET);
    k.line([200.0, 566.0], [1180.0, 566.0], 2.0, QUIET);
    k.say(120.0, 630.0, 500.0, "From", 30.0, QUIET);
    k.line([220.0, 666.0], [1180.0, 666.0], 2.0, QUIET);
    k.say(120.0, 760.0, 1060.0, "Valid for one year in all stores. No. 000123", 28.0, QUIET);
}];

const LOYALTY: Pages = &[
    |k| {
        k.back = Fill::Solid(k.c(ACCENT));
        k.art([600.0, 0.0, 450.0, 600.0], Art::Cup, Rect, 0.0);
        on(k, 60.0, 110.0, 540.0, "Harbor Coffee", 92.0, ACCENT, true).leading(1.0);
        on(k, 64.0, 400.0, 500.0, "Every tenth cup is free.", 34.0, ACCENT, false);
    },
    |k| {
        k.say(60.0, 46.0, 930.0, "Collect ten stamps", 36.0, INK).strong();
        for i in 0..10 {
            let (x, y) = (60.0 + (i % 5) as f32 * 190.0, 130.0 + (i / 5) as f32 * 190.0);
            if i == 9 {
                k.label(Ellipse, [x, y, 170.0, 170.0], ACCENT, 0.0, "FREE", 40.0);
            } else {
                k.ring(Ellipse, [x, y, 170.0, 170.0], 4.0, ACCENT, 0.0);
                icon(k, x + 55.0, y + 55.0, 60.0, "Coffee", SURFACE);
            }
        }
        k.say(60.0, 526.0, 930.0, "Main Street 12   ·   www.example.com", 26.0, QUIET);
    },
];

const LUXE_CARD: Pages = &[
    |k| {
        k.art([0.0, 0.0, 1050.0, 600.0], Art::Marble, Rect, 0.0);
        k.block([150.0, 160.0, 750.0, 280.0], BG, 0.0).faded(0.92);
        k.head(100.0, 210.0, 850.0, "Arlette Cruz", 100.0, INK).mid();
        k.tag(100.0, 350.0, 850.0, "INTERIOR DESIGN", 26.0, ACCENT).mid().spacing(400.0);
    },
    |k| {
        k.back = Fill::Solid(k.c(SECOND));
        on(k, 80.0, 90.0, 600.0, "Arlette Cruz", 58.0, SECOND, true);
        on(k, 80.0, 170.0, 600.0, "Founder", 28.0, SECOND, false).faded(0.8);
        k.line([80.0, 260.0], [180.0, 260.0], 3.0, ACCENT);
        on(k, 80.0, 330.0, 640.0, "+63 900 000 0000\nhello@example.com\nwww.example.com", 30.0, SECOND, false).leading(1.6);
        k.shape(Rect, [770.0, 330.0, 200.0, 200.0], Fill::Solid([255; 3]), 10.0);
        k.code(786.0, 346.0, 168.0, "https://www.example.com", SECOND, true);
    },
];

const ID_BADGE: Pages = &[|k| {
    k.grad([0.0, 0.0, 638.0, 400.0], ACCENT, SECOND, 40.0, 0.0);
    k.shape(Rect, [259.0, 34.0, 120.0, 26.0], Fill::Solid([255; 3]), 13.0);
    on(k, 40.0, 90.0, 558.0, "Company name", 40.0, ACCENT, false).mid().strong();
    k.block([159.0, 180.0, 320.0, 320.0], BG, 160.0);
    k.art([173.0, 194.0, 292.0, 292.0], Art::Eva, Ellipse, 0.0);
    k.head(30.0, 530.0, 578.0, "{Name}", 66.0, INK).mid();
    k.say(30.0, 620.0, 578.0, "{Position}", 36.0, ACCENT).mid().strong();
    k.code(239.0, 720.0, 160.0, "ID {Number}", INK, false);
    k.say(30.0, 910.0, 578.0, "No. {Number}", 28.0, QUIET).mid();
    k.block([0.0, 980.0, 638.0, 32.0], ACCENT, 0.0);
}];

const PRODUCT_LABEL: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SURFACE));
    k.ring(Rect, [28.0, 28.0, 844.0, 544.0], 3.0, ACCENT, 24.0);
    sprig(k, 390.0, 60.0, 74.0);
    k.head(60.0, 190.0, 780.0, "Wild honey", 124.0, INK).mid();
    k.tag(60.0, 356.0, 780.0, "FROM THE HILLS OF BUKIDNON", 22.0, ACCENT).mid();
    k.line([380.0, 420.0], [520.0, 420.0], 2.5, SECOND);
    k.say(60.0, 446.0, 780.0, "350 g   ·   raw, unfiltered   ·   best before 12/2028", 24.0, QUIET).mid();
}];

const BOOKMARK: Pages = &[|k| {
    k.art([0.0, 0.0, 600.0, 1120.0], Art::Leaves, Rect, 0.0);
    k.head(60.0, 1180.0, 480.0, "One more chapter", 96.0, INK).leading(1.02);
    k.line([60.0, 1560.0], [160.0, 1560.0], 5.0, SECOND);
    k.say(60.0, 1600.0, 480.0, "City library\nopen until 8 pm", 34.0, QUIET);
}];

const SLIM_FLYER: Pages = &[|k| {
    k.art([0.0, 0.0, 1169.0, 1060.0], Art::Phone, Rect, 0.0);
    k.block([0.0, 1000.0, 1169.0, 1480.0], BG, 70.0);
    k.tag(100.0, 1090.0, 960.0, "NOW IN YOUR TOWN", 34.0, ACCENT);
    k.head(94.0, 1150.0, 980.0, "Shopping without the bags", 112.0, INK).leading(1.02);
    for (i, t) in ["Order from your phone", "Delivered in an hour", "Pay at the door"].into_iter().enumerate() {
        let y = 1560.0 + i as f32 * 120.0;
        icon(k, 100.0, y, 70.0, "Check circle", ACCENT);
        k.say(200.0, y + 6.0, 860.0, t, 50.0, INK);
    }
    k.block([100.0, 1980.0, 969.0, 380.0], ACCENT, 60.0);
    k.shape(Rect, [150.0, 2040.0, 260.0, 260.0], Fill::Solid([255; 3]), 24.0);
    k.code(172.0, 2062.0, 216.0, "https://www.example.com", INK, false);
    on(k, 460.0, 2060.0, 570.0, "₱100 off your first order", 66.0, ACCENT, true);
}];

// -------------------------------------------------------------------------------------------------------
// Cards and invitations

const WEDDING: Pages = &[
    |k| {
        k.back = Fill::Solid(k.c(SURFACE));
        k.shape(Arch, [110.0, 90.0, 860.0, 1170.0], Fill::Solid(k.c(BG)), 0.0);
        k.ring(Arch, [134.0, 114.0, 812.0, 1122.0], 2.5, SECOND, 0.0);
        for (x, y, s, r, role) in [(60.0, 60.0, 200.0, 0.0, ACCENT), (210.0, 30.0, 130.0, 90.0, SECOND), (820.0, 60.0, 200.0, 90.0, ACCENT), (740.0, 30.0, 130.0, 0.0, SECOND), (60.0, 1090.0, 190.0, 90.0, SECOND), (830.0, 1090.0, 190.0, 0.0, SECOND)] {
            flat(k, Leaf, [x, y, s, s], role).turned(r).faded(0.85);
        }
        k.tag(180.0, 350.0, 720.0, "TOGETHER WITH THEIR FAMILIES", 24.0, QUIET).mid();
        k.head(160.0, 420.0, 760.0, "Maria\n& Paolo", 190.0, INK).mid().leading(0.98).font("Gabriola").within(420.0);
        k.say(200.0, 850.0, 680.0, "invite you to celebrate their wedding", 34.0, QUIET).mid();
        k.head(200.0, 930.0, 680.0, "Saturday, June 20, 2026", 50.0, ACCENT).mid();
        k.say(200.0, 1020.0, 680.0, "three in the afternoon\nSan Agustin Church", 34.0, INK).mid();
    },
    |k| {
        k.ring(Rect, [50.0, 50.0, 980.0, 1250.0], 2.5, SECOND, 0.0);
        k.head(100.0, 130.0, 880.0, "The day", 110.0, INK).mid();
        for (i, (t, s)) in [("3 pm", "Ceremony"), ("4 pm", "Photos in the garden"), ("6 pm", "Dinner"), ("8 pm", "First dance")].into_iter().enumerate() {
            let y = 340.0 + i as f32 * 130.0;
            k.head(200.0, y, 200.0, t, 50.0, ACCENT).right();
            flat(k, Ellipse, [440.0, y + 24.0, 18.0, 18.0], SECOND);
            k.say(500.0, y + 8.0, 460.0, s, 40.0, INK);
        }
        k.say(140.0, 920.0, 800.0, "Please let us know by May 1", 36.0, QUIET).mid();
        k.code(440.0, 1010.0, 200.0, "https://www.example.com/rsvp", INK, true);
    },
];

const GALA: Pages = &[|k| {
    k.art([0.0, 0.0, 1080.0, 1350.0], Art::Bokeh, Rect, 0.0);
    k.block([110.0, 110.0, 860.0, 1130.0], BG, 0.0).faded(0.9);
    k.ring(Rect, [134.0, 134.0, 812.0, 1082.0], 2.5, ACCENT, 0.0);
    flat(k, Star4, [500.0, 200.0, 80.0, 80.0], ACCENT);
    k.tag(160.0, 330.0, 760.0, "ANNUAL CHARITY", 28.0, ACCENT).mid().spacing(400.0);
    k.head(160.0, 390.0, 760.0, "Winter Gala", 150.0, INK).mid().leading(1.0);
    k.line([460.0, 750.0], [620.0, 750.0], 2.5, ACCENT);
    k.say(200.0, 790.0, 680.0, "Friday, December 11, 2026\n7 in the evening\nGrand hotel ballroom", 38.0, INK).mid().leading(1.55);
    k.say(200.0, 1080.0, 680.0, "Black tie   ·   RSVP +63 900 000 0000", 28.0, QUIET).mid();
}];

const BIRTHDAY: Pages = &[|k| {
    k.art([900.0, 0.0, 900.0, 1200.0], Art::Balloons, Rect, 0.0);
    k.back = Fill::Solid(k.c(SURFACE));
    let c = k.c(SECOND);
    k.head(80.0, 200.0, 800.0, "Happy birthday!", 186.0, ACCENT).leading(1.0).effect(Effect::Echo(c)).within(480.0);
    k.say(90.0, 760.0, 740.0, "May your cake be big and your candles few.", 50.0, INK);
    k.say(90.0, 1040.0, 740.0, "With love,", 40.0, QUIET);
}];

const THANK_YOU: Pages = &[|k| {
    k.backdrop(Art::Paper, 1.0);
    k.block([300.0, 230.0, 1200.0, 740.0], BG, 40.0).shade(60.0, 20.0, 0.16);
    k.head(340.0, 330.0, 1120.0, "Thank you", 170.0, ACCENT).mid().font("Segoe Script").within(320.0);
    k.say(460.0, 690.0, 880.0, "for shopping with a small business. You made our day.", 46.0, INK).mid();
    icon(k, 865.0, 850.0, 70.0, "Heart", SECOND);
}];

const PARTY: Pages = &[|k| {
    k.art([0.0, 720.0, 1080.0, 630.0], Art::Cake, Rect, 0.0);
    k.shape(Blob, [-160.0, -220.0, 620.0, 560.0], Fill::Solid(k.c(SECOND)), 0.0);
    k.shape(Blob, [850.0, -190.0, 440.0, 420.0], Fill::Solid(k.c(ACCENT)), 0.0);
    k.head(80.0, 170.0, 920.0, "Leo turns six!", 170.0, INK).mid().leading(1.05).within(380.0);
    k.say(120.0, 560.0, 840.0, "Sunday, March 8   ·   2 pm   ·   at home", 40.0, INK).mid().strong();
    k.label(Rect, [300.0, 1190.0, 480.0, 100.0], ACCENT, 50.0, "Come hungry", 42.0);
}];

// -------------------------------------------------------------------------------------------------------
// Documents

fn section(k: &mut Kit, x: f32, y: f32, w: f32, t: &str) {
    k.tag(x, y, w, t, 22.0, ACCENT);
    k.line([x, y + 40.0], [x + w, y + 40.0], 2.0, SURFACE);
}

const RESUME: Pages = &[|k| {
    k.block([0.0, 0.0, 420.0, 1754.0], SURFACE, 0.0);
    k.art([70.0, 80.0, 280.0, 280.0], Art::Ana, Ellipse, 0.0);
    section(k, 60.0, 430.0, 300.0, "CONTACT");
    for (i, (ic, t)) in [("Phone", "+63 900 000 0000"), ("Mail", "ana@example.com"), ("Location", "Cagayan de Oro")].into_iter().enumerate() {
        let y = 494.0 + i as f32 * 48.0;
        icon(k, 60.0, y, 26.0, ic, ACCENT);
        k.say(98.0, y - 1.0, 290.0, t, 22.0, INK);
    }
    section(k, 60.0, 690.0, 300.0, "SKILLS");
    for (i, (t, v)) in [("Planning", 0.95), ("Leading a team", 0.85), ("Budget", 0.8), ("Languages", 0.6)].into_iter().enumerate() {
        let y = 754.0 + i as f32 * 74.0;
        k.say(60.0, y, 300.0, t, 22.0, INK);
        k.block([60.0, y + 38.0, 300.0, 10.0], BG, 5.0);
        k.block([60.0, y + 38.0, 300.0 * v, 10.0], ACCENT, 5.0);
    }
    section(k, 60.0, 1090.0, 300.0, "LANGUAGES");
    k.say(60.0, 1150.0, 300.0, "Filipino, first language\nEnglish, fluent\nBisaya, fluent", 22.0, INK).leading(1.7);
    k.head(490.0, 90.0, 680.0, "Ana Reyes", 104.0, INK);
    k.say(494.0, 220.0, 680.0, "Store manager", 36.0, ACCENT).strong();
    k.say(494.0, 290.0, 670.0, "Ten years in retail, from the counter to running three stores. I like clear plans, clean shelves and people who laugh at work.", 25.0, QUIET).leading(1.5);
    section(k, 494.0, 470.0, 676.0, "EXPERIENCE");
    for (i, (t, p, d)) in [("Area manager", "Name of the company, 2022 – today", "Led 46 people in three stores.\nCut food waste by a third."), ("Store manager", "Name of the company, 2018 – 2022", "Opened a store and made it the best of the region.\nTrained eleven shift leaders."), ("Cashier, then shift leader", "Name of the company, 2015 – 2018", "Worked the evening shift during college.")].into_iter().enumerate() {
        let y = 540.0 + i as f32 * 240.0;
        k.head(494.0, y, 676.0, t, 34.0, INK);
        k.say(494.0, y + 48.0, 676.0, p, 22.0, QUIET);
        k.say(494.0, y + 90.0, 676.0, d, 24.0, INK).list(List::Bullets);
    }
    section(k, 494.0, 1270.0, 676.0, "EDUCATION");
    k.head(494.0, 1336.0, 676.0, "Business administration", 34.0, INK);
    k.say(494.0, 1384.0, 676.0, "Name of the university, 2011 – 2015", 22.0, QUIET);
    section(k, 494.0, 1480.0, 676.0, "REFERENCES");
    k.say(494.0, 1540.0, 676.0, "Happy to send them when you ask.", 24.0, INK);
}];

const RESUME_BOLD: Pages = &[|k| {
    k.block([0.0, 0.0, 1240.0, 470.0], ACCENT, 0.0);
    on(k, 80.0, 90.0, 800.0, "Ben\nTorres", 160.0, ACCENT, true).leading(0.95);
    k.art([870.0, 100.0, 290.0, 370.0], Art::Ben, Rect, 0.0);
    k.say(80.0, 520.0, 1080.0, "Web developer who writes less code and tests more of it.", 44.0, INK);
    for (i, (t, s)) in [("Mail", "ben@example.com"), ("Phone", "+63 900 000 0000"), ("Web", "www.example.com")].into_iter().enumerate() {
        k.say(80.0 + i as f32 * 370.0, 680.0, 350.0, t, 22.0, QUIET);
        k.say(80.0 + i as f32 * 370.0, 712.0, 350.0, s, 26.0, INK).strong();
    }
    for (i, (y0, t, d)) in [("2023 – now", "Lead developer", "Moved a shop with 200,000 visitors to a new system in one night, without losing an order."), ("2019 – 2023", "Developer", "Built the booking pages of twelve hotels. Taught two interns who stayed."), ("2016 – 2019", "Junior developer", "Learned to read other people's code, which is most of the work.")].into_iter().enumerate() {
        let y = 810.0 + i as f32 * 220.0;
        k.line([80.0, y], [1160.0, y], 4.0, INK);
        k.say(80.0, y + 30.0, 260.0, y0, 26.0, QUIET);
        k.head(380.0, y + 22.0, 780.0, t, 40.0, INK);
        k.say(380.0, y + 86.0, 780.0, d, 27.0, INK);
    }
    k.line([80.0, 1470.0], [1160.0, 1470.0], 4.0, INK);
    k.say(80.0, 1500.0, 260.0, "Good with", 26.0, QUIET);
    for (i, t) in ["HTML", "CSS", "Rust", "SQL", "Linux"].into_iter().enumerate() {
        k.label(Rect, [380.0 + i as f32 * 157.0, 1496.0, 142.0, 58.0], SURFACE, 0.0, t, 26.0);
    }
}];

const INVOICE: Pages = &[|k| {
    k.block([80.0, 80.0, 90.0, 90.0], ACCENT, 26.0);
    icon(k, 103.0, 103.0, 44.0, "Layers", BG);
    k.head(196.0, 88.0, 500.0, "Company name", 36.0, INK);
    k.say(196.0, 136.0, 500.0, "Street 1, 9000 City", 22.0, QUIET);
    k.head(660.0, 74.0, 500.0, "Invoice", 88.0, INK).right();
    k.say(660.0, 184.0, 500.0, "No. 2026-0147", 26.0, ACCENT).right().strong();
    for (i, (t, s)) in [("Bill to", "Customer name\nStreet 2\n9000 City"), ("Date", "March 3, 2026"), ("Pay before", "March 17, 2026")].into_iter().enumerate() {
        let x = [80.0, 600.0, 900.0][i];
        k.say(x, 300.0, 280.0, t, 22.0, QUIET);
        k.say(x, 338.0, 280.0, s, 27.0, INK).strong();
    }
    k.table([80.0, 540.0, 1080.0, 520.0], &[&["What", "Pieces", "Price", "Total"], &["Design of a menu", "1", "₱4,500.00", "₱4,500.00"], &["Printing, A4, both sides", "200", "₱12.00", "₱2,400.00"], &["Table signs", "24", "₱85.00", "₱2,040.00"], &["Delivery", "1", "₱250.00", "₱250.00"]], 25.0);
    if let Some(Item { kind: Kind::Table(t), .. }) = k.items.last_mut() {
        t.columns = vec![2.4, 0.8, 1.2, 1.2];
    }
    for (i, (t, v)) in [("Sum", "₱9,190.00"), ("VAT 12%", "₱1,102.80")].into_iter().enumerate() {
        k.say(700.0, 1100.0 + i as f32 * 50.0, 200.0, t, 26.0, QUIET);
        k.say(900.0, 1100.0 + i as f32 * 50.0, 240.0, v, 26.0, INK).right();
    }
    k.block([680.0, 1220.0, 480.0, 100.0], ACCENT, 26.0);
    on(k, 710.0, 1246.0, 160.0, "Total", 34.0, ACCENT, true);
    on(k, 850.0, 1246.0, 284.0, "₱10,292.80", 34.0, ACCENT, true).right();
    k.block([80.0, 1420.0, 1080.0, 230.0], SURFACE, 30.0);
    k.say(120.0, 1452.0, 700.0, "How to pay", 26.0, INK).strong();
    k.say(120.0, 1500.0, 700.0, "Bank name, account 000-000-000\nPlease write the invoice number on the transfer.", 24.0, QUIET);
    k.code(970.0, 1450.0, 160.0, "Invoice 2026-0147", INK, false);
}];

const LETTERHEAD: Pages = &[|k| {
    k.grad([0.0, 0.0, 1240.0, 24.0], ACCENT, SECOND, 0.0, 0.0);
    k.head(110.0, 100.0, 600.0, "Company name", 46.0, INK);
    k.say(700.0, 100.0, 430.0, "Street 1, 9000 City\n+63 900 000 0000\nhello@example.com", 22.0, QUIET).right();
    k.say(110.0, 350.0, 500.0, "Customer name\nStreet 2\n9000 City", 26.0, INK);
    k.say(700.0, 350.0, 430.0, "March 3, 2026", 26.0, INK).right();
    k.say(110.0, 560.0, 1020.0, "Dear customer,", 28.0, INK);
    k.say(110.0, 630.0, 1020.0, "Write your letter here. The box grows with the text, and the lines at the top and bottom stay where they are.\n\nStart a new paragraph with Enter. A letter is easiest to read when it says in the first sentence what it is about, and in the last one what should happen next.\n\nKind regards,", 28.0, INK).leading(1.55);
    k.head(110.0, 1140.0, 600.0, "First Last", 60.0, ACCENT).font("Segoe Script");
    k.say(110.0, 1250.0, 600.0, "Position", 24.0, QUIET);
    k.line([110.0, 1620.0], [1130.0, 1620.0], 2.0, SURFACE);
    k.say(110.0, 1644.0, 1020.0, "www.example.com   ·   Registered in City, No. 000 000", 20.0, QUIET);
}];

const DIPLOMA: Pages = &[|k| {
    k.backdrop(Art::Contours, 0.6);
    k.block([90.0, 90.0, 1574.0, 1060.0], BG, 0.0);
    k.ring(Rect, [112.0, 112.0, 1530.0, 1016.0], 3.0, ACCENT, 0.0);
    k.tag(200.0, 200.0, 1354.0, "CERTIFICATE OF COMPLETION", 34.0, ACCENT).mid().spacing(360.0);
    k.say(200.0, 330.0, 1354.0, "This is to say that", 34.0, QUIET).mid();
    k.head(200.0, 390.0, 1354.0, "{Name}", 140.0, INK).mid();
    k.line([500.0, 580.0], [1254.0, 580.0], 2.0, ACCENT);
    k.say(350.0, 620.0, 1054.0, "has completed the course {Course} with great care and a good sense of humor.", 36.0, INK).mid();
    k.block([802.0, 800.0, 150.0, 150.0], ACCENT, 75.0);
    icon(k, 837.0, 835.0, 80.0, "Award", BG);
    for (x, n, t) in [(230.0, "{Date}", "Date"), (1144.0, "Eva Santos", "Teacher")] {
        k.head(x, 890.0, 380.0, n, 36.0, INK).mid();
        k.line([x, 950.0], [x + 380.0, 950.0], 2.0, QUIET);
        k.say(x, 964.0, 380.0, t, 26.0, QUIET).mid();
    }
}];

const NEWSLETTER: Pages = &[|k| {
    k.head(74.0, 60.0, 800.0, "The Corner", 118.0, INK);
    k.say(760.0, 100.0, 400.0, "Issue 12\nMarch 2026", 26.0, QUIET).right();
    k.line([80.0, 220.0], [1160.0, 220.0], 5.0, INK);
    k.art([80.0, 260.0, 1080.0, 500.0], Art::Sea, Rect, 0.0);
    k.tag(80.0, 800.0, 700.0, "NEWS FROM THE TEAM", 22.0, ACCENT);
    k.head(80.0, 840.0, 1080.0, "The store by the harbor opens in April", 74.0, INK);
    for (i, t) in ["After eight months of dust and paint, the doors open on April 4. The first hundred guests get a bag with bread, salt and a small plant for the window.", "The team has met every Monday since autumn. Eleven people are new, four came from the store next door, and one of them painted the fish on the wall."].into_iter().enumerate() {
        k.say(80.0 + i as f32 * 560.0, 1040.0, 520.0, t, 26.0, INK).leading(1.5);
    }
    k.block([80.0, 1360.0, 1080.0, 320.0], SURFACE, 0.0);
    for (i, (d, t)) in [("4", "Opening day"), ("12", "Tasting for members"), ("25", "Spring market")].into_iter().enumerate() {
        let x = 120.0 + i as f32 * 350.0;
        k.head(x, 1390.0, 300.0, d, 120.0, ACCENT);
        k.say(x, 1550.0, 300.0, "April", 24.0, QUIET);
        k.say(x, 1586.0, 310.0, t, 30.0, INK).strong();
    }
}];

const INFOGRAPHIC: Pages = &[|k| {
    k.block([0.0, 0.0, 1080.0, 640.0], ACCENT, 0.0);
    on(k, 80.0, 80.0, 700.0, "WHERE DOES IT GO?", 28.0, ACCENT, false).strong().spacing(200.0);
    on(k, 74.0, 140.0, 900.0, "One hour in a store", 160.0, ACCENT, true).leading(1.0);
    icon(k, 830.0, 420.0, 170.0, "Clock", BG);
    let parts = [("Serving people", 0.42, ACCENT), ("Filling shelves", 0.28, SECOND), ("Cleaning", 0.18, INK), ("Talking", 0.12, QUIET)];
    let mut from = 0.0;
    for (i, (t, share, role)) in parts.into_iter().enumerate() {
        let fill = Fill::Solid(k.c(role));
        k.push(Item::new(80.0, 740.0, 440.0, 440.0, Kind::Shape(Shape { fill, path: sector(from + 0.004, from + share - 0.004, 0.58), ..Default::default() })));
        from += share;
        let y = 780.0 + i as f32 * 100.0;
        k.block([590.0, y + 8.0, 36.0, 36.0], role, 18.0);
        k.say(650.0, y, 300.0, t, 36.0, INK);
        k.say(860.0, y, 140.0, &format!("{:.0}%", share * 100.0), 36.0, INK).right().strong();
    }
    k.block([0.0, 1290.0, 1080.0, 620.0], SURFACE, 0.0);
    k.head(80.0, 1340.0, 920.0, "Three stops of a tomato", 72.0, INK);
    k.line([150.0, 1590.0], [930.0, 1590.0], 6.0, ACCENT);
    for (i, (ic, t, s)) in [("Leaf", "Farm", "picked at 5 am"), ("Truck", "Road", "three hours"), ("Store", "Shelf", "here by 9 am")].into_iter().enumerate() {
        let x = 80.0 + i as f32 * 340.0;
        k.block([x + 50.0, 1520.0, 140.0, 140.0], ACCENT, 70.0);
        icon(k, x + 90.0, 1560.0, 60.0, ic, BG);
        k.head(x, 1690.0, 240.0, t, 48.0, INK).mid();
        k.say(x, 1756.0, 240.0, s, 30.0, QUIET).mid();
    }
    k.head(80.0, 1980.0, 920.0, "4 of 5 people compare prices", 72.0, INK);
    for i in 0..5 {
        icon(k, 80.0 + i as f32 * 190.0, 2190.0, 160.0, "Person", if i < 4 { ACCENT } else { SURFACE });
    }
    k.block([0.0, 2480.0, 1080.0, 220.0], INK, 0.0);
    on(k, 80.0, 2540.0, 920.0, "Source: our own count, spring 2026", 32.0, INK, false);
    on(k, 80.0, 2596.0, 920.0, "www.example.com", 32.0, INK, false).strong();
}];

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

const PLANNER: Pages = &[|k| {
    k.head(80.0, 60.0, 900.0, "My week", 110.0, INK);
    k.say(1200.0, 110.0, 474.0, "From ____________ to ____________", 28.0, QUIET).right();
    for (i, d) in DAYS.into_iter().enumerate() {
        let (x, y) = (80.0 + (i % 4) as f32 * 402.0, 240.0 + (i / 4) as f32 * 470.0);
        let role = if i > 4 { SECOND } else { ACCENT };
        k.block([x, y, 388.0, 450.0], SURFACE, 26.0);
        k.label(Rect, [x + 20.0, y + 20.0, 220.0, 56.0], role, 28.0, d, 26.0);
        for r in 0..5 {
            let y = y + 146.0 + r as f32 * 64.0;
            k.line([x + 24.0, y], [x + 364.0, y], 2.0, QUIET).faded(0.35);
        }
    }
    k.block([80.0 + 3.0 * 402.0, 710.0, 388.0, 450.0], ACCENT, 26.0);
    on(k, 1316.0, 736.0, 330.0, "Most important", 36.0, ACCENT, true);
}];

const CALENDAR: Pages = &[|k| {
    k.art([0.0, 0.0, 1754.0, 420.0], Art::Dunes, Rect, 0.0);
    k.head(80.0, 200.0, 900.0, "March", 190.0, BG);
    k.head(1200.0, 250.0, 474.0, "2026", 130.0, BG).right();
    for (i, d) in DAYS.into_iter().enumerate() {
        k.say(80.0 + i as f32 * 228.0, 450.0, 220.0, d, 26.0, if i > 4 { ACCENT } else { INK }).strong();
    }
    for d in 0..31 {
        let (c, r) = ((d + 6) % 7, (d + 6) / 7);
        let (x, y) = (80.0 + c as f32 * 228.0, 500.0 + r as f32 * 116.0);
        k.block([x, y, 220.0, 108.0], SURFACE, 14.0);
        k.head(x + 16.0, y + 10.0, 100.0, &(d + 1).to_string(), 34.0, if c > 4 { ACCENT } else { INK });
    }
}];

const CHECKLIST: Pages = &[|k| {
    k.block([0.0, 0.0, 1240.0, 360.0], ACCENT, 0.0);
    on(k, 90.0, 80.0, 900.0, "Opening checklist", 104.0, ACCENT, true);
    on(k, 94.0, 230.0, 900.0, "Name ________________    Date ____________", 30.0, ACCENT, false);
    for (s, (t, list)) in [("Before the doors open", ["Lights on, music low", "Floor dry and clean", "Fridges between 2 and 5 °C", "Bread and fruit in front"]), ("At the counter", ["Cash counted and signed", "Printer has paper", "Bags within reach", "New price signs up"]), ("Outside", ["Carts in line", "Entrance swept", "Open sign on", "Good morning!"])].into_iter().enumerate() {
        let y = 420.0 + s as f32 * 430.0;
        k.head(90.0, y, 1000.0, t, 46.0, INK);
        for (i, t) in list.into_iter().enumerate() {
            let y = y + 84.0 + i as f32 * 78.0;
            k.ring(Rect, [90.0, y, 46.0, 46.0], 4.0, ACCENT, 12.0);
            k.say(164.0, y + 1.0, 960.0, t, 32.0, INK);
            k.line([164.0, y + 60.0], [1150.0, y + 60.0], 2.0, SURFACE);
        }
    }
}];

const PROPOSAL: Pages = &[
    |k| {
        k.art([0.0, 0.0, 1240.0, 1040.0], Art::Spheres, Rect, 0.0);
        k.tag(100.0, 1110.0, 1000.0, "PROPOSAL", 26.0, ACCENT).spacing(400.0);
        k.head(94.0, 1160.0, 1050.0, "A new home for your brand", 128.0, INK).leading(1.0);
        k.line([100.0, 1500.0], [1140.0, 1500.0], 2.0, QUIET);
        k.say(100.0, 1530.0, 500.0, "For\nCustomer name", 28.0, INK);
        k.say(640.0, 1530.0, 500.0, "From\nYour company, March 2026", 28.0, INK).right();
    },
    |k| {
        k.head(100.0, 110.0, 1000.0, "What we will do", 84.0, INK);
        k.say(100.0, 240.0, 1040.0, "In twelve weeks we go from first talks to a finished shop. You will always know what happens next, and you can stop after each step.", 30.0, QUIET).leading(1.5);
        for (i, (t, w, s)) in [("Listen", "Weeks 1–2", "Talks with you, your team and ten customers."), ("Design", "Weeks 3–7", "Two directions, one choice, all the details."), ("Build", "Weeks 8–11", "Everything ready to print, paint and publish."), ("Open", "Week 12", "We are there on the first day.")].into_iter().enumerate() {
            let y = 480.0 + i as f32 * 280.0;
            k.block([100.0, y, 1040.0, 250.0], SURFACE, 34.0);
            k.head(140.0, y + 40.0, 160.0, &(i + 1).to_string(), 140.0, ACCENT).leading(1.0);
            k.head(330.0, y + 50.0, 500.0, t, 52.0, INK);
            k.say(840.0, y + 62.0, 260.0, w, 28.0, ACCENT).right().strong();
            k.say(330.0, y + 128.0, 740.0, s, 30.0, INK);
        }
    },
    |k| {
        k.head(100.0, 110.0, 1000.0, "What it costs", 84.0, INK);
        k.table([100.0, 280.0, 1040.0, 520.0], &[&["Step", "Days", "Price"], &["Listen", "4", "₱40,000"], &["Design", "18", "₱180,000"], &["Build", "14", "₱140,000"], &["Open", "2", "₱20,000"]], 32.0);
        k.block([100.0, 850.0, 1040.0, 180.0], ACCENT, 34.0);
        on(k, 150.0, 898.0, 400.0, "Together", 56.0, ACCENT, true);
        on(k, 600.0, 884.0, 490.0, "₱380,000", 84.0, ACCENT, true).right();
        k.say(100.0, 1080.0, 1040.0, "Half at the start, half on the opening day. The offer is good for thirty days.", 28.0, QUIET);
        for (x, t) in [(100.0, "Customer"), (660.0, "Your company")] {
            k.line([x, 1480.0], [x + 480.0, 1480.0], 2.0, INK);
            k.say(x, 1496.0, 480.0, t, 26.0, QUIET);
        }
    },
];

const REPORT_COVER: Pages = &[|k| {
    k.back = Fill::Solid(k.c(INK));
    k.art([420.0, 0.0, 820.0, 1180.0], Art::City, Rect, 0.0);
    k.block([0.0, 1020.0, 860.0, 734.0], ACCENT, 0.0);
    on(k, 90.0, 1110.0, 700.0, "Annual report", 132.0, ACCENT, true).leading(0.98);
    on(k, 96.0, 1420.0, 680.0, "Facts, figures and what they mean", 34.0, ACCENT, false);
    on(k, 60.0, 80.0, 340.0, "20\n26", 260.0, INK, true).leading(0.9);
    on(k, 900.0, 1660.0, 280.0, "Company name", 28.0, INK, false).right();
}];

const DASHBOARD: Pages = &[|k| {
    k.back = Fill::Solid(k.c(SURFACE));
    k.head(80.0, 60.0, 900.0, "Monthly dashboard", 70.0, INK);
    k.label(Rect, [1600.0, 72.0, 240.0, 66.0], BG, 33.0, "March 2026", 28.0);
    for (i, (ic, t, n, c)) in [("Peso", "Sales", "₱2.4 M", "+12%"), ("Shopping cart", "Orders", "8,130", "+7%"), ("People", "New customers", "642", "+21%"), ("Truck", "On time", "97%", "+1%")].into_iter().enumerate() {
        let x = 80.0 + i as f32 * 445.0;
        k.block([x, 190.0, 425.0, 220.0], BG, 30.0);
        k.block([x + 30.0, 220.0, 64.0, 64.0], if i % 2 == 0 { ACCENT } else { SECOND }, 20.0);
        icon(k, x + 46.0, 236.0, 32.0, ic, BG);
        k.say(x + 112.0, 234.0, 280.0, t, 28.0, QUIET);
        k.head(x + 30.0, 304.0, 260.0, n, 62.0, INK);
        k.say(x + 270.0, 330.0, 125.0, c, 30.0, ACCENT).right().strong();
    }
    k.block([80.0, 440.0, 1130.0, 560.0], BG, 30.0);
    k.say(120.0, 470.0, 600.0, "Sales by week", 30.0, INK).strong();
    k.chart([110.0, 520.0, 1070.0, 460.0], ChartKind::Line, &["1", "2", "3", "4", "5", "6", "7", "8"], &[("This year", &[42.0, 48.0, 45.0, 56.0, 61.0, 58.0, 70.0, 78.0]), ("Last year", &[38.0, 41.0, 40.0, 44.0, 50.0, 49.0, 55.0, 60.0])], 22.0);
    k.block([1240.0, 440.0, 600.0, 560.0], BG, 30.0);
    k.say(1280.0, 470.0, 500.0, "Goal of the quarter", 30.0, INK).strong();
    dial(k, [1385.0, 550.0, 310.0, 310.0], 0.78, ACCENT, SURFACE, 0.76);
    k.head(1385.0, 656.0, 310.0, "78%", 80.0, INK).mid();
    k.say(1280.0, 900.0, 520.0, "₱6.2 M of ₱8 M", 32.0, QUIET).mid();
}];

/// Every design of this file.
pub(super) fn templates() -> Vec<Template> {
    let t = |name, group, words, look, size, pages| Template { name, group, words, source: Source::Pages(look, size, pages) };
    let (deck, social, print, cards, papers) = ("Presentations", "Social media", "Print", "Cards", "Documents");
    vec![
        t("Aurora keynote", deck, "dark tech conference launch startup", AURORA, 0, AURORA_PAGES),
        t("Maison brand book", deck, "luxury elegant fashion beauty minimal", MAISON, 0, MAISON_PAGES),
        t("Atlas investor pitch", deck, "business startup funding finance", ATLAS, 0, ATLAS_PAGES),
        t("Solstice annual report", deck, "business finance results year", SOLSTICE, 0, SOLSTICE_PAGES),
        t("Noir portfolio", deck, "dark creative designer work bold", NOIR, 0, NOIR_PAGES),
        t("Botanica wellness", deck, "health spa yoga nature calm", BOTANICA, 0, BOTANICA_PAGES),
        t("Neon drop", deck, "product launch party dark night fashion", NEON, 0, NEON_PAGES),
        t("Studio review", deck, "swiss geometric design architecture minimal", STUDIO, 0, STUDIO_PAGES),
        t("Market day", deck, "retail store shop grocery meeting sales", FIESTA, 0, FIESTA_PAGES),
        t("Classroom", deck, "school education lesson teacher kids", CLASSROOM, 0, CLASSROOM_PAGES),
        t("Dashboard", deck, "business numbers kpi report charts", ATLAS, 0, DASHBOARD),
        t("Product launch", social, "beauty cosmetics new post", MAISON, 6, LAUNCH_POST),
        t("Quote", social, "saying motivation post", AURORA, 6, QUOTE_POST),
        t("Customer review", social, "testimonial stars post", FIESTA, 6, REVIEW_POST),
        t("Tips carousel", social, "swipe slides post how to", FIESTA, 7, TIPS_CAROUSEL),
        t("Flash sale story", social, "discount neon offer", NEON, 8, FLASH_STORY),
        t("Sunset event story", social, "concert party invitation", SOLSTICE, 8, EVENT_STORY),
        t("Coffee morning", social, "cafe drink free offer post", 12, 7, COFFEE_POST),
        t("Home for sale", social, "real estate house property post", ATLAS, 6, HOUSE_POST),
        t("We are hiring", social, "job work vacancy post", ATLAS, 7, HIRING_POST),
        t("Video thumbnail", social, "youtube review bold", NOIR, 10, THUMBNAIL),
        t("Podcast cover", social, "audio show music", 8, 6, PODCAST),
        t("Giveaway", social, "win gift contest post", ROSE, 6, GIVEAWAY),
        t("Big bite", social, "food burger restaurant post", 3, 7, BURGER_POST),
        t("Gym story", social, "fitness sport health", NOIR, 8, FITNESS_STORY),
        t("Recipe", social, "food cake cooking post", ROSE, 7, RECIPE_POST),
        t("Mountain cover", social, "travel cover photo banner", SOLSTICE, 9, COVER_PHOTO),
        t("Profile banner", social, "header cover linkedin", AURORA, 22, PROFILE_BANNER),
        t("Email header", social, "newsletter mail banner", ROSE, 23, EMAIL_HEADER),
        t("Logos", social, "brand mark sign round", BOTANICA, 25, LOGO),
        t("Deals flyer", print, "retail store grocery prices leaflet", FIESTA, 2, DEALS_FLYER),
        t("Shelf label", print, "price tag sign retail list bulk", FIESTA, 17, SHELF_LABEL),
        t("Fine dining menu", print, "restaurant food elegant dark", REGENT, 2, FINE_MENU),
        t("Coffee menu board", print, "cafe drinks prices", 12, 3, MENU_BOARD),
        t("Travel poster", print, "mountain landscape art", SOLSTICE, 5, TRAVEL_POSTER),
        t("Exhibition poster", print, "museum art geometric", STUDIO, 5, EXHIBITION),
        t("Concert poster", print, "music event dark night", AURORA, 5, CONCERT),
        t("Roll-up", print, "banner stand fair sign", MAISON, 20, ROLL_UP),
        t("Slim flyer", print, "leaflet app delivery", ATLAS, 14, SLIM_FLYER),
        t("Product label", print, "sticker packaging jar honey", BOTANICA, 17, PRODUCT_LABEL),
        t("Bookmark", print, "book library reading", BOTANICA, 19, BOOKMARK),
        t("Wedding invitation", cards, "love marriage elegant", ROSE, 7, WEDDING),
        t("Gala invitation", cards, "event elegant dark gold charity", REGENT, 7, GALA),
        t("Birthday card", cards, "party balloons greeting", FIESTA, 15, BIRTHDAY),
        t("Kids party", cards, "birthday invitation cake", CLASSROOM, 7, PARTY),
        t("Thank you card", cards, "greeting small business", ROSE, 15, THANK_YOU),
        t("Gift voucher", cards, "coupon present certificate", MAISON, 16, VOUCHER),
        t("Loyalty card", cards, "stamps coffee free", 12, 11, LOYALTY),
        t("Marble business card", cards, "luxury elegant contact", MAISON, 11, LUXE_CARD),
        t("ID badge", cards, "staff employee name list bulk", ATLAS, 18, ID_BADGE),
        t("Résumé", papers, "resume cv job", ATLAS, 2, RESUME),
        t("Bold résumé", papers, "resume cv job", STUDIO, 2, RESUME_BOLD),
        t("Proposal", papers, "offer quote business project", MAISON, 2, PROPOSAL),
        t("Report cover", papers, "title page business", 5, 2, REPORT_COVER),
        t("Invoice", papers, "bill payment business", 0, 2, INVOICE),
        t("Letterhead", papers, "letter company paper", ATLAS, 2, LETTERHEAD),
        t("Diploma", papers, "certificate award course list bulk", REGENT, 3, DIPLOMA),
        t("Newsletter", papers, "news magazine article", SOLSTICE, 2, NEWSLETTER),
        t("Infographic", papers, "data numbers chart", FIESTA, 21, INFOGRAPHIC),
        t("Weekly planner", papers, "week plan schedule", CLASSROOM, 3, PLANNER),
        t("Monthly calendar", papers, "month dates year", SOLSTICE, 3, CALENDAR),
        t("Checklist", papers, "tasks list store opening", BOTANICA, 2, CHECKLIST),
    ]
}
