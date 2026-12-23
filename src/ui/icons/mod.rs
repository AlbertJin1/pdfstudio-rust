//! Crisp stroke icons drawn with the egui painter.

pub(crate) mod paths;

use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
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
    PanelRightClose,
    PanelRightOpen,
    Help,
    BringFront,
    SendBack,
    Clipboard,
    Palette,
    Play,
    ArrowUp,
    ArrowDown,
    Shapes,
    Group,
    Ungroup,
    EyeOff,
    Unlock,
    ObjLeft,
    ObjCenter,
    ObjRight,
    ObjTop,
    ObjMiddle,
    ObjBottom,
    SpreadH,
    SpreadV,
    Bold,
    Italic,
    TextLeft,
    TextCenter,
    TextRight,
    TextJustify,
    List,
    Numbers,
    Upload,
    Slides,
    WinMin,
    WinMax,
    WinRestore,
    Calendar,
    Clock,
}

/// Paints an icon in the middle of a rectangle.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let scale = rect.width().min(rect.height()) / 24.0;
    let origin = rect.center() - Vec2::splat(12.0 * scale);
    let place = |p: &(f32, f32)| origin + Vec2::new(p.0, p.1) * scale;
    if icon == Icon::StarFilled {
        let points: Vec<Pos2> = paths::outlines(Icon::Star).iter().flat_map(|l| &l.points).map(place).collect();
        let middle = origin + Vec2::splat(12.0 * scale);
        // A star is filled as a fan of triangles from its middle.
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(middle, color);
        for p in &points {
            mesh.colored_vertex(*p, color);
        }
        let n = points.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        painter.add(Shape::mesh(mesh));
        painter.add(Shape::closed_line(points, Stroke::new(1.0, color)));
        return;
    }
    let width = (1.9 * scale).max(1.15);
    let stroke = Stroke::new(width, color);
    for line in paths::outlines(icon) {
        let points: Vec<Pos2> = line.points.iter().map(place).collect();
        let (first, last) = (points[0], points[points.len() - 1]);
        if first.distance(last) < 0.1 * scale.max(0.2) && points.len() < 4 {
            painter.circle_filled(first, width * 0.62, color);
        } else if line.closed {
            painter.add(Shape::closed_line(points, stroke));
        } else {
            painter.add(Shape::line(points, stroke));
            // Round ends. Feathering already softens thin lines, so the caps stay a little smaller.
            if width > 1.4 && color.is_opaque() {
                painter.circle_filled(first, width * 0.42, color);
                painter.circle_filled(last, width * 0.42, color);
            }
        }
    }
}

/// Allocates a square and paints the icon.
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    response
}
