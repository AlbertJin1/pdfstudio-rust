//! Crisp stroke icons drawn with the egui painter (24×24 design grid, lucide-like style).

use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    Layers,
    FilePen,
    Wand,
    History,
    Settings,
    FolderOpen,
    Plus,
    Download,
    Undo,
    Redo,
    RotateCw,
    RotateCcw,
    Copy,
    Trash,
    Type,
    Square,
    FilePlus,
    Search,
    Close,
    Check,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    ZoomIn,
    ZoomOut,
    FileText,
    Image,
    Archive,
    ScanText,
    Crop,
    Scissors,
    Lock,
    Stamp,
    Sun,
    Moon,
    Info,
    Star,
    StarFilled,
    Eye,
    Highlighter,
    Underline,
    Strike,
    Pencil,
    Circle,
    Line,
    Eraser,
    Note,
    Signature,
    Pointer,
    Reverse,
    Maximize,
    Save,
    Refresh,
    FlipH,
    FlipV,
    Sliders,
    Keyboard,
    Menu,
    File,
    Alert,
    Shield,
    Grid,
    Hand,
    Fit,
    Pdf,
    Minus,
    ArrowUpRight,
    ArrowRight,
    HardDrive,
    PanelClose,
    PanelOpen,
    Help,
    WinMin,
    WinMax,
    WinRestore,
}

struct Pen<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    stroke: Stroke,
    color: Color32,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.origin.x + x * self.scale, self.origin.y + y * self.scale)
    }
    fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.painter.line_segment([self.p(x0, y0), self.p(x1, y1)], self.stroke);
    }
    fn poly(&self, pts: &[(f32, f32)], closed: bool) {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        if closed {
            self.painter.add(Shape::closed_line(points, self.stroke));
        } else {
            self.painter.add(Shape::line(points, self.stroke));
        }
    }
    fn fill(&self, pts: &[(f32, f32)]) {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        self.painter.add(Shape::convex_polygon(points, self.color, Stroke::NONE));
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let rect = Rect::from_min_size(self.p(x, y), Vec2::new(w * self.scale, h * self.scale));
        self.painter.rect_stroke(rect, r * self.scale, self.stroke, egui::StrokeKind::Middle);
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.painter.circle_stroke(self.p(x, y), r * self.scale, self.stroke);
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.painter.circle_filled(self.p(x, y), r * self.scale, self.color);
    }
    fn arc(&self, cx: f32, cy: f32, r: f32, start: f32, end: f32) {
        let steps = 18;
        let pts: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let a = (start + (end - start) * i as f32 / steps as f32).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.poly(&pts, false);
    }
}

pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let size = rect.width().min(rect.height());
    let scale = size / 24.0;
    let origin = pos2(rect.center().x - 12.0 * scale, rect.center().y - 12.0 * scale);
    let pen = Pen { painter, origin, scale, stroke: Stroke::new((1.9 * scale).max(1.1), color), color };
    use Icon::*;
    match icon {
        Home => {
            pen.rect(3.0, 3.0, 7.0, 9.0, 1.0);
            pen.rect(14.0, 3.0, 7.0, 5.0, 1.0);
            pen.rect(14.0, 12.0, 7.0, 9.0, 1.0);
            pen.rect(3.0, 16.0, 7.0, 5.0, 1.0);
        }
        Layers => {
            pen.poly(&[(12.0, 2.5), (22.0, 7.5), (12.0, 12.5), (2.0, 7.5)], true);
            pen.poly(&[(2.0, 12.0), (12.0, 17.0), (22.0, 12.0)], false);
            pen.poly(&[(2.0, 16.5), (12.0, 21.5), (22.0, 16.5)], false);
        }
        FilePen | File | FileText | FilePlus | Pdf => {
            pen.poly(&[(14.0, 2.0), (6.0, 2.0), (4.5, 3.5), (4.5, 20.5), (6.0, 22.0), (18.0, 22.0), (19.5, 20.5), (19.5, 7.5), (14.0, 2.0)], false);
            pen.poly(&[(14.0, 2.0), (14.0, 7.5), (19.5, 7.5)], false);
            match icon {
                FilePen => {
                    pen.line(9.0, 18.0, 15.5, 11.5);
                    pen.line(8.0, 19.0, 9.0, 18.0);
                }
                FileText => {
                    pen.line(8.0, 13.0, 16.0, 13.0);
                    pen.line(8.0, 17.0, 16.0, 17.0);
                    pen.line(8.0, 9.0, 10.0, 9.0);
                }
                FilePlus => {
                    pen.line(12.0, 11.0, 12.0, 18.0);
                    pen.line(8.5, 14.5, 15.5, 14.5);
                }
                Pdf => {
                    pen.line(8.0, 15.0, 16.0, 15.0);
                    pen.line(8.0, 18.0, 13.0, 18.0);
                }
                _ => {}
            }
        }
        Wand => {
            pen.line(4.0, 20.0, 15.0, 9.0);
            pen.line(13.0, 7.0, 17.0, 11.0);
            pen.line(19.0, 2.0, 19.0, 6.0);
            pen.line(17.0, 4.0, 21.0, 4.0);
            pen.line(7.0, 3.0, 7.0, 6.0);
            pen.line(5.5, 4.5, 8.5, 4.5);
        }
        History => {
            pen.arc(12.0, 12.0, 9.0, 160.0, 520.0);
            pen.poly(&[(3.0, 4.0), (3.5, 9.0), (8.0, 8.0)], false);
            pen.poly(&[(12.0, 7.0), (12.0, 12.0), (15.5, 14.0)], false);
        }
        Settings => {
            pen.circle(12.0, 12.0, 3.2);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                pen.line(12.0 + 6.4 * a.cos(), 12.0 + 6.4 * a.sin(), 12.0 + 9.4 * a.cos(), 12.0 + 9.4 * a.sin());
            }
            pen.circle(12.0, 12.0, 6.4);
        }
        FolderOpen => {
            pen.poly(&[(3.0, 19.0), (3.0, 5.0), (9.0, 5.0), (11.0, 7.5), (19.0, 7.5), (19.0, 10.0)], false);
            pen.poly(&[(3.0, 19.0), (6.0, 11.0), (22.0, 11.0), (19.0, 19.0)], true);
        }
        Plus => {
            pen.line(12.0, 5.0, 12.0, 19.0);
            pen.line(5.0, 12.0, 19.0, 12.0);
        }
        Minus => pen.line(5.0, 12.0, 19.0, 12.0),
        Download => {
            pen.line(12.0, 3.0, 12.0, 15.0);
            pen.poly(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)], false);
            pen.poly(&[(3.0, 15.0), (3.0, 20.0), (21.0, 20.0), (21.0, 15.0)], false);
        }
        Save => {
            pen.poly(&[(5.0, 3.0), (16.5, 3.0), (21.0, 7.5), (21.0, 21.0), (3.0, 21.0), (3.0, 3.0)], true);
            pen.poly(&[(7.0, 3.0), (7.0, 8.0), (15.0, 8.0), (15.0, 3.0)], false);
            pen.rect(7.0, 13.0, 10.0, 8.0, 0.5);
        }
        Undo => {
            pen.poly(&[(9.0, 14.0), (4.0, 9.0), (9.0, 4.0)], false);
            pen.poly(&[(4.0, 9.0), (14.5, 9.0)], false);
            pen.arc(14.5, 14.5, 5.5, -90.0, 90.0);
            pen.line(14.5, 20.0, 11.0, 20.0);
        }
        Redo => {
            pen.poly(&[(15.0, 14.0), (20.0, 9.0), (15.0, 4.0)], false);
            pen.poly(&[(20.0, 9.0), (9.5, 9.0)], false);
            pen.arc(9.5, 14.5, 5.5, 90.0, 270.0);
            pen.line(9.5, 20.0, 13.0, 20.0);
        }
        RotateCw | Refresh => {
            pen.arc(12.0, 12.0, 8.5, -60.0, 250.0);
            pen.poly(&[(20.5, 3.5), (20.5, 8.5), (15.5, 8.5)], false);
        }
        RotateCcw => {
            pen.arc(12.0, 12.0, 8.5, -70.0, 240.0);
            pen.poly(&[(3.5, 3.5), (3.5, 8.5), (8.5, 8.5)], false);
        }
        Copy => {
            pen.rect(8.0, 8.0, 13.0, 13.0, 2.0);
            pen.poly(&[(4.0, 16.0), (3.0, 15.0), (3.0, 4.0), (4.0, 3.0), (15.0, 3.0), (16.0, 4.0)], false);
        }
        Trash => {
            pen.line(3.0, 6.0, 21.0, 6.0);
            pen.poly(&[(5.0, 6.0), (6.0, 21.0), (18.0, 21.0), (19.0, 6.0)], false);
            pen.poly(&[(9.0, 6.0), (9.0, 3.0), (15.0, 3.0), (15.0, 6.0)], false);
            pen.line(10.0, 11.0, 10.0, 17.0);
            pen.line(14.0, 11.0, 14.0, 17.0);
        }
        Type => {
            pen.poly(&[(4.0, 7.0), (4.0, 4.0), (20.0, 4.0), (20.0, 7.0)], false);
            pen.line(12.0, 4.0, 12.0, 20.0);
            pen.line(9.0, 20.0, 15.0, 20.0);
        }
        Square => pen.rect(3.5, 3.5, 17.0, 17.0, 2.0),
        Search => {
            pen.circle(11.0, 11.0, 7.0);
            pen.line(21.0, 21.0, 16.0, 16.0);
        }
        Close => {
            pen.line(6.0, 6.0, 18.0, 18.0);
            pen.line(18.0, 6.0, 6.0, 18.0);
        }
        Check => pen.poly(&[(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)], false),
        ChevronLeft => pen.poly(&[(15.0, 5.0), (8.0, 12.0), (15.0, 19.0)], false),
        ChevronRight => pen.poly(&[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)], false),
        ChevronDown => pen.poly(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)], false),
        ZoomIn | ZoomOut => {
            pen.circle(11.0, 11.0, 7.0);
            pen.line(21.0, 21.0, 16.0, 16.0);
            pen.line(8.0, 11.0, 14.0, 11.0);
            if icon == ZoomIn {
                pen.line(11.0, 8.0, 11.0, 14.0);
            }
        }
        Image => {
            pen.rect(3.0, 3.0, 18.0, 18.0, 2.0);
            pen.circle(9.0, 9.0, 2.0);
            pen.poly(&[(21.0, 15.0), (16.0, 10.0), (5.0, 21.0)], false);
        }
        Archive => {
            pen.rect(2.5, 3.0, 19.0, 5.0, 1.0);
            pen.poly(&[(4.0, 8.0), (4.0, 21.0), (20.0, 21.0), (20.0, 8.0)], false);
            pen.line(10.0, 12.0, 14.0, 12.0);
        }
        ScanText => {
            pen.poly(&[(3.0, 7.0), (3.0, 3.0), (7.0, 3.0)], false);
            pen.poly(&[(17.0, 3.0), (21.0, 3.0), (21.0, 7.0)], false);
            pen.poly(&[(21.0, 17.0), (21.0, 21.0), (17.0, 21.0)], false);
            pen.poly(&[(7.0, 21.0), (3.0, 21.0), (3.0, 17.0)], false);
            pen.line(7.0, 8.5, 17.0, 8.5);
            pen.line(7.0, 12.0, 15.0, 12.0);
            pen.line(7.0, 15.5, 13.0, 15.5);
        }
        Crop => {
            pen.poly(&[(6.0, 2.0), (6.0, 18.0), (22.0, 18.0)], false);
            pen.poly(&[(2.0, 6.0), (18.0, 6.0), (18.0, 22.0)], false);
        }
        Scissors => {
            pen.circle(6.0, 6.0, 3.0);
            pen.circle(6.0, 18.0, 3.0);
            pen.line(20.0, 4.0, 8.1, 15.9);
            pen.line(14.5, 14.5, 20.0, 20.0);
            pen.line(8.1, 8.1, 12.0, 12.0);
        }
        Lock => {
            pen.rect(4.0, 11.0, 16.0, 10.0, 2.0);
            pen.arc(12.0, 8.0, 4.5, 180.0, 360.0);
            pen.line(7.5, 8.0, 7.5, 11.0);
            pen.line(16.5, 8.0, 16.5, 11.0);
        }
        Stamp => {
            pen.poly(&[(5.0, 22.0), (19.0, 22.0)], false);
            pen.rect(3.5, 14.0, 17.0, 5.0, 1.0);
            pen.poly(&[(9.0, 14.0), (9.5, 10.0), (8.0, 7.5), (8.0, 5.0), (10.0, 2.5), (14.0, 2.5), (16.0, 5.0), (16.0, 7.5), (14.5, 10.0), (15.0, 14.0)], false);
        }
        Sun => {
            pen.circle(12.0, 12.0, 4.0);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                pen.line(12.0 + 7.0 * a.cos(), 12.0 + 7.0 * a.sin(), 12.0 + 9.5 * a.cos(), 12.0 + 9.5 * a.sin());
            }
        }
        Moon => {
            pen.arc(12.0, 12.0, 9.0, 300.0, 560.0);
            pen.arc(16.5, 8.0, 7.0, 115.0, 205.0);
        }
        Info => {
            pen.circle(12.0, 12.0, 9.5);
            pen.line(12.0, 11.0, 12.0, 16.5);
            pen.dot(12.0, 7.8, 1.1);
        }
        Alert => {
            pen.poly(&[(12.0, 3.0), (22.0, 20.0), (2.0, 20.0)], true);
            pen.line(12.0, 9.0, 12.0, 14.0);
            pen.dot(12.0, 17.0, 1.0);
        }
        Shield => {
            pen.poly(&[(12.0, 2.5), (20.0, 5.5), (20.0, 11.0), (17.0, 17.5), (12.0, 21.5), (7.0, 17.5), (4.0, 11.0), (4.0, 5.5)], true);
            pen.poly(&[(8.5, 12.0), (11.0, 14.5), (15.5, 9.5)], false);
        }
        Star | StarFilled => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let r = if i % 2 == 0 { 9.5 } else { 4.2 };
                let a = (-90.0 + i as f32 * 36.0f32).to_radians();
                pts.push((12.0 + r * a.cos(), 12.6 + r * a.sin()));
            }
            if icon == StarFilled {
                // Fill as a fan of triangles from the centre.
                for i in 0..10 {
                    let next = (i + 1) % 10;
                    pen.fill(&[(12.0, 12.6), pts[i], pts[next]]);
                }
            }
            pen.poly(&pts, true);
        }
        Eye => {
            pen.poly(&[(2.0, 12.0), (5.0, 7.5), (9.0, 5.5), (15.0, 5.5), (19.0, 7.5), (22.0, 12.0), (19.0, 16.5), (15.0, 18.5), (9.0, 18.5), (5.0, 16.5)], true);
            pen.circle(12.0, 12.0, 3.0);
        }
        Highlighter => {
            pen.poly(&[(9.0, 11.0), (3.0, 17.0), (3.0, 20.0), (12.0, 20.0), (15.0, 17.0)], false);
            pen.poly(&[(9.0, 11.0), (17.0, 3.0), (22.0, 8.0), (14.0, 16.0)], true);
        }
        Underline => {
            pen.poly(&[(6.0, 4.0), (6.0, 11.0), (8.0, 14.5), (12.0, 15.5), (16.0, 14.5), (18.0, 11.0), (18.0, 4.0)], false);
            pen.line(4.0, 20.0, 20.0, 20.0);
        }
        Strike => {
            pen.line(4.0, 12.0, 20.0, 12.0);
            pen.poly(&[(16.0, 6.5), (13.5, 4.5), (9.5, 4.5), (7.0, 6.5), (7.5, 9.0), (10.5, 11.0)], false);
            pen.poly(&[(14.0, 13.5), (16.5, 15.5), (16.0, 18.0), (13.5, 19.5), (9.5, 19.5), (7.0, 17.5)], false);
        }
        Pencil => {
            pen.poly(&[(17.0, 3.0), (21.0, 7.0), (8.0, 20.0), (3.0, 21.0), (4.0, 16.0)], true);
            pen.line(15.0, 5.0, 19.0, 9.0);
        }
        Circle => pen.circle(12.0, 12.0, 9.0),
        Line => pen.line(5.0, 19.0, 19.0, 5.0),
        Eraser => {
            pen.poly(&[(7.0, 21.0), (3.5, 17.5), (13.5, 7.5), (20.5, 14.5), (14.0, 21.0)], true);
            pen.line(8.5, 12.5, 15.5, 19.5);
            pen.line(14.0, 21.0, 21.0, 21.0);
        }
        Note => {
            pen.poly(&[(4.0, 4.0), (20.0, 4.0), (20.0, 15.0), (15.0, 20.0), (4.0, 20.0)], true);
            pen.poly(&[(15.0, 20.0), (15.0, 15.0), (20.0, 15.0)], false);
        }
        Signature => {
            pen.poly(&[(3.0, 17.0), (6.0, 9.0), (8.0, 6.0), (9.5, 8.0), (7.5, 15.0), (9.0, 16.5), (12.0, 11.0), (13.0, 14.0), (15.0, 13.0), (17.0, 15.0), (21.0, 14.0)], false);
            pen.line(3.0, 21.0, 21.0, 21.0);
        }
        Pointer => pen.poly(&[(5.0, 3.0), (19.0, 11.5), (12.5, 13.0), (9.5, 19.5)], true),
        Hand => {
            pen.poly(&[(8.0, 13.0), (8.0, 5.0), (10.0, 3.5), (12.0, 5.0), (12.0, 11.0)], false);
            pen.poly(&[(12.0, 6.0), (14.0, 4.5), (16.0, 6.0), (16.0, 11.0)], false);
            pen.poly(&[(16.0, 8.0), (18.0, 7.0), (20.0, 8.5), (20.0, 15.0), (17.0, 21.0), (10.0, 21.0), (5.0, 15.5), (4.5, 13.0), (6.5, 12.5), (8.0, 14.0)], false);
        }
        Reverse => {
            pen.line(7.0, 4.0, 7.0, 20.0);
            pen.poly(&[(3.0, 8.0), (7.0, 4.0), (11.0, 8.0)], false);
            pen.line(17.0, 4.0, 17.0, 20.0);
            pen.poly(&[(13.0, 16.0), (17.0, 20.0), (21.0, 16.0)], false);
        }
        Maximize | Fit => {
            pen.poly(&[(15.0, 3.0), (21.0, 3.0), (21.0, 9.0)], false);
            pen.poly(&[(9.0, 21.0), (3.0, 21.0), (3.0, 15.0)], false);
            pen.poly(&[(3.0, 9.0), (3.0, 3.0), (9.0, 3.0)], false);
            pen.poly(&[(21.0, 15.0), (21.0, 21.0), (15.0, 21.0)], false);
        }
        FlipH => {
            pen.line(12.0, 3.0, 12.0, 21.0);
            pen.poly(&[(9.0, 6.0), (3.0, 18.0), (9.0, 18.0)], true);
            pen.poly(&[(15.0, 6.0), (21.0, 18.0), (15.0, 18.0)], true);
        }
        FlipV => {
            pen.line(3.0, 12.0, 21.0, 12.0);
            pen.poly(&[(6.0, 9.0), (18.0, 3.0), (18.0, 9.0)], true);
            pen.poly(&[(6.0, 15.0), (18.0, 21.0), (18.0, 15.0)], true);
        }
        Sliders => {
            pen.line(4.0, 6.0, 20.0, 6.0);
            pen.line(4.0, 12.0, 20.0, 12.0);
            pen.line(4.0, 18.0, 20.0, 18.0);
            pen.dot(9.0, 6.0, 2.2);
            pen.dot(15.0, 12.0, 2.2);
            pen.dot(7.0, 18.0, 2.2);
        }
        Keyboard => {
            pen.rect(2.5, 5.5, 19.0, 13.0, 2.0);
            for x in [6.0, 10.0, 14.0, 18.0] {
                pen.dot(x, 9.5, 0.9);
            }
            pen.line(7.0, 14.5, 17.0, 14.5);
        }
        Menu => {
            pen.line(4.0, 6.0, 20.0, 6.0);
            pen.line(4.0, 12.0, 20.0, 12.0);
            pen.line(4.0, 18.0, 20.0, 18.0);
        }
        Grid => {
            pen.rect(3.0, 3.0, 7.5, 7.5, 1.0);
            pen.rect(13.5, 3.0, 7.5, 7.5, 1.0);
            pen.rect(3.0, 13.5, 7.5, 7.5, 1.0);
            pen.rect(13.5, 13.5, 7.5, 7.5, 1.0);
        }
        ArrowUpRight => {
            pen.line(7.0, 17.0, 17.0, 7.0);
            pen.poly(&[(8.0, 7.0), (17.0, 7.0), (17.0, 16.0)], false);
        }
        ArrowRight => {
            pen.line(4.0, 12.0, 20.0, 12.0);
            pen.poly(&[(13.0, 5.0), (20.0, 12.0), (13.0, 19.0)], false);
        }
        HardDrive => {
            pen.poly(&[(3.0, 12.0), (6.5, 5.0), (17.5, 5.0), (21.0, 12.0), (21.0, 19.0), (3.0, 19.0)], true);
            pen.line(3.0, 12.0, 21.0, 12.0);
            pen.dot(7.0, 15.5, 1.1);
            pen.dot(11.0, 15.5, 1.1);
        }
        PanelClose | PanelOpen => {
            pen.rect(3.0, 3.0, 18.0, 18.0, 2.5);
            pen.line(9.0, 3.0, 9.0, 21.0);
            if icon == PanelClose {
                pen.poly(&[(16.0, 9.0), (13.0, 12.0), (16.0, 15.0)], false);
            } else {
                pen.poly(&[(13.5, 9.0), (16.5, 12.0), (13.5, 15.0)], false);
            }
        }
        Help => {
            pen.circle(12.0, 12.0, 9.5);
            pen.poly(&[(9.2, 9.3), (10.2, 7.6), (12.0, 7.0), (13.9, 7.6), (14.8, 9.2), (14.2, 10.9), (12.0, 12.4), (12.0, 13.6)], false);
            pen.dot(12.0, 17.0, 1.1);
        }
        WinMin => pen.line(6.0, 12.0, 18.0, 12.0),
        WinMax => pen.rect(6.5, 6.5, 11.0, 11.0, 1.0),
        WinRestore => {
            pen.rect(6.0, 9.0, 9.0, 9.0, 1.0);
            pen.poly(&[(9.0, 9.0), (9.0, 6.0), (18.0, 6.0), (18.0, 15.0), (15.0, 15.0)], false);
        }
    }
}

/// Allocates a square and paints the icon.
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    response
}
