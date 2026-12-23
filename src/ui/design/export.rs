//! Dialog that saves a design as PDF, PowerPoint, pictures or a design file.

use std::path::PathBuf;
use std::sync::Arc;

use crate::design::{Design, art, handout, pdf, pptx, render, store};
use crate::prefs::Prefs;
use crate::ui::app::{App, Mode};
use crate::ui::icons::Icon;
use crate::ui::jobs::Apply;
use crate::ui::{modals, widgets};
use crate::util;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Pdf,
    Pptx,
    Png,
    Jpg,
    Gif,
    Handout,
    Design,
}

pub struct Export {
    design: Design,
    page: usize,
    format: Format,
    only_this: bool,
    /// Pixels per unit.
    scale: f32,
    quality: u8,
    clear: bool,
    open: bool,
    sheet: handout::Sheet,
    seconds: f32,
}

impl Export {
    pub fn new(design: &Design, page: usize, prefs: &Prefs) -> Self {
        Self { design: design.clone(), page, format: Format::Pdf, only_this: false, scale: 1.0, quality: 90, clear: false, sheet: Default::default(), seconds: 3.0, open: prefs.open_after_export }
    }

    fn slides(&self) -> Vec<usize> {
        if self.only_this { vec![self.page] } else { (0..self.design.slides.len()).collect() }
    }

    fn file_name(&self) -> String {
        util::clean_stem(&self.design.name, "Design")
    }
}

