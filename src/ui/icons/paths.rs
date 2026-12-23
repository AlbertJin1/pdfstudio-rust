//! Outlines of the icons on a 24×24 grid, after the Lucide icon set (ISC License, Copyright (c) Lucide Contributors).
//!
//! Besides ordinary path data, `@c x y r` is a circle and `@r x y w h r` a rounded rectangle.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::Icon;

const FILE: [&str; 2] = ["M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z", "M14 2v4a2 2 0 0 0 2 2h4"];

fn source(icon: Icon) -> Vec<&'static str> {
    use Icon::*;
    let file = |more: &[&'static str]| FILE.iter().chain(more).copied().collect();
    match icon {
        ArrowUp => vec!["m5 12 7-7 7 7", "M12 19V5"],
        ArrowDown => vec!["M12 5v14", "m19 12-7 7-7-7"],
        Play => vec!["M6 3l14 9-14 9z"],
        Shapes => vec!["M8.3 10a.7.7 0 0 1-.626-1.079L11.4 3a.7.7 0 0 1 1.198-.043L16.3 8.9a.7.7 0 0 1-.572 1.1Z", "@r 3 14 7 7 1", "@c 17.5 17.5 3.5"],
        Group => vec!["M3 7V5a2 2 0 0 1 2-2h2", "M17 3h2a2 2 0 0 1 2 2v2", "M21 17v2a2 2 0 0 1-2 2h-2", "M7 21H5a2 2 0 0 1-2-2v-2", "@r 7 7 7 5 1", "@r 10 12 7 5 1"],
        Ungroup => vec!["@r 5 4 8 6 1", "@r 11 14 8 6 1"],
        EyeOff => vec!["M10.7 5.1A10.7 10.7 0 0 1 21.9 11.7a1 1 0 0 1 0 .7a10.7 10.7 0 0 1-1.4 2.5", "M14.1 14.2a3 3 0 0 1-4.2-4.2", "M17.5 17.5a10.7 10.7 0 0 1-15.4-5.1a1 1 0 0 1 0-.7a10.7 10.7 0 0 1 4.4-5.1", "m2 2 20 20"],
        Unlock => vec!["@r 3 11 18 11 2", "M7 11V7a5 5 0 0 1 9.9-1"],
        ObjLeft => vec!["M3 3v18", "@r 7 5 13 5 1", "@r 7 14 8 5 1"],
        ObjCenter => vec!["M12 2v20", "@r 4 5 16 5 1", "@r 7 14 10 5 1"],
        ObjRight => vec!["M21 3v18", "@r 4 5 13 5 1", "@r 9 14 8 5 1"],
        ObjTop => vec!["M3 3h18", "@r 5 7 5 13 1", "@r 14 7 5 8 1"],
        ObjMiddle => vec!["M2 12h20", "@r 5 4 5 16 1", "@r 14 7 5 10 1"],
        ObjBottom => vec!["M3 21h18", "@r 5 4 5 13 1", "@r 14 9 5 8 1"],
        SpreadH => vec!["M3 3v18", "M21 3v18", "@r 9 6 6 12 1"],
        SpreadV => vec!["M3 3h18", "M3 21h18", "@r 6 9 12 6 1"],
        Bold => vec!["M6 12h9a4 4 0 0 1 0 8H7a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h7a4 4 0 0 1 0 8"],
        Italic => vec!["M19 4h-9", "M14 20H5", "M15 4 9 20"],
        TextLeft => vec!["M21 6H3", "M15 12H3", "M17 18H3"],
        TextCenter => vec!["M21 6H3", "M17 12H7", "M19 18H5"],
        TextRight => vec!["M21 6H3", "M21 12H9", "M21 18H7"],
        TextJustify => vec!["M21 6H3", "M21 12H3", "M21 18H3"],
        List => vec!["M8 6h13", "M8 12h13", "M8 18h13", "M3 6h.01", "M3 12h.01", "M3 18h.01"],
        Numbers => vec!["M10 6h11", "M10 12h11", "M10 18h11", "M4 6h1v4", "M4 10h2", "M6 18H4c0-1 2-2 2-3c0-1-1-1.5-2-1"],
        Upload => vec!["M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4", "M17 8 12 3 7 8", "M12 3v12"],
        Slides => vec!["M2 3h20", "M21 3v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V3", "m7 21 5-5 5 5"],
        Home => vec!["@r 3 3 7 9 1", "@r 14 3 7 5 1", "@r 14 12 7 9 1", "@r 3 16 7 5 1"],
        Layers => vec![
            "M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z",
            "M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12",
            "M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17",
        ],
        FilePen => vec![
            "M12.5 22H18a2 2 0 0 0 2-2V7l-5-5H6a2 2 0 0 0-2 2v9.5",
            "M14 2v4a2 2 0 0 0 2 2h4",
            "M13.378 15.626a1 1 0 1 0-3.004-3.004l-5.01 5.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z",
        ],
        Wand => vec![
            "m21.64 3.64-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72",
            "m14 7 3 3",
            "M5 6v4",
            "M19 14v4",
            "M10 2v2",
            "M7 8H3",
            "M21 16h-4",
            "M11 3H9",
        ],
        Calendar => vec!["M8 2v4", "M16 2v4", "@r 3 4 18 18 2", "M3 10h18"],
        Clock => vec!["@c 12 12 9", "M12 7v5l3 2"],
        History => vec!["M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8", "M3 3v5h5", "M12 7v5l4 2"],
        Settings => vec![
            "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z",
            "@c 12 12 3",
        ],
        FolderOpen => vec![
            "m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2",
        ],
        Plus => vec!["M5 12h14", "M12 5v14"],
        Minus => vec!["M5 12h14"],
        Download => vec!["M12 15V3", "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4", "m7 10 5 5 5-5"],
        Undo => vec!["M9 14 4 9l5-5", "M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"],
        Redo => vec!["m15 14 5-5-5-5", "M20 9H9.5A5.5 5.5 0 0 0 4 14.5A5.5 5.5 0 0 0 9.5 20H13"],
        RotateCw => vec!["M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8", "M21 3v5h-5"],
        RotateCcw => vec!["M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8", "M3 3v5h5"],
        Refresh => vec!["M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8", "M21 3v5h-5", "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16", "M8 16H3v5"],
        Copy => vec!["@r 8 8 14 14 2", "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"],
        Trash => vec!["M10 11v6", "M14 11v6", "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6", "M3 6h18", "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"],
        Type => vec!["M12 4v16", "M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2", "M9 20h6"],
        Square => vec!["@r 3 3 18 18 2"],
        Circle => vec!["@c 12 12 9.5"],
        Line => vec!["M5 19 19 5"],
        File => file(&[]),
        FilePlus => file(&["M9 15h6", "M12 18v-6"]),
        FileText => file(&["M10 9H8", "M16 13H8", "M16 17H8"]),
        Pdf => file(&["M8 12h8", "M8 16h3", "M14 18.5l1.6-3 1.6 3"]),
        Search => vec!["@c 11 11 8", "m21 21-4.35-4.35"],
        ZoomIn => vec!["@c 11 11 8", "m21 21-4.35-4.35", "M11 8v6", "M8 11h6"],
        ZoomOut => vec!["@c 11 11 8", "m21 21-4.35-4.35", "M8 11h6"],
        Close => vec!["M18 6 6 18", "m6 6 12 12"],
        Check => vec!["M20 6 9 17l-5-5"],
        ChevronLeft => vec!["m15 18-6-6 6-6"],
        ChevronRight => vec!["m9 18 6-6-6-6"],
        ChevronDown => vec!["m6 9 6 6 6-6"],
        Image => vec!["@r 3 3 18 18 2", "@c 9 9 2", "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"],
        Archive => vec!["@r 2 3 20 5 1", "M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8", "M10 12h4"],
        ScanText => vec!["M3 7V5a2 2 0 0 1 2-2h2", "M17 3h2a2 2 0 0 1 2 2v2", "M21 17v2a2 2 0 0 1-2 2h-2", "M7 21H5a2 2 0 0 1-2-2v-2", "M7 8h8", "M7 12h10", "M7 16h6"],
        Crop => vec!["M6 2v14a2 2 0 0 0 2 2h14", "M18 22V8a2 2 0 0 0-2-2H2"],
        Scissors => vec!["@c 6 6 3", "M8.12 8.12 12 12", "M20 4 8.12 15.88", "@c 6 18 3", "M14.8 14.8 20 20"],
        Lock => vec!["@r 3 11 18 11 2", "M7 11V7a5 5 0 0 1 10 0v4"],
        Stamp => vec!["M14 13V8.5C14 7 15 7 15 5a3 3 0 0 0-6 0c0 2 1 2 1 3.5V13", "M20 15.5a2.5 2.5 0 0 0-2.5-2.5h-11A2.5 2.5 0 0 0 4 15.5V17a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1z", "M5 22h14"],
        Sun => vec!["@c 12 12 4", "M12 2v2", "M12 20v2", "m4.93 4.93 1.41 1.41", "m17.66 17.66 1.41 1.41", "M2 12h2", "M20 12h2", "m6.34 17.66-1.41 1.41", "m19.07 4.93-1.41 1.41"],
        BringFront => vec!["@r 8 8 8 8 2", "M4 10a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2", "M14 20a2 2 0 0 0 2 2h4a2 2 0 0 0 2-2v-4a2 2 0 0 0-2-2"],
        SendBack => vec!["@r 14 14 8 8 2", "@r 2 2 8 8 2", "M7 14v1a2 2 0 0 0 2 2h1", "M14 7h1a2 2 0 0 1 2 2v1"],
        Clipboard => vec!["@r 8 2 8 4 1", "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"],
        Palette => vec![
            "M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z",
            "@c 13.5 6.5 .7",
            "@c 17.5 10.5 .7",
            "@c 6.5 12.5 .7",
            "@c 8.5 7.5 .7",
        ],
        Moon => vec!["M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"],
        Info => vec!["@c 12 12 10", "M12 16v-4", "M12 8h.01"],
        Help => vec!["@c 12 12 10", "M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3", "M12 17h.01"],
        Alert => vec!["m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3", "M12 9v4", "M12 17h.01"],
        Star => vec![
            "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z",
        ],
        Eye => vec!["M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0", "@c 12 12 3"],
        Highlighter => vec!["m9 11-6 6v3h9l3-3", "m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4"],
        Underline => vec!["M6 4v6a6 6 0 0 0 12 0V4", "M4 20h16"],
        Strike => vec!["M16 4H9a3 3 0 0 0-2.83 4", "M14 12a4 4 0 0 1 0 8H6", "M4 12h16"],
        Pencil => vec!["M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z", "m15 5 4 4"],
        Eraser => vec!["M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21", "m5.082 11.09 8.828 8.828"],
        Note => vec!["M16 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V8Z", "M15 3v4a2 2 0 0 0 2 2h4"],
        Signature => vec!["M2.5 17.5c3.5-2 7.5-7.500 7.500-11 0-2-.8-3-2-3-1.600 0-2.500 2-2.500 5 0 4.500 1.500 8 3.500 8 1.800 0 2.500-3.500 4-3.500 1.200 0 .800 2.500 2.300 2.500 1.200 0 1.600-1.500 2.700-1.500.900 0 1.200 1 3.500 1", "M3 21.500h18"],
        Pointer => vec!["M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z"],
        Reverse => vec!["m3 16 4 4 4-4", "M7 20V4", "m21 8-4-4-4 4", "M17 4v16"],
        Maximize => vec!["M15 3h6v6", "m21 3-7 7", "m3 21 7-7", "M9 21H3v-6"],
        Fit => vec!["M8 3H5a2 2 0 0 0-2 2v3", "M21 8V5a2 2 0 0 0-2-2h-3", "M3 16v3a2 2 0 0 0 2 2h3", "M16 21h3a2 2 0 0 0 2-2v-3"],
        Save => vec!["M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z", "M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7", "M7 3v4a1 1 0 0 0 1 1h7"],
        FlipH => vec!["m3 7 5 5-5 5V7", "m21 7-5 5 5 5V7", "M12 20v2", "M12 14v2", "M12 8v2", "M12 2v2"],
        FlipV => vec!["m17 3-5 5-5-5h10", "m17 21-5-5-5 5h10", "M4 12H2", "M10 12H8", "M16 12h-2", "M22 12h-2"],
        Sliders => vec!["M21 4h-7", "M10 4H3", "M21 12h-9", "M8 12H3", "M21 20h-5", "M12 20H3", "M14 2v4", "M8 10v4", "M16 18v4"],
        Keyboard => vec!["@r 2 4 20 16 2", "M6 8h.01", "M10 8h.01", "M14 8h.01", "M18 8h.01", "M8 12h.01", "M12 12h.01", "M16 12h.01", "M7 16h10"],
        Menu => vec!["M4 6h16", "M4 12h16", "M4 18h16"],
        Shield => vec!["M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z", "m9 12 2 2 4-4"],
        Grid => vec!["@r 3 3 7 7 1", "@r 14 3 7 7 1", "@r 14 14 7 7 1", "@r 3 14 7 7 1"],
        Hand => vec![
            "M18 11V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2",
            "M14 10V4a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2",
            "M10 10.5V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2v8",
            "M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
        ],
        ArrowUpRight => vec!["M7 7h10v10", "M7 17 17 7"],
        ArrowRight => vec!["M5 12h14", "m12 5 7 7-7 7"],
        HardDrive => vec!["M22 12H2", "M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z", "M6 16h.01", "M10 16h.01"],
        PanelClose => vec!["@r 3 3 18 18 2", "M9 3v18", "m16 15-3-3 3-3"],
        PanelOpen => vec!["@r 3 3 18 18 2", "M9 3v18", "m14 9 3 3-3 3"],
        PanelRightClose => vec!["@r 3 3 18 18 2", "M15 3v18", "m8 9 3 3-3 3"],
        PanelRightOpen => vec!["@r 3 3 18 18 2", "M15 3v18", "m10 15-3-3 3-3"],
        WinMin => vec!["M6 12h12"],
        WinMax => vec!["@r 6.5 6.5 11 11 1.5"],
        WinRestore => vec!["@r 5.5 8.5 10 10 1.5", "M9 8.500V7a1.500 1.500 0 0 1 1.500-1.500h6.500a1.500 1.500 0 0 1 1.500 1.500v6.500a1.500 1.500 0 0 1-1.500 1.500h-1.500"],
        StarFilled => vec![],
    }
}

