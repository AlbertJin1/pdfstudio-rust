//! Handouts to print, and slides as one moving picture.

use anyhow::Result;

use super::text::{Align, Style, Text};
use super::{Border, Dash, Design, Fill, Item, Kind, Picture, Shape, Slide, render};

/// How slides are put on the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sheet {
    Notes,
    #[default]
    Two,
    Lines,
    Four,
    Six,
    Nine,
}

impl Sheet {
    pub const ALL: [(Sheet, &'static str); 6] = [(Sheet::Notes, "One slide with your notes"), (Sheet::Two, "Two slides"), (Sheet::Lines, "Three slides with lines to write on"), (Sheet::Four, "Four slides"), (Sheet::Six, "Six slides"), (Sheet::Nine, "Nine slides")];

    fn grid(self) -> (usize, usize) {
        match self {
            Sheet::Notes => (1, 1),
            Sheet::Two => (1, 2),
            Sheet::Lines => (1, 3),
            Sheet::Four => (2, 2),
            Sheet::Six => (2, 3),
            Sheet::Nine => (3, 3),
        }
    }
}

/// A4 in units of which each is three quarters of a point.
const PAGE: [f32; 2] = [794.0, 1123.0];
const MARGIN: f32 = 56.0;
const GREY: [u8; 3] = [110, 114, 126];

/// Pages of a handout, as a design of its own.
pub fn make(design: &Design, slides: &[usize], sheet: Sheet, step: impl Fn(usize)) -> Result<Design> {
    let mut out = Design { name: design.name.clone(), size: PAGE, pt: 0.75, ..Default::default() };
    out.slides.clear();
    let font = design.look.body.clone();
    let say = |x: f32, y: f32, w: f32, text: &str, size: f32, color: [u8; 3], align: Align| {
        let mut item = Item::new(x, y, w, 10.0, Kind::Text(Text { align, leading: 1.35, ..Text::plain(text, Style { font: font.clone(), size, color, ..Default::default() }) }));
        item.fit();
        item
    };
    let (columns, rows) = sheet.grid();
    let each = columns * rows;
    let pages = slides.len().div_ceil(each);
    let room = [PAGE[0] - 2.0 * MARGIN, PAGE[1] - 2.0 * MARGIN - 60.0];
    let gap = 26.0;
    let cell = [(room[0] - gap * (columns as f32 - 1.0)) / columns as f32, (room[1] - gap * (rows as f32 - 1.0)) / rows as f32];
    let ratio = design.size[1] / design.size[0];
    for (p, group) in slides.chunks(each).enumerate() {
        let mut page = Slide { fill: Fill::Solid([255; 3]), ..Default::default() };
        page.items.push(say(MARGIN, 36.0, room[0] * 0.75, &design.name, 14.0, GREY, Align::Left));
        page.items.push(say(MARGIN + room[0] * 0.75, 36.0, room[0] * 0.25, &format!("{} / {pages}", p + 1), 14.0, GREY, Align::Right));
        for (n, i) in group.iter().enumerate() {
            step(p * each + n);
            let slide = &design.slides[*i];
            let (x, y) = (MARGIN + (n % columns) as f32 * (cell[0] + gap), MARGIN + 20.0 + (n / columns) as f32 * (cell[1] + gap));
            // Slides keep their proportions in the space that is left beside or below them.
            let most = [if sheet == Sheet::Lines { cell[0] * 0.56 } else { cell[0] }, if sheet == Sheet::Notes { cell[1] * 0.5 } else { cell[1] - 24.0 }];
            let w = most[0].min(most[1] / ratio);
            let h = w * ratio;
            // About 200 pixels per inch on paper.
            let scale = (w * 2.6 / design.size[0]).min(2.0);
            let image = image::DynamicImage::ImageRgba8(render::slide(slide, &design.assets, design.size, scale, false).into_image()).to_rgb8();
            let mut bytes = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 92).encode_image(&image)?;
            let key = out.add_picture(&bytes, &format!("slide{i}.jpg"))?;
            let left = if sheet == Sheet::Lines { x } else { x + (cell[0] - w) / 2.0 };
            let border = Border { width: 1.0, color: [190, 194, 204], dash: Dash::Solid };
            page.items.push(Item::new(left, y, w, h, Kind::Picture(Picture { asset: key, border, ..Default::default() })));
            page.items.push(say(left, y + h + 4.0, w, &format!("{}", i + 1), 12.0, GREY, Align::Center));
            match sheet {
                Sheet::Notes => {
                    let mut notes = say(x, y + h + 40.0, cell[0], if slide.notes.trim().is_empty() { "No notes" } else { slide.notes.trim() }, 17.0, if slide.notes.trim().is_empty() { GREY } else { [30, 32, 40] }, Align::Left);
                    // Long notes get smaller letters until they fit on the page.
                    let mut size = 17.0;
                    while notes.y + notes.h > PAGE[1] - 40.0 && size > 6.0 {
                        size -= 0.5;
                        if let Some(t) = notes.text_mut() {
                            t.restyle(|s| s.size = size);
                        }
                        notes.fit();
                    }
                    page.items.push(notes);
                }
                Sheet::Lines => {
                    let from = x + w + 24.0;
                    for l in 0..((h / 30.0) as usize).max(3) {
                        let at = y + 26.0 + l as f32 * 30.0;
                        page.items.push(Item::new(from, at, x + cell[0] - from, 1.0, Kind::Shape(Shape { fill: Fill::Solid([200, 204, 214]), ..Default::default() })));
                    }
                }
                _ => {}
            }
        }
        out.slides.push(page);
    }
    Ok(out)
}

/// Slides one after the other as a GIF, at most 1080 pixels wide.
pub fn gif(design: &Design, slides: &[usize], seconds: f32, step: impl Fn(usize)) -> Result<Vec<u8>> {
    use image::codecs::gif::{GifEncoder, Repeat};
    let scale = (1080.0 / design.size[0].max(design.size[1])).min(1.0);
    let mut out = Vec::new();
    {
        let mut encoder = GifEncoder::new_with_speed(&mut out, 8);
        encoder.set_repeat(Repeat::Infinite)?;
        for (n, i) in slides.iter().enumerate() {
            step(n);
            let slide = &design.slides[*i];
            let image = render::slide(slide, &design.assets, design.size, scale, false).into_image();
            // A slide with a time of its own keeps it.
            let time = if slide.seconds > 0.0 { slide.seconds } else { seconds };
            encoder.encode_frame(image::Frame::from_parts(image, 0, 0, image::Delay::from_numer_denom_ms((time * 1000.0) as u32, 1)))?;
        }
    }
    Ok(out)
}