pub fn show(s: &mut Export, ctx: &egui::Context, app: &mut App) -> bool {
    #[derive(PartialEq)]
    enum Go {
        No,
        Save,
        Workspace,
        Edit,
    }
    let mut go = Go::No;
    let (_, close) = modals::dialog(ctx, "design-export", "Design Studio", "Export", 620.0, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        for (format, title, note) in [
            (Format::Pdf, "PDF", "Sharp at every size, with real text and links. Best for printing and sending."),
            (Format::Pptx, "PowerPoint", "Texts, shapes, pictures and tables stay editable in PowerPoint."),
            (Format::Png, "PNG pictures", "One picture per slide without loss. Best for social media."),
            (Format::Jpg, "JPG pictures", "One smaller picture per slide."),
            (Format::Gif, "Moving picture", "A GIF that shows one slide after the other, for chats and websites."),
            (Format::Handout, "Handout", "A PDF to print, with several slides on a page or with your notes."),
            (Format::Design, "Design file", "The design with all its layers, for another computer."),
        ] {
            if widgets::choice_row(ui, s.format == format, title, note, |_| {}) {
                s.format = format;
            }
        }
        ui.add_space(4.0);
        if s.design.slides.len() > 1 && s.format != Format::Design {
            let all = format!("All {} slides", s.design.slides.len());
            let this = format!("Only slide {}", s.page + 1);
            widgets::segmented_wide(ui, &mut s.only_this, &[(false, all.as_str()), (true, this.as_str())]);
        }
        if matches!(s.format, Format::Png | Format::Jpg) {
            ui.horizontal(|ui| {
                widgets::row_label(ui, "Size");
                let options: Vec<(f32, String)> = [0.5f32, 1.0, 1.5, 2.0, 3.0].into_iter().map(|k| (k, format!("{:.0} × {:.0} pixels", s.design.size[0] * k, s.design.size[1] * k))).collect();
                widgets::select(ui, "export-size", &mut s.scale, &options, 240.0);
            });
            if s.format == Format::Png {
                widgets::check(ui, &mut s.clear, "See-through background");
            } else {
                ui.horizontal(|ui| {
                    widgets::row_label(ui, "Quality");
                    widgets::quality(ui, &mut s.quality, 40..=100);
                });
            }
        }
        if s.format == Format::Handout {
            ui.horizontal(|ui| {
                widgets::row_label(ui, "On a page");
                let options: Vec<(handout::Sheet, String)> = handout::Sheet::ALL.iter().map(|o| (o.0, o.1.to_string())).collect();
                widgets::select(ui, "export-sheet", &mut s.sheet, &options, 300.0);
            });
        }
        if s.format == Format::Gif {
            widgets::slider_row(ui, "Each slide", &mut s.seconds, 0.5..=10.0, Some(3.0), " s", 1);
        }
        if s.format != Format::Design {
            widgets::check(ui, &mut s.open, "Open it afterwards");
        }
        widgets::footer(ui, |ui| {
            if widgets::button_ex(ui, Some(Icon::Download), "Export", widgets::Kind::Primary, true).clicked() {
                go = Go::Save;
            }
            if s.format == Format::Pdf {
                if widgets::button_ex(ui, Some(Icon::Layers), "To the workspace", widgets::Kind::Secondary, true).on_hover_text("Puts the pages into the page workspace, to merge them with other documents").clicked() {
                    go = Go::Workspace;
                }
                if widgets::button_ex(ui, Some(Icon::FilePen), "Edit PDF", widgets::Kind::Secondary, true).on_hover_text("Opens the pages in Edit PDF").clicked() {
                    go = Go::Edit;
                }
            }
        });
    });
    if go == Go::No || app.busy() {
        return !close;
    }
    let slides = s.slides();
    let mut design = s.design.clone();
    let name = s.file_name();
    if go != Go::Save {
        let repaint = ctx.clone();
        app.spawn(ctx, "Making the PDF", move |progress| {
            art::fill_missing(&mut design);
            let total = slides.len();
            let bytes = pdf::write(&design, &slides, |n| progress.step(format!("Slide {} of {total}", n + 1), n, total))?;
            let file = format!("{name}.pdf");
            if go == Go::Edit {
                return Ok(Box::new(move |app: &mut App| app.open_in_editor(&repaint, file, None, Arc::new(bytes), None)) as Apply);
            }
            let (source, pages) = crate::workspace::import_bytes(&file, None, bytes, None)?;
            Ok(Box::new(move |app: &mut App| {
                app.ws.add(source, pages);
                app.set_mode(Mode::Workspace);
            }) as Apply)
        });
        return false;
    }
    let (ext, filter) = match s.format {
        Format::Pdf => ("pdf", "PDF"),
        Format::Pptx => ("pptx", "PowerPoint presentation"),
        Format::Png => ("png", "PNG picture"),
        Format::Jpg => ("jpg", "JPG picture"),
        Format::Gif => ("gif", "GIF picture"),
        Format::Handout => ("pdf", "PDF"),
        Format::Design => (store::EXT, "PDF Studio design"),
    };
    let mut dialog = crate::ui::FileDialog::new().set_title("Export").add_filter(filter, &[ext]).set_file_name(format!("{name}{}.{ext}", if s.format == Format::Handout { " handout" } else { "" }));
    if !app.prefs.last_export_folder.is_empty() {
        dialog = dialog.set_directory(&app.prefs.last_export_folder);
    }
    let Some(path) = dialog.save_file() else { return true };
    let path = if util::extension(&path.to_string_lossy()) == ext { path } else { PathBuf::from(format!("{}.{ext}", path.display())) };
    if let Some(folder) = path.parent() {
        app.prefs.last_export_folder = folder.display().to_string();
        app.save_prefs();
    }
    let (sheet, seconds) = (s.sheet, s.seconds);
    let (format, scale, quality, clear, open) = (s.format, s.scale, s.quality, s.clear, s.open && s.format != Format::Design);
    app.spawn(ctx, "Exporting the design", move |progress| {
        art::fill_missing(&mut design);
        let total = slides.len();
        let step = |n: usize| progress.step(format!("Slide {} of {total}", n + 1), n, total);
        let mut first = path.clone();
        let text = match format {
            Format::Pdf => {
                crate::paths::write_atomic(&path, &pdf::write(&design, &slides, step)?)?;
                "Exported as PDF".to_string()
            }
            Format::Pptx => {
                crate::paths::write_atomic(&path, &pptx::write(&design, &slides, step)?)?;
                "Exported for PowerPoint".to_string()
            }
            Format::Handout => {
                let pages = handout::make(&design, &slides, sheet, step)?;
                let all: Vec<usize> = (0..pages.slides.len()).collect();
                crate::paths::write_atomic(&path, &pdf::write(&pages, &all, |_| {})?)?;
                "Handout saved".to_string()
            }
            Format::Gif => {
                crate::paths::write_atomic(&path, &handout::gif(&design, &slides, seconds, step)?)?;
                "Moving picture saved".to_string()
            }
            Format::Design => {
                crate::paths::write_atomic(&path, &store::write(&design)?)?;
                "Design file saved".to_string()
            }
            Format::Png | Format::Jpg => {
                let mut taken = Vec::new();
                for (n, i) in slides.iter().enumerate() {
                    step(n);
                    let image = render::slide(&design.slides[*i], &design.assets, design.size, scale, clear && format == Format::Png).into_image();
                    let mut bytes = Vec::new();
                    if format == Format::Png {
                        image::DynamicImage::ImageRgba8(image).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)?;
                    } else {
                        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality).encode_image(&image::DynamicImage::ImageRgba8(image).to_rgb8())?;
                    }
                    // Several slides get numbers, and no other file is written over.
                    let file = if total == 1 {
                        path.clone()
                    } else {
                        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        let named = |extra: String| path.with_file_name(format!("{stem} {}{extra}.{ext}", i + 1));
                        let mut file = named(String::new());
                        let mut k = 2;
                        while file.exists() || taken.contains(&file) {
                            file = named(format!(" ({k})"));
                            k += 1;
                        }
                        file
                    };
                    crate::paths::write_atomic(&file, &bytes)?;
                    if n == 0 {
                        first = file.clone();
                    }
                    taken.push(file);
                }
                if total == 1 { "Picture exported".into() } else { format!("{total} pictures exported") }
            }
        };
        Ok(Box::new(move |app: &mut App| {
            app.notify_saved(text, first.clone());
            if open {
                util::open_path(&first);
            }
        }) as Apply)
    });
    false
}
