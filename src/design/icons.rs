//! Icons for slides, after the Lucide icon set (ISC License, Copyright (c) Lucide Contributors).

use std::sync::OnceLock;

use super::P;
use crate::ui::icons::{Icon, paths};

enum Source {
    App(Icon),
    Own(&'static [&'static str]),
}
use Source::{App, Own};

/// Name, words it is also found by, outline.
const ICONS: &[(&str, &str, Source)] = &[
    ("Check", "yes done tick", Own(&["M20 6 9 17l-5-5"])),
    ("Check circle", "yes done tick ok", Own(&["@c 12 12 10", "m9 12 2 2 4-4"])),
    ("Cross", "no close wrong", Own(&["M18 6 6 18", "m6 6 12 12"])),
    ("Cross circle", "no wrong", Own(&["@c 12 12 10", "m15 9-6 6", "m9 9 6 6"])),
    ("Plus", "add", Own(&["M5 12h14", "M12 5v14"])),
    ("Arrow right", "next", Own(&["M5 12h14", "m12 5 7 7-7 7"])),
    ("Arrow left", "back", Own(&["M19 12H5", "m12 19-7-7 7-7"])),
    ("Arrow up", "", Own(&["M12 19V5", "m5 12 7-7 7 7"])),
    ("Arrow down", "", Own(&["M12 5v14", "m19 12-7 7-7-7"])),
    ("Star", "favourite rating", App(Icon::Star)),
    ("Heart", "love like", Own(&["M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"])),
    ("Thumbs up", "like good", Own(&["M7 10v12", "M15 5.88 14 10h5.83a2 2 0 0 1 1.92 2.56l-2.33 8A2 2 0 0 1 17.5 22H4a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2h2.76a2 2 0 0 0 1.79-1.11L12 2a3.13 3.13 0 0 1 3 3.88Z"])),
    ("Smile", "happy face customer", Own(&["@c 12 12 10", "M8 14c1 1.4 2.4 2 4 2c1.6 0 3-.6 4-2", "M9 9h.01", "M15 9h.01"])),
    ("Person", "user customer profile", Own(&["M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2", "@c 12 7 4"])),
    ("People", "users team group customers", Own(&["M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2", "@c 9 7 4", "M22 21v-2a4 4 0 0 0-3-3.87", "M16 3.13a4 4 0 0 1 0 7.75"])),
    ("Phone", "call contact", Own(&["M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72 12.84 12.84 0 0 0 .7 2.81 2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45 12.84 12.84 0 0 0 2.81.7A2 2 0 0 1 22 16.92z"])),
    ("Mail", "email contact letter", Own(&["@r 2 4 20 16 2", "m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7"])),
    ("Message", "chat comment", Own(&["M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"])),
    ("Location", "map pin place address", Own(&["M20 10c0 6-8 12-8 12C12 22 4 16 4 10a8 8 0 0 1 16 0Z", "@c 12 10 3"])),
    ("Calendar", "date event", Own(&["@r 3 4 18 18 2", "M16 2v4", "M8 2v4", "M3 10h18"])),
    ("Clock", "time hours", Own(&["@c 12 12 10", "M12 6v6l4 2"])),
    ("Bell", "alert notice", Own(&["M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3C3 17 6 15 6 8", "M10.3 21a1.94 1.94 0 0 0 3.4 0"])),
    ("Flag", "goal milestone", Own(&["M5 22V3h15l-3 5 3 5H5"])),
    ("Target", "goal aim", Own(&["@c 12 12 10", "@c 12 12 6", "@c 12 12 2"])),
    ("Trophy", "win award best", Own(&["M6 9H4.5a2.5 2.5 0 0 1 0-5H6", "M18 9h1.5a2.5 2.5 0 0 0 0-5H18", "M4 22h16", "M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22", "M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22", "M18 2H6v7a6 6 0 0 0 12 0V2Z"])),
    ("Award", "medal certificate", Own(&["@c 12 8 6", "M15.477 12.89 17 22l-5-3-5 3 1.523-9.11"])),
    ("Idea", "light bulb", Own(&["M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5", "M9 18h6", "M10 22h4"])),
    ("Lightning", "zap power fast energy", Own(&["M13 2 3 14h9l-1 8 10-12h-9l1-8z"])),
    ("Rocket", "launch start", Own(&["M4.5 16.5c-1.5 1.26-2 5-2 5C2.5 21.5 6.24 21 7.5 19.5c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09z", "m12 15-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2z", "M9 12H4C4 12 4.55 8.97 6 8c1.62-1.08 5 0 5 0", "M12 15v5C12 20 15.03 19.45 16 18c1.08-1.62 0-5 0-5"])),
    ("Growth", "trend up increase sales", Own(&["M22 7 13.5 15.5l-5-5L2 17", "M16 7h6v6"])),
    ("Decline", "trend down decrease", Own(&["M22 17 13.5 8.5l-5 5L2 7", "M16 17h6v-6"])),
    ("Bar chart", "statistics report", Own(&["M3 3v16a2 2 0 0 0 2 2h16", "M18 17V9", "M13 17V5", "M8 17v-3"])),
    ("Pie chart", "statistics share", Own(&["M21.21 15.89A10 10 0 1 1 8 2.83", "M22 12A10 10 0 0 0 12 2v10z"])),
    ("Store", "shop branch market", Own(&["M4 11v9a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-9", "M5 3h14l3 5a3 3 0 0 1-5 2a3 3 0 0 1-5 0a3 3 0 0 1-5 0a3 3 0 0 1-5-2Z", "M9 21v-6h6v6"])),
    ("Shopping cart", "buy shop basket", Own(&["@c 8 21 1", "@c 19 21 1", "M2.05 2.05h2l2.66 12.42a2 2 0 0 0 2 1.58h9.78a2 2 0 0 0 1.95-1.57l1.65-7.43H5.12"])),
    ("Shopping bag", "buy shop", Own(&["M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4Z", "M3 6h18", "M16 10a4 4 0 0 1-8 0"])),
    ("Price tag", "sale label", Own(&["M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z", "M7.5 7.5h.01"])),
    ("Percent", "discount sale", Own(&["M19 5 5 19", "@c 6.5 6.5 2.5", "@c 17.5 17.5 2.5"])),
    ("Peso", "money price currency", Own(&["M20 11H4", "M20 7H4", "M7 21V4a1 1 0 0 1 1-1h4a1 1 0 0 1 0 12H7"])),
    ("Dollar", "money price currency", Own(&["M12 2v20", "M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6"])),
    ("Card", "credit payment", Own(&["@r 2 5 20 14 2", "M2 10h20"])),
    ("Gift", "present promo", Own(&["@r 3 8 18 4 1", "M12 8v13", "M19 12v7a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-7", "M12 8H7.5a2.5 2.5 0 0 1 0-5C10 3 11.5 5 12 8", "M12 8h4.5a2.5 2.5 0 0 0 0-5C14 3 12.5 5 12 8"])),
    ("Truck", "delivery shipping", Own(&["M14 18V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v11a1 1 0 0 0 1 1h2", "M15 18H9", "M19 18h2a1 1 0 0 0 1-1v-3.65a1 1 0 0 0-.22-.624l-3.48-4.35A1 1 0 0 0 17.52 8H14", "@c 17 18 2", "@c 7 18 2"])),
    ("Box", "package product stock", Own(&["M21 8v8a2 2 0 0 1-1 1.73l-7 4a2 2 0 0 1-2 0l-7-4A2 2 0 0 1 3 16V8a2 2 0 0 1 1-1.73l7-4a2 2 0 0 1 2 0l7 4A2 2 0 0 1 21 8Z", "m3.3 7 8.7 5 8.7-5", "M12 22V12"])),
    ("Building", "office company", Own(&["@r 4 2 16 20 2", "M9 22v-4h6v4", "M8 6h.01", "M16 6h.01", "M12 6h.01", "M12 10h.01", "M12 14h.01", "M16 10h.01", "M16 14h.01", "M8 10h.01", "M8 14h.01"])),
    ("Briefcase", "work business", Own(&["@r 2 7 20 14 2", "M16 21V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16"])),
    ("Globe", "world web internet", Own(&["@c 12 12 10", "M2 12h20", "M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"])),
    ("Wi-Fi", "internet network", Own(&["M12 20h.01", "M2 8.82a15 15 0 0 1 20 0", "M5 12.859a10 10 0 0 1 14 0", "M8.5 16.429a5 5 0 0 1 7 0"])),
    ("Monitor", "computer screen", Own(&["@r 2 3 20 14 2", "M8 21h8", "M12 17v4"])),
    ("Laptop", "computer", Own(&["@r 4 4 16 11 2", "M2 19h20"])),
    ("Smartphone", "mobile phone", Own(&["@r 5 2 14 20 2", "M12 18h.01"])),
    ("Printer", "print", Own(&["M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2", "M6 9V3a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v6", "@r 6 14 12 8 1"])),
    ("Camera", "photo", Own(&["M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z", "@c 12 13 3"])),
    ("Picture", "image photo", App(Icon::Image)),
    ("Music", "song sound", Own(&["M9 18V5l12-2v13", "@c 6 18 3", "@c 18 16 3"])),
    ("Microphone", "voice sound", Own(&["@r 9 2 6 13 3", "M19 10v2a7 7 0 0 1-14 0v-2", "M12 19v3"])),
    ("Play", "video start", Own(&["M6 3l14 9-14 9z"])),
    ("Link", "chain web", Own(&["M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71", "M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"])),
    ("Lock", "secure private", App(Icon::Lock)),
    ("Key", "access password", Own(&["@c 7.5 15.5 5.5", "m21 2-9.6 9.6", "m15.5 7.5 3 3L22 7l-3-3"])),
    ("Shield", "secure safe", App(Icon::Shield)),
    ("Home", "house", Own(&["M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1Z", "M9 21v-8h6v8"])),
    ("Settings", "gear", App(Icon::Settings)),
    ("Search", "find", App(Icon::Search)),
    ("Document", "file paper", App(Icon::FileText)),
    ("Folder", "files", App(Icon::FolderOpen)),
    ("Pencil", "write edit", App(Icon::Pencil)),
    ("Book", "read learn", Own(&["M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20"])),
    ("Graduation", "school learn student", Own(&["M22 10 12 5 2 10l10 5 10-5z", "M6 12v5c3 3 9 3 12 0v-5", "M22 10v6"])),
    ("Coffee", "drink cup break", Own(&["M17 8h1a4 4 0 1 1 0 8h-1", "M3 8h14v9a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4Z", "M6 2v2", "M10 2v2", "M14 2v2"])),
    ("Food", "restaurant eat utensils", Own(&["M3 2v7c0 1.1.9 2 2 2h4a2 2 0 0 0 2-2V2", "M7 2v20", "M21 15V2a5 5 0 0 0-5 5v6c0 1.1.9 2 2 2h3Zm0 0v7"])),
    ("Leaf", "nature green eco", Own(&["M11 20A7 7 0 0 1 9.8 6.1C15.5 5 17 4.48 19 2c1 2 2 4.18 2 8 0 5.5-4.78 10-10 10Z", "M2 21c0-3 1.85-5.36 5.08-6C9.5 14.52 12 13 13 12"])),
    ("Drop", "water rain", Own(&["M12 22a7 7 0 0 0 7-7c0-2-1-3.9-3-5.5c-2-1.6-3.5-4-4-6.5c-.5 2.5-2 4.9-4 6.5C6 11.1 5 13 5 15a7 7 0 0 0 7 7z"])),
    ("Fire", "hot flame", Own(&["M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"])),
    ("Sun", "day weather", App(Icon::Sun)),
    ("Moon", "night", App(Icon::Moon)),
    ("Cloud", "weather", Own(&["M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"])),
    ("Info", "help about", App(Icon::Info)),
    ("Warning", "alert caution", App(Icon::Alert)),
    ("Magic", "wand", App(Icon::Wand)),
    ("Layers", "stack", App(Icon::Layers)),
];

pub type Lines = Vec<(Vec<P>, bool)>;

/// All icons: name, search words, lines on a 24 × 24 grid.
pub fn all() -> &'static [(&'static str, &'static str, Lines)] {
    static ALL: OnceLock<Vec<(&'static str, &'static str, Lines)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let lines = |o: &[paths::Outline]| -> Lines { o.iter().map(|l| (l.points.iter().map(|p| [p.0, p.1]).collect(), l.closed)).collect() };
        ICONS
            .iter()
            .map(|(name, words, source)| {
                let found = match source {
                    App(icon) => lines(paths::outlines(*icon)),
                    Own(parts) => parts.iter().flat_map(|p| lines(&paths::parse(p))).collect(),
                };
                (*name, *words, found)
            })
            .collect()
    })
}

pub fn find(name: &str) -> &'static Lines {
    let all = all();
    &all.iter().find(|i| i.0 == name).unwrap_or(&all[0]).2
}