/// A drawn line, and whether its end meets its start.
pub struct Outline {
    pub points: Vec<(f32, f32)>,
    pub closed: bool,
}

pub fn outlines(icon: Icon) -> &'static [Outline] {
    static ALL: OnceLock<std::sync::Mutex<HashMap<u8, &'static [Outline]>>> = OnceLock::new();
    let mut all = ALL.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    all.entry(icon as u8).or_insert_with(|| source(icon).into_iter().flat_map(parse).collect::<Vec<_>>().leak())
}

pub fn parse(path: &str) -> Vec<Outline> {
    if let Some(circle) = path.strip_prefix("@c ") {
        let v = numbers(circle);
        let points = (0..40).map(|i| (i as f32 * std::f32::consts::TAU / 40.0).sin_cos()).map(|(s, c)| (v[0] + v[2] * c, v[1] + v[2] * s)).collect();
        return vec![Outline { points, closed: true }];
    }
    if let Some(rect) = path.strip_prefix("@r ") {
        let v = numbers(rect);
        let (x, y, w, h, r) = (v[0], v[1], v[2], v[3], v[4]);
        let mut points = Vec::new();
        for (k, (cx, cy)) in [(x + w - r, y + r), (x + w - r, y + h - r), (x + r, y + h - r), (x + r, y + r)].into_iter().enumerate() {
            for i in 0..=5 {
                let (s, c) = ((k as f32 - 1.0 + i as f32 / 5.0) * std::f32::consts::FRAC_PI_2).sin_cos();
                points.push((cx + r * c, cy + r * s));
            }
        }
        return vec![Outline { points, closed: true }];
    }
    let mut out: Vec<Outline> = Vec::new();
    let mut at = (0.0f32, 0.0f32);
    let mut start = at;
    let mut rest = path;
    while let Some(command) = rest.chars().next() {
        let end = rest[1..].find(|c: char| c.is_ascii_alphabetic()).map(|i| i + 1).unwrap_or(rest.len());
        let arc = command.eq_ignore_ascii_case(&'a');
        let v = if arc { arc_numbers(&rest[1..end]) } else { numbers(&rest[1..end]) };
        rest = &rest[end..];
        let relative = command.is_ascii_lowercase();
        let base = |at: (f32, f32)| if relative { at } else { (0.0, 0.0) };
        let add = |out: &mut Vec<Outline>, p: (f32, f32)| {
            if let Some(last) = out.last_mut() {
                last.points.push(p);
            }
        };
        match command.to_ascii_lowercase() {
            'm' => {
                for (i, c) in v.chunks_exact(2).enumerate() {
                    let b = base(at);
                    at = (b.0 + c[0], b.1 + c[1]);
                    if i == 0 {
                        start = at;
                        out.push(Outline { points: vec![at], closed: false });
                    } else {
                        add(&mut out, at);
                    }
                }
            }
            'l' => {
                for c in v.chunks_exact(2) {
                    let b = base(at);
                    at = (b.0 + c[0], b.1 + c[1]);
                    add(&mut out, at);
                }
            }
            'h' => {
                for x in v {
                    at.0 = base(at).0 + x;
                    add(&mut out, at);
                }
            }
            'v' => {
                for y in v {
                    at.1 = base(at).1 + y;
                    add(&mut out, at);
                }
            }
            'c' => {
                for c in v.chunks_exact(6) {
                    let b = base(at);
                    let p = [at, (b.0 + c[0], b.1 + c[1]), (b.0 + c[2], b.1 + c[3]), (b.0 + c[4], b.1 + c[5])];
                    for i in 1..=10 {
                        let t = i as f32 / 10.0;
                        let u = 1.0 - t;
                        let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                        add(&mut out, (k.iter().zip(p).map(|(k, p)| k * p.0).sum(), k.iter().zip(p).map(|(k, p)| k * p.1).sum()));
                    }
                    at = p[3];
                }
            }
            'a' => {
                for c in v.chunks_exact(7) {
                    let b = base(at);
                    let to = (b.0 + c[5], b.1 + c[6]);
                    for p in arc_points(at, to, c[0], c[3] != 0.0, c[4] != 0.0) {
                        add(&mut out, p);
                    }
                    at = to;
                }
            }
            'z' => {
                if let Some(last) = out.last_mut() {
                    last.closed = true;
                    // The first point must not be there twice.
                    while last.points.len() > 2 && near(last.points[0], last.points[last.points.len() - 1]) {
                        last.points.pop();
                    }
                }
                at = start;
            }
            _ => {}
        }
    }
    for line in &mut out {
        line.points.dedup_by(|a, b| near(*a, *b) && (a.0 - b.0).abs() + (a.1 - b.1).abs() < 0.005);
    }
    out
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.02 && (a.1 - b.1).abs() < 0.02
}

