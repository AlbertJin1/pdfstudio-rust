use super::render::Xf;
use super::templates::{self, Layout};
use super::*;

fn photo() -> Vec<u8> {
    let img = image::RgbImage::from_fn(640, 400, |x, y| image::Rgb([(x / 3) as u8, (y / 2) as u8, 120]));
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(&img).unwrap();
    out
}

fn named(name: &str) -> Design {
    templates::all()[all_index(name)].make(None)
}

/// Every kind of layer on one design.
fn sample() -> Design {
    let mut d = named("Sales report");
    let asset = d.add_picture(&photo(), "photo.jpg").unwrap();
    let picture = Picture { asset: asset.clone(), crop: [0.1, 0.1, 0.8, 0.8], mask: ShapeKind::Heart, adjust: Adjust { saturation: -1.0, ..Default::default() }, ..Default::default() };
    let ink = Ink { points: (0..20).map(|i| [i as f32 / 19.0, (i as f32).sin() * 0.5 + 0.5]).collect(), color: [200, 0, 0], width: 8.0 };
    let mut extra = Slide { picture: asset, picture_alpha: 0.4, notes: "Say hello & <smile>".into(), ..Default::default() };
    extra.items = vec![
        Item { angle: 20.0, shadow: Some(Shadow::default()), opacity: 0.8, link: "example.com".into(), ..Item::new(200.0, 200.0, 500.0, 400.0, Kind::Picture(picture)) },
        Item { flip: [true, false], ..Item::new(900.0, 200.0, 300.0, 200.0, Kind::Ink(ink)) },
        Item::new(900.0, 600.0, 300.0, 200.0, Kind::Shape(Shape { kind: ShapeKind::Cloud, fill: Fill::Gradient { from: [255, 0, 0], to: [0, 0, 255], angle: 30.0, radial: false }, border: Border { width: 6.0, color: [0; 3], dash: Dash::Dashed }, text: Text::plain("Żółty 100%", Style::default()), ..Default::default() })),
    ];
    d.slides.push(extra);
    d
}

#[test]
fn templates_layouts_and_components_can_be_drawn() {
    for t in templates::all() {
        let d = t.make(None);
        assert!(!d.slides.is_empty());
        let c = render::slide(&d.slides[0], &d.assets, d.size, 0.2, false);
        assert!(c.px.iter().any(|p| *p != c.px[0]), "{} is empty", t.name);
        if let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") {
            for (i, s) in d.slides.iter().enumerate() {
                let k = 480.0 / d.size[0].max(d.size[1]);
                render::slide(s, &d.assets, d.size, k, false).into_image().save(std::path::Path::new(&dir).join(format!("t-{}-{i}.png", t.name))).unwrap();
            }
        }
    }
    for i in 0..templates::look_count() {
        let look = templates::look(i);
        for (n, c) in look.colors.iter().enumerate() {
            assert!(!look.colors[..n].contains(c), "{}: a colour twice", templates::look_name(i));
        }
    }
    let look = templates::look(0);
    for (layout, _) in Layout::ALL {
        let s = templates::slide(layout, &look, templates::decor_for(&look));
        assert_eq!(s.items.is_empty(), layout == Layout::Blank);
        for text in s.items.iter().filter(|i| matches!(i.kind, Kind::Text(_))) {
            let b = text.bounds();
            assert!(b[2] <= 1921.0 && b[3] <= 1081.0, "{layout:?}: {} leaves the slide", text.label());
        }
    }
}

#[test]
fn components_can_be_drawn() {
    let look = templates::look(if std::env::var_os("PDFSTUDIO_DESIGN_OUT").is_some() { 16 } else { 0 });
    let mut all = Vec::new();
    for (i, part) in parts::PARTS.iter().enumerate() {
        assert!(parts::GROUPS.contains(&part.group), "{}", part.name);
        let (items, assets) = parts::make(i, &look);
        let b = bounds_of(&items.iter().flat_map(|i| i.corners()).collect::<Vec<_>>());
        assert!(b[2] <= 1921.0 && b[3] <= 1081.0, "{} is too large", part.name);
        let size = [b[2] + 40.0, b[3] + 40.0];
        let s = Slide { items: items.into_iter().map(|i| Item { x: i.x + 20.0, y: i.y + 20.0, ..i }).collect(), ..Default::default() };
        let image = render::slide(&s, &assets, size, 380.0 / size[0].max(size[1]), false).into_image();
        assert!(image.pixels().any(|p| *p != *image.get_pixel(0, 0)), "{} is empty", part.name);
        all.push(image);
    }
    for (n, part) in all.chunks(30).enumerate() {
        sheet(&format!("parts{n}"), part, 6, [300, 220]);
    }
}

