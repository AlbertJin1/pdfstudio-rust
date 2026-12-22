//! Converting between what the user sees (a page after its /Rotate is applied, origin top-left)
//! and PDF user space (unrotated, origin bottom-left), and placing new objects upright on rotated pages.

use pdfium_render::prelude::*;

/// Geometry of one page in PDF user space.
#[derive(Clone, Copy, Debug)]
pub struct PageFrame {
    /// Visible box (crop box, falling back to the media box) in user space.
    pub left: f32,
    pub bottom: f32,
    /// Unrotated width/height of the visible box.
    pub width: f32,
    pub height: f32,
    /// Clockwise display rotation in degrees (0, 90, 180, 270).
    pub rotation: i32,
}

impl PageFrame {
    pub fn of(page: &PdfPage) -> Self {
        let rotation = match page.rotation() {
            Ok(PdfPageRenderRotation::Degrees90) => 90,
            Ok(PdfPageRenderRotation::Degrees180) => 180,
            Ok(PdfPageRenderRotation::Degrees270) => 270,
            _ => 0,
        };
        let rect = page.boundaries().crop().or_else(|_| page.boundaries().media()).map(|b| b.bounds).unwrap_or_else(|_| PdfRect::new_from_values(0.0, 0.0, page.height().value, page.width().value));
        let width = (rect.right().value - rect.left().value).abs();
        let height = (rect.top().value - rect.bottom().value).abs();
        PageFrame { left: rect.left().value.min(rect.right().value), bottom: rect.bottom().value.min(rect.top().value), width, height, rotation }
    }

    /// Size of the page as displayed (after rotation).
    pub fn display_size(&self) -> (f32, f32) {
        if self.rotation % 180 != 0 { (self.height, self.width) } else { (self.width, self.height) }
    }

    /// Display point (origin top-left, y down, in points) → PDF user space.
    pub fn to_user(&self, dx: f32, dy: f32) -> (f32, f32) {
        let (dw, dh) = self.display_size();
        // Display coordinates with the origin at bottom-left, y up.
        let xp = dx;
        let yp = dh - dy;
        let _ = dw;
        let (x, y) = match self.rotation {
            90 => (self.width - yp, xp),
            180 => (self.width - xp, self.height - yp),
            270 => (yp, self.height - xp),
            _ => (xp, yp),
        };
        (self.left + x, self.bottom + y)
    }

    /// PDF user space → display point (origin top-left, y down).
    pub fn to_display(&self, ux: f32, uy: f32) -> (f32, f32) {
        let x = ux - self.left;
        let y = uy - self.bottom;
        let (_, dh) = self.display_size();
        let (xp, yp) = match self.rotation {
            90 => (y, self.width - x),
            180 => (self.width - x, self.height - y),
            270 => (self.height - y, x),
            _ => (x, y),
        };
        (xp, dh - yp)
    }

    /// Converts a user-space rectangle to a display rectangle [x, y, w, h] (top-left origin).
    pub fn rect_to_display(&self, rect: &PdfRect) -> [f32; 4] {
        let corners = [
            self.to_display(rect.left().value, rect.bottom().value),
            self.to_display(rect.right().value, rect.top().value),
            self.to_display(rect.left().value, rect.top().value),
            self.to_display(rect.right().value, rect.bottom().value),
        ];
        let min_x = corners.iter().map(|c| c.0).fold(f32::MAX, f32::min);
        let max_x = corners.iter().map(|c| c.0).fold(f32::MIN, f32::max);
        let min_y = corners.iter().map(|c| c.1).fold(f32::MAX, f32::min);
        let max_y = corners.iter().map(|c| c.1).fold(f32::MIN, f32::max);
        [min_x, min_y, max_x - min_x, max_y - min_y]
    }

    /// Matrix that places an object's local origin at display point (dx, dy) — the local +y axis points
    /// "up" on screen — rotated `angle` degrees counter-clockwise as seen on screen, scaled by (sx, sy).
    pub fn placement(&self, dx: f32, dy: f32, angle_deg: f32, sx: f32, sy: f32) -> PdfMatrix {
        let (ux, uy) = self.to_user(dx, dy);
        let theta = (angle_deg + self.rotation as f32).to_radians();
        let (s, c) = theta.sin_cos();
        PdfMatrix::new(c * sx, s * sx, -s * sy, c * sy, ux, uy)
    }
}

/// Helvetica-compatible text measurement using the bundled Liberation Sans metrics.
pub fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    use ab_glyph::{Font, ScaleFont};
    let font = if bold { crate::fonts::sans_bold() } else { crate::fonts::sans_regular() };
    let scaled = font.as_scaled(ab_glyph::PxScale::from(size));
    // ab_glyph scales by height (ascent - descent); convert to em-based scaling like PDF fonts use.
    let em = font.units_per_em().unwrap_or(2048.0);
    let height_units = font.ascent_unscaled() - font.descent_unscaled();
    let k = height_units / em;
    let mut width = 0.0;
    let mut previous = None;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(prev) = previous {
            width += scaled.kern(prev, id);
        }
        width += scaled.h_advance(id);
        previous = Some(id);
    }
    width * k
}

/// True when every character can be drawn with a standard-14 PDF font (WinAnsi).
pub fn is_win_ansi(text: &str) -> bool {
    text.chars().all(|c| (c as u32) < 0x100 || "€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(rotation: i32) -> PageFrame {
        PageFrame { left: 0.0, bottom: 0.0, width: 600.0, height: 800.0, rotation }
    }

    #[test]
    fn round_trip_all_rotations() {
        for r in [0, 90, 180, 270] {
            let f = frame(r);
            for (x, y) in [(10.0, 20.0), (300.0, 5.0), (0.0, 0.0)] {
                let (ux, uy) = f.to_user(x, y);
                let (bx, by) = f.to_display(ux, uy);
                assert!((bx - x).abs() < 0.01 && (by - y).abs() < 0.01, "rotation {r}: {x},{y} -> {ux},{uy} -> {bx},{by}");
            }
        }
        // Top-left of the display is the user-space top-left for an unrotated page.
        assert_eq!(frame(0).to_user(0.0, 0.0), (0.0, 800.0));
        // For a page rotated 90° clockwise the display top-left is the user-space origin.
        assert_eq!(frame(90).to_user(0.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn measures_text() {
        let w = text_width("Hello", 12.0, false);
        assert!(w > 20.0 && w < 40.0, "{w}");
    }
}