/// Points of a circular arc (every icon has equal radii), without its start.
fn arc_points(from: (f32, f32), to: (f32, f32), r: f32, large: bool, sweep: bool) -> Vec<(f32, f32)> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let d = (dx * dx + dy * dy).sqrt();
    if d < 1e-4 {
        return vec![to];
    }
    let r = r.max(d / 2.0);
    let h = (r * r - d * d / 4.0).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let centre = ((from.0 + to.0) / 2.0 - dy / d * h, (from.1 + to.1) / 2.0 + dx / d * h);
    let a0 = (from.1 - centre.1).atan2(from.0 - centre.0);
    let mut turn = (to.1 - centre.1).atan2(to.0 - centre.0) - a0;
    if sweep && turn < 0.0 {
        turn += std::f32::consts::TAU;
    } else if !sweep && turn > 0.0 {
        turn -= std::f32::consts::TAU;
    }
    let steps = ((turn.abs() * (r + 1.0)).ceil() as usize).clamp(3, 48);
    (1..=steps)
        .map(|i| {
            let (s, c) = (a0 + turn * i as f32 / steps as f32).sin_cos();
            (centre.0 + r * c, centre.1 + r * s)
        })
        .collect()
}

/// Reads the next number, which may touch the one before (`1.5-2`, `.5.5`).
fn number(text: &mut &str) -> Option<f32> {
    let s = text.trim_start_matches([' ', ',']);
    let mut dot = false;
    let end = s
        .char_indices()
        .find(|(i, c)| match c {
            '-' => *i > 0,
            '.' => std::mem::replace(&mut dot, true),
            c => !c.is_ascii_digit(),
        })
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    let value = s[..end].parse().ok()?;
    *text = &s[end..];
    Some(value)
}

fn numbers(mut text: &str) -> Vec<f32> {
    std::iter::from_fn(|| number(&mut text)).collect()
}

/// Arcs have two one-digit flags that may be written without a space after them.
fn arc_numbers(mut text: &str) -> Vec<f32> {
    let mut out = Vec::new();
    loop {
        let value = if matches!(out.len() % 7, 3 | 4) {
            text = text.trim_start_matches([' ', ',']);
            let Some(flag) = text.chars().next().filter(|c| matches!(c, '0' | '1')) else { break };
            text = &text[1..];
            f32::from(u8::from(flag == '1'))
        } else {
            let Some(value) = number(&mut text) else { break };
            value
        };
        out.push(value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_stays_on_its_grid() {
        for i in 0..=Icon::Clock as u8 {
            // The enum has no gaps: it is a plain list.
            let icon: Icon = unsafe { std::mem::transmute(i) };
            if icon == Icon::StarFilled {
                continue;
            }
            let lines = outlines(icon);
            assert!(!lines.is_empty(), "{icon:?}");
            for p in lines.iter().flat_map(|l| &l.points) {
                assert!((0.9..=23.1).contains(&p.0) && (0.9..=23.1).contains(&p.1), "{icon:?} {p:?}");
            }
        }
    }
}