#[test]
fn icons_stay_on_their_grid() {
    for (name, _, lines) in icons::all() {
        assert!(!lines.is_empty(), "{name}");
        for p in lines.iter().flat_map(|l| &l.0) {
            assert!(p.iter().all(|v| (0.5..=23.5).contains(v)), "{name} {p:?}");
        }
    }
}

#[test]
fn a_filled_rectangle_covers_what_it_should() {
    let mut s = Slide::default();
    s.items.push(Item::new(10.0, 10.0, 20.0, 20.0, Kind::Shape(Shape { fill: Fill::Solid([255, 0, 0]), ..Default::default() })));
    s.items.push(Item { opacity: 0.5, ..Item::new(50.5, 10.0, 20.0, 20.0, Kind::Shape(Shape { fill: Fill::Solid([0, 0, 0]), ..Default::default() })) });
    let c = render::slide(&s, &Assets::new(), [100.0, 40.0], 1.0, false);
    let at = |x: usize, y: usize| c.px[y * 100 + x];
    assert_eq!((at(9, 15), at(10, 10), at(29, 29), at(30, 15)), ([255; 4], [255, 0, 0, 255], [255, 0, 0, 255], [255; 4]));
    assert!((126..=129).contains(&at(60, 15)[0]) && (190..=193).contains(&at(50, 15)[0]), "{:?} {:?}", at(60, 15), at(50, 15));
}

#[test]
fn text_breaks_and_finds_its_carets() {
    let mut t = Text::plain("one two three four five six\nseven", Style { size: 20.0, ..Default::default() });
    let l = t.layout(120.0);
    assert!(l.lines.len() > 2 && l.lines.iter().all(|x| x.width <= 120.1));
    assert_eq!(l.lines[0].start, 0);
    assert!(l.lines.windows(2).all(|w| w[1].start == w[0].end || w[1].start == w[0].end + 1));
    let n = t.string().chars().count();
    for i in 0..=n {
        let line = &l.lines[l.line_of(i)];
        assert_eq!(l.index_at(l.x_of(i) + 0.01, line.top + 1.0), i);
    }
    // A word wider than the box is broken, and an empty text still has a line.
    t = Text::plain("Donaudampfschifffahrtsgesellschaft", Style { size: 40.0, ..Default::default() });
    assert!(t.layout(100.0).lines.len() > 3);
    assert_eq!(Text::plain("", Style::default()).layout(100.0).lines.len(), 1);
    let chars = t.chars();
    t.set_chars(&chars[..3], &Style::default());
    assert_eq!(t.string(), "Don");
}

#[test]
fn turned_layers_find_their_points() {
    let item = Item { angle: 33.0, ..Item::new(100.0, 50.0, 200.0, 80.0, Kind::Shape(Shape::default())) };
    let p = item.local(item.place([20.0, 70.0]));
    assert!((p[0] - 20.0).abs() < 0.01 && (p[1] - 70.0).abs() < 0.01);
    let q = Xf::of(&item).at([20.0, 70.0]);
    let r = item.place([20.0, 70.0]);
    assert!((q[0] - r[0]).abs() < 0.01 && (q[1] - r[1]).abs() < 0.01);
}

#[test]
fn files_come_back_as_they_were() {
    let d = sample();
    let bytes = store::write(&d).unwrap();
    let back = store::read(&bytes).unwrap();
    assert!(back.same_as(&d.state()));
    assert_eq!(back.assets.len(), 1);
    assert!(store::read(b"no design").is_err());
}

#[test]
fn a_new_look_changes_colors_and_fonts() {
    let mut d = named("Business pitch");
    let look = templates::look(2);
    d.restyle(look.clone());
    assert_eq!(d.slides[0].fill, Fill::Solid(look.colors[0]));
    assert!(d.slides.iter().flat_map(|s| &s.items).filter_map(|i| i.text()).all(|t| t.runs.iter().all(|r| r.style.font == look.heading || r.text.is_empty())));
    d.resize([1080.0, 1080.0], 0.5);
    assert!(d.slides[1].items.iter().filter(|i| matches!(i.kind, Kind::Text(_))).all(|i| i.bounds()[2] <= 1081.0));
}

#[test]
fn pdf_has_real_text_and_links() {
    let d = sample();
    let all: Vec<usize> = (0..d.slides.len()).collect();
    let bytes = pdf::write(&d, &all, |_| {}).unwrap();
    if let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("sample.pdf"), &bytes).unwrap();
    }
    let doc = crate::engine::load(&bytes, None).unwrap();
    assert_eq!(doc.pages().len() as usize, d.slides.len());
    let page = doc.pages().get(0).unwrap();
    assert!((page.width().value - 960.0).abs() < 0.1);
    assert!(page.text().unwrap().all().contains("Sales report"));
    let last = doc.pages().get(d.slides.len() as i32 - 1).unwrap();
    assert!(last.text().unwrap().all().contains("Żółty"));
    assert_eq!(last.links().len(), 1);
    // The PDF looks like the slide on screen.
    for (i, slide) in d.slides.iter().enumerate() {
        let page = doc.pages().get(i as i32).unwrap();
        let ours = render::slide(slide, &d.assets, d.size, 0.25, false).into_image();
        let theirs = crate::pdf::render::render_page_scaled(&page, 0.5, 0).unwrap();
        assert_eq!(ours.width(), theirs.width());
        let total: u64 = ours.pixels().zip(theirs.pixels()).map(|(a, b)| (0..3).map(|n| a[n].abs_diff(b[n]) as u64).sum::<u64>()).sum();
        let mean = total as f64 / (ours.width() * ours.height() * 3) as f64;
        assert!(mean < 3.0, "slide {}: differs by {mean:.2}", i + 1);
    }
}

#[test]
fn powerpoint_files_can_be_opened_again() {
    let d = sample();
    let all: Vec<usize> = (0..d.slides.len()).collect();
    let bytes = pptx::write(&d, &all, |_| {}).unwrap();
    if let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("sample.pptx"), &bytes).unwrap();
        for t in templates::all() {
            let d = t.make(None);
            let all: Vec<usize> = (0..d.slides.len()).collect();
            std::fs::write(std::path::Path::new(&dir).join(format!("{}.pptx", t.name)), pptx::write(&d, &all, |_| {}).unwrap()).unwrap();
        }
    }
    let (back, lost) = pptx_in::read(&bytes, "sample").unwrap();
    assert_eq!((lost, back.slides.len()), (0, d.slides.len()));
    assert_eq!(back.slides.last().unwrap().notes, "Say hello & <smile>");
    assert!((back.size[0] - 1920.0).abs() < 1.0 && (back.pt - 0.5).abs() < 0.001);
    for (i, (a, b)) in d.slides.iter().zip(&back.slides).enumerate() {
        let draw = |s: &Slide, d: &Design| render::slide(s, &d.assets, d.size, 0.25, false).into_image();
        let (x, y) = (draw(a, &d), draw(b, &back));
        if let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") {
            y.save(std::path::Path::new(&dir).join(format!("back{}.png", i + 1))).unwrap();
        }
        let total: u64 = x.pixels().zip(y.pixels()).map(|(a, b)| (0..3).map(|n| a[n].abs_diff(b[n]) as u64).sum::<u64>()).sum();
        let mean = total as f64 / (x.width() * x.height() * 3) as f64;
        assert!(mean < 6.0, "slide {}: differs by {mean:.2}", i + 1);
    }
}

/// Pictures next to each other, for looking at results (`PDFSTUDIO_DESIGN_OUT`).
fn sheet(name: &str, pictures: &[image::RgbaImage], columns: usize, cell: [u32; 2]) {
    let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") else { return };
    let rows = pictures.len().div_ceil(columns) as u32;
    let mut out = image::RgbaImage::from_pixel(columns as u32 * (cell[0] + 8) + 8, rows * (cell[1] + 8) + 8, image::Rgba([120, 124, 132, 255]));
    for (i, p) in pictures.iter().enumerate() {
        let k = (cell[0] as f32 / p.width() as f32).min(cell[1] as f32 / p.height() as f32);
        let small = image::imageops::resize(p, (p.width() as f32 * k) as u32, (p.height() as f32 * k) as u32, image::imageops::FilterType::Triangle);
        let (x, y) = ((i % columns) as u32 * (cell[0] + 8) + 8 + (cell[0] - small.width()) / 2, (i / columns) as u32 * (cell[1] + 8) + 8);
        image::imageops::overlay(&mut out, &small, x as i64, y as i64);
    }
    out.save(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
}

#[test]
fn pictures_are_painted_and_change_with_the_colors() {
    let seeing = std::env::var_os("PDFSTUDIO_DESIGN_OUT").is_some();
    if seeing {
        art::set_detail(100);
    }
    for look in if seeing { vec![1] } else { vec![0] } {
        let c = art::colors(&templates::look(look));
        let all: Vec<image::RgbaImage> = art::Art::ALL
            .iter()
            .map(|a| {
                let t = std::time::Instant::now();
                let (name, asset) = art::asset(art::SAMPLE, *a, &c, 640.0, 480.0);
                if seeing {
                    println!("{a:?} {} ms", t.elapsed().as_millis());
                }
                assert!(art::is_sample(&name));
                let img = asset.levels()[0].clone();
                assert!(img.pixels().any(|p| p.0[0].abs_diff(img.get_pixel(0, 0).0[0]) > 8), "{a:?} is empty");
                img
            })
            .collect();
        sheet(&format!("art{look}"), &all, 6, [300, 225]);
    }
}

#[test]
fn premium_templates_are_complete() {
    let seeing = std::env::var_os("PDFSTUDIO_DESIGN_OUT").is_some();
    if seeing {
        art::set_detail(40);
    }
    let all: Vec<&templates::Template> = templates::all().iter().filter(|t| t.premium()).collect();
    let only = std::env::var("PDFSTUDIO_DESIGN_ONLY").unwrap_or_default();
    // Painting takes most of the time, so the designs are made side by side.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (pictures, wrong) = (std::sync::Mutex::new(Vec::new()), std::sync::Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(t) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if !t.name.contains(&only) {
                        continue;
                    }
                    let d = t.make(None);
                    assert_eq!((d.slides.len(), d.size), (t.count(), t.size()));
                    let mut out = Vec::new();
                    for (n, slide) in d.slides.iter().enumerate() {
                        let page = format!("{} {}", t.name, n + 1);
                        for i in &slide.items {
                            match &i.kind {
                                Kind::Text(_) => {
                                    let b = i.bounds();
                                    if b[0] < -30.0 || b[1] < -60.0 || b[2] > d.size[0] + 30.0 || b[3] > d.size[1] + 30.0 {
                                        wrong.lock().unwrap().push(format!("{page}: \"{}\" leaves the page {b:?}", i.label()));
                                    }
                                }
                                Kind::Icon(a) => assert!(icons::all().iter().any(|x| x.0 == a.name), "{page}: no icon {}", a.name),
                                Kind::Picture(p) => assert!(p.asset.is_empty() || d.assets.contains_key(&p.asset), "{page}: a picture is missing"),
                                _ => {}
                            }
                        }
                        let k = if seeing { 560.0 } else { 160.0 } / d.size[0].max(d.size[1]);
                        out.push(render::slide(slide, &d.assets, d.size, k, false).into_image());
                    }
                    pictures.lock().unwrap().push((t.name, t.group, d.size, out));
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    let mut all = pictures.into_inner().unwrap();
    all.sort_by_key(|p| all_index(p.0));
    let decks: Vec<_> = all.iter().filter(|p| p.1 == "Presentations").flat_map(|p| p.3.clone()).collect();
    for (n, part) in decks.chunks(12).enumerate() {
        sheet(&format!("deck{n}"), part, 3, [560, 315]);
    }
    let rest: Vec<_> = all.iter().filter(|p| p.1 != "Presentations").flat_map(|p| p.3.clone()).collect();
    for (n, part) in rest.chunks(10).enumerate() {
        sheet(&format!("single{n}"), part, 5, [380, 500]);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn all_index(name: &str) -> usize {
    templates::all().iter().position(|t| t.name == name).unwrap_or(0)
}

/// A slide for every text effect, straight and bent.
fn effects() -> Design {
    use super::text::{Effect, Style, Text};
    let (a, b) = ([90, 60, 220], [250, 190, 40]);
    let all = [Effect::None, Effect::Outline, Effect::Highlight(b), Effect::Splice(b), Effect::Echo(b), Effect::Glitch(a, b), Effect::Block(b), Effect::Sticker(b), Effect::Neon(a)];
    let mut d = Design { slides: Vec::new(), ..Default::default() };
    for curve in [0.0, 0.45, -0.45] {
        let mut slide = Slide { fill: Fill::Solid([245, 244, 250]), ..Default::default() };
        for (i, effect) in all.into_iter().enumerate() {
            let text = Text { effect, curve, ..Text::plain("Big sale\nthis week", Style { size: 80.0, color: [30, 20, 60], ..Default::default() }) };
            let mut item = Item::new(60.0 + (i % 3) as f32 * 620.0, 40.0 + (i / 3) as f32 * 350.0, 560.0, 100.0, Kind::Text(text));
            item.fit();
            slide.items.push(item);
        }
        d.slides.push(slide);
    }
    d
}

#[test]
fn text_effects_are_the_same_in_the_pdf() {
    let d = effects();
    let bytes = pdf::write(&d, &[0, 1, 2], |_| {}).unwrap();
    let doc = crate::engine::load(&bytes, None).unwrap();
    for (i, slide) in d.slides.iter().enumerate() {
        let page = doc.pages().get(i as i32).unwrap();
        let ours = render::slide(slide, &d.assets, d.size, 0.5, false).into_image();
        let theirs = crate::pdf::render::render_page_scaled(&page, 1.0, 0).unwrap();
        if let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") {
            ours.save(std::path::Path::new(&dir).join(format!("effects{i}.png"))).unwrap();
            theirs.save(std::path::Path::new(&dir).join(format!("effects{i}-pdf.png"))).unwrap();
        }
        let total: u64 = ours.pixels().zip(theirs.pixels()).map(|(a, b)| (0..3).map(|n| a[n].abs_diff(b[n]) as u64).sum::<u64>()).sum();
        let mean = total as f64 / (ours.width() * ours.height() * 3) as f64;
        assert!(mean < 3.0, "slide {i}: differs by {mean:.2}");
    }
    let (back, _) = pptx_in::read(&pptx::write(&d, &[0, 1, 2], |_| {}).unwrap(), "effects").unwrap();
    assert!(back.slides.iter().all(|s| s.items.iter().filter(|i| i.text().is_some_and(|t| t.string().contains("Big sale"))).count() >= 9));
}

#[test]
fn bent_text_stays_in_its_box() {
    use super::text::{Style, Text};
    for words in ["Round", "The shape of\nwhat comes next", "what comes next\nnow", "one\ntwo\nthree and more"] {
        for curve in [0.1, 0.3, 0.5, 0.9, 1.0, -0.1, -0.5, -1.0] {
            let mut item = Item::new(0.0, 0.0, 700.0, 10.0, Kind::Text(Text { curve, ..Text::plain(words, Style { size: 60.0, ..Default::default() }) }));
            item.fit();
            let layout = item.text().unwrap().layout(item.w);
            for line in &layout.lines {
                for g in &line.glyphs {
                    let [x, y] = layout.spot(g.x + g.advance / 2.0, line.base).at;
                    assert!(x > -2.0 && x < item.w + 2.0 && y > 0.0 && y < item.h + 2.0, "{words:?} bent by {curve}: {} at {x:.0},{y:.0} in {:.0}x{:.0}", g.ch, item.w, item.h);
                }
            }
        }
    }
}

/// Templates open with sketches. A file made before the pictures are ready must still have the full ones.
#[test]
fn sketches_are_painted_when_a_file_is_read() {
    let t = templates::all().iter().find(|t| t.name == "Quote" && t.premium()).unwrap();
    let mut d = art::quickly(|| t.make(None));
    let waiting = art::promote(&mut d.slides, &mut d.assets);
    assert!(!waiting.is_empty() && waiting.iter().all(|n| d.assets.contains_key(n)));
    let sketch = d.assets[&waiting[0]].size;
    let back = store::read(&store::write_without(&d, &waiting.iter().cloned().collect()).unwrap()).unwrap();
    assert!(back.assets[&waiting[0]].size[0] > sketch[0]);
    assert!(back.used().iter().all(|n| back.assets.contains_key(*n)));
}

#[test]
fn counts_in_the_readme_are_right() {
    let counts = [
        (templates::all().len(), "templates"),
        (templates::SIZES.len(), "page sizes"),
        (templates::look_count(), "styles"),
        (parts::PARTS.len(), "ready-made components"),
        (art::Art::ALL.len(), "painted pictures"),
    ];
    let readme = include_str!("../../README.md").split_whitespace().collect::<Vec<_>>().join(" ");
    for (n, what) in counts {
        println!("{n} {what}");
    }
    for (n, what) in counts {
        assert!(readme.contains(&format!("{n} {what}")), "README.md should say {n} {what}");
    }
}

/// One slide with every shape, one with patterns and lines and one with every kind of chart.
fn objects() -> Design {
    let look = templates::look(0);
    let mut shapes = Slide::default();
    for (i, kind) in ShapeKind::ALL.iter().enumerate() {
        let [w, h] = kind.proportions();
        let (x, y) = (20.0 + (i % 13) as f32 * 146.0, 20.0 + (i / 13) as f32 * 150.0);
        let border = if i % 2 == 0 { Border { width: 3.0, color: [30, 30, 40], dash: Dash::Solid } } else { Border::default() };
        shapes.items.push(Item::new(x, y, 88.0 * w, 100.0 * h, Kind::Shape(Shape { kind: *kind, fill: Fill::Solid(look.colors[4]), border, ..Default::default() })));
    }
    let mut marks = Slide { fill: Fill::Pattern { pattern: Pattern::Grid, ink: [225, 228, 236], paper: [255; 3], size: 60.0 }, ..Default::default() };
    for (i, (pattern, _, _)) in Pattern::ALL.into_iter().enumerate() {
        let fill = Fill::Pattern { pattern, ink: look.colors[4], paper: [235, 236, 255], size: 40.0 };
        let kind = [ShapeKind::Rect, ShapeKind::Ellipse, ShapeKind::Star5][i % 3];
        marks.items.push(Item { angle: if i == 4 { 20.0 } else { 0.0 }, ..Item::new(40.0 + (i % 5) as f32 * 370.0, 40.0 + (i / 5) as f32 * 290.0, 320.0, 240.0, Kind::Shape(Shape { kind, fill, radius: 30.0, ..Default::default() })) });
    }
    let ends = [([0.0, 0.0], [220.0, 120.0]), ([0.0, 0.0], [90.0, 260.0]), ([220.0, 160.0], [0.0, 0.0]), ([0.0, 200.0], [90.0, 0.0])];
    for (w, way) in [Way::Elbow, Way::Curve, Way::Arc].into_iter().enumerate() {
        for (i, (a, b)) in ends.into_iter().enumerate() {
            let at = |p: P| [40.0 + p[0] + (w * 4 + i) as f32 * 150.0, 680.0 + p[1]];
            let line = Line { stroke: Border { width: 7.0, color: look.colors[5], dash: if i == 1 { Dash::Dashed } else { Dash::Solid } }, start: if i == 2 { Tip::Circle } else { Tip::None }, end: Tip::Arrow, way };
            marks.items.push(super::pptx_in::line_between(at(a), at(b), line));
        }
    }
    for (w, way) in [Way::Tree, Way::Corner].into_iter().enumerate() {
        for (i, (a, b)) in ends.into_iter().enumerate() {
            let at = |p: P| [40.0 + p[0] * 0.8 + (w * 4 + i) as f32 * 230.0, 970.0 + p[1] * 0.35];
            let line = Line { stroke: Border { width: 5.0, color: look.colors[4], dash: Dash::Solid }, end: Tip::Arrow, way, ..Default::default() };
            marks.items.push(super::pptx_in::line_between(at(a), at(b), line));
        }
    }
    let mut charts = Slide::default();
    for (i, (kind, _)) in chart::ChartKind::ALL.into_iter().enumerate() {
        let series = if kind.round() { vec![chart::Series { name: "Share".into(), values: vec![92.0, 64.0, 38.0, 21.0] }] } else { [[42.0, 55.0, 61.0, 78.0], [38.0, 41.0, 52.0, 57.0], [20.0, 34.0, 30.0, 45.0]].iter().enumerate().map(|(n, v)| chart::Series { name: format!("Year {n}"), values: v.to_vec() }).collect() };
        let c = chart::Chart { kind, series, size: 15.0, legend: true, ..Default::default() };
        charts.items.push(Item::new(20.0 + (i % 5) as f32 * 378.0, 20.0 + (i / 5) as f32 * 350.0, 350.0, 320.0, Kind::Chart(c)));
    }
    Design { slides: vec![shapes, marks, charts], size: [1920.0, 1080.0], ..named("Objects") }
}

#[test]
fn objects_are_the_same_in_the_pdf_and_in_powerpoint() {
    let design = objects();
    let bytes = pdf::write(&design, &[0, 1, 2], |_| {}).unwrap();
    let doc = crate::engine::load(&bytes, None).unwrap();
    for (i, slide) in design.slides.iter().enumerate() {
        let page = doc.pages().get(i as i32).unwrap();
        let ours = render::slide(slide, &design.assets, design.size, 0.5, false).into_image();
        let theirs = crate::pdf::render::render_page_scaled(&page, 1.0, 0).unwrap();
        if let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") {
            render::slide(slide, &design.assets, design.size, 1.0, false).into_image().save(std::path::Path::new(&dir).join(format!("objects{i}.png"))).unwrap();
        }
        let total: u64 = ours.pixels().zip(theirs.pixels()).map(|(a, b)| (0..3).map(|n| a[n].abs_diff(b[n]) as u64).sum::<u64>()).sum();
        let mean = total as f64 / (ours.width() * ours.height() * 3) as f64;
        assert!(mean < 3.0, "slide {i}: differs by {mean:.2}");
    }
    let slides = pptx::write(&design, &[0, 1, 2], |_| {}).unwrap();
    if let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("objects.pptx"), &slides).unwrap();
    }
    let back = pptx_in::read(&slides, "x").unwrap().0;
    let of = |d: &Design| {
        d.slides[1]
            .items
            .iter()
            .filter_map(|i| match &i.kind {
                Kind::Line(l) => Some((l.way, [i.place([0.0, i.h / 2.0]), i.place([i.w, i.h / 2.0])].map(|p| p.map(|v| v.round())))),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let same = of(&design).into_iter().zip(of(&back)).filter(|(a, b)| a.0 == b.0 && (0..4).all(|n| (a.1[n / 2][n % 2] - b.1[n / 2][n % 2]).abs() <= 1.0)).count();
    // One steep line that starts downwards looks the same as one with corners, and is found again as that.
    assert_eq!(same, of(&design).len() - 1, "{same}: {:?} {:?}", of(&design), of(&back));
    let fills = |d: &Design| d.slides[1].items.iter().filter_map(|i| if let Kind::Shape(Shape { fill: Fill::Pattern { pattern, ink, paper, size }, .. }) = i.kind { Some((pattern, ink, paper, size.round())) } else { None }).collect::<Vec<_>>();
    assert_eq!(fills(&design), fills(&back));
    let patterns = fills(&back).len();
    assert_eq!((patterns, matches!(back.slides[1].fill, Fill::Pattern { pattern: Pattern::Grid, .. })), (10, true));
}

#[test]
fn handouts_and_moving_pictures_hold_every_slide() {
    let mut d = sample();
    d.slides[0].notes = "Welcome everybody.\n".repeat(60);
    let all: Vec<usize> = (0..d.slides.len()).collect();
    for (sheet, name) in handout::Sheet::ALL {
        let pages = handout::make(&d, &all, sheet, |_| {}).unwrap();
        let shown = pages.slides.iter().flat_map(|s| &s.items).filter(|i| matches!(i.kind, Kind::Picture(_))).count();
        assert_eq!(shown, all.len(), "{name}");
        assert!(pages.slides.iter().flat_map(|s| &s.items).all(|i| i.y + i.h <= pages.size[1] && i.x + i.w <= pages.size[0]), "{name}");
        let looks: Vec<image::RgbaImage> = pages.slides.iter().map(|s| render::slide(s, &pages.assets, pages.size, 0.6, false).into_image()).collect();
        sheet_of(name, &looks);
        assert!(pdf::write(&pages, &(0..pages.slides.len()).collect::<Vec<_>>(), |_| {}).unwrap().len() > 5000);
    }
    let bytes = handout::gif(&d, &all[..2], 1.5, |_| {}).unwrap();
    let frames = image::AnimationDecoder::into_frames(image::codecs::gif::GifDecoder::new(std::io::Cursor::new(&bytes)).unwrap()).collect_frames().unwrap();
    assert_eq!((frames.len(), frames[0].delay().numer_denom_ms().0), (2, 1500));
}

fn sheet_of(name: &str, looks: &[image::RgbaImage]) {
    sheet(&format!("handout-{}", name.to_lowercase().replace(' ', "-")), looks, 3, [476, 674]);
}

#[test]
fn layers_come_in_step_by_step() {
    let mut s = Slide::default();
    for i in 0..4 {
        s.items.push(Item { entrance: Entrance::Fade, on_click: i > 0, group: (i > 1).then_some(9), ..Item::new(0.0, 0.0, 10.0, 10.0, Kind::Shape(Shape::default())) });
    }
    let steps = show::Steps::of(&s);
    // Members of a group come together.
    assert_eq!(steps.clicks, 2);
    let at = |i: usize, done: usize, t: f32| steps.progress(&s.items[i], done, t);
    assert_eq!((at(0, 0, 99.0), at(1, 0, 99.0), at(2, 1, 99.0)), (1.0, 0.0, 0.0));
    assert_eq!((at(1, 1, 99.0), at(2, 2, 99.0), at(3, 2, 99.0)), (1.0, 1.0, 1.0));
    let copy = s.duplicate();
    assert_eq!(show::pairs(&s, &copy).len(), 4);
}

#[test]
fn every_transition_is_kept_by_powerpoint_files() {
    let mut design = Design { slides: Vec::new(), ..named("Transitions") };
    for (n, (way, name)) in Transition::ALL.into_iter().enumerate() {
        let shade = |k: usize| (60 + (n * k) % 150) as u8;
        let mut s = Slide { fill: Fill::Solid([shade(67), shade(41), shade(97)]), transition: way, ..Default::default() };
        let label = text::Text::plain(&format!("{n} {name}"), text::Style { size: 130.0, color: [255; 3], ..Default::default() });
        s.items.push(Item::new(100.0 + 60.0 * (n % 4) as f32, 120.0 + 180.0 * (n % 5) as f32, 1600.0, 180.0, Kind::Text(label)));
        // On every slide, so that it can move from one to the next.
        s.items.push(Item { name: "Star".into(), ..Item::new(100.0 + 130.0 * n as f32, 700.0 - 300.0 * (n % 2) as f32, 240.0, 240.0, Kind::Shape(Shape { kind: ShapeKind::Star5, fill: Fill::Solid([255, 210, 60]), ..Default::default() })) });
        design.slides.push(s);
    }
    let all: Vec<usize> = (0..design.slides.len()).collect();
    let bytes = pptx::write(&design, &all, |_| {}).unwrap();
    if let Some(dir) = std::env::var_os("PDFSTUDIO_DESIGN_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("transitions.pptx"), &bytes).unwrap();
        std::fs::write(std::path::Path::new(&dir).join("transitions.psdesign"), store::write(&design).unwrap()).unwrap();
    }
    let back = pptx_in::read(&bytes, "x").unwrap().0;
    assert_eq!(back.slides.len(), design.slides.len());
    for (a, b) in design.slides.iter().zip(&back.slides) {
        // PowerPoint 2010 and older know no morph, so it is written as a fade.
        let wanted = if a.transition == Transition::Morph { Transition::Fade } else { a.transition };
        assert_eq!(b.transition, wanted);
    }
}
