# PDF Studio 4 — Rust edition

PDF Studio rebuilt from the Electron/React app (3.0.10) as a **native Rust desktop app**. The interface uses
[egui](https://github.com/emilk/egui) (immediate-mode GPU UI via `eframe`, OpenGL backend), PDF work runs on
**PDFium** (the engine inside Chrome) through `pdfium-render`, and low-level PDF rewriting (metadata, lossless
optimization, AES-256 encryption, image recompression) uses `lopdf`.

The release is still a **single portable `PdfStudio.exe`** with no installer: the PDFium engine is embedded in the EXE
and extracted to `%APPDATA%\PDF Studio\runtime\` on first launch.

## Build on Windows

1. Install Rust from <https://rustup.rs> (default **MSVC** toolchain; it installs the Visual Studio Build Tools it needs).
2. Double-click **`build.bat`** (or run it from a terminal).

The result is `publish\PdfStudio.exe` — the only file in `publish\`. If `signing\sign.ps1` exists, `build.bat`
Authenticode-signs the EXE with it (same setup as the earlier builds).

`vendor\pdfium\windows\pdfium.dll` (PDFium 159.0.8152 x64, from bblanchon/pdfium-binaries) is already included; if it
is missing, `build.bat` downloads it. To develop: `cargo run --release`.

| Command | What it does |
|---|---|
| `build.bat` | Release build → `publish\PdfStudio.exe` |
| `release.bat` | Builds, checks the version and changelog, then uploads to the Monitor (`noupload` skips that). The key comes from `PDFSTUDIO_MONITOR_KEY`, `monitor-key.txt` (ignored by git) or a prompt |
| `run-dev.bat` | Runs the app from source (`cargo run --release`) |
| `cargo test --release` | Unit + engine tests (generate fixtures first, below) |

Engine tests use generated documents: `python tools\make_fixtures.py target\fixtures` (needs `pip install reportlab python-docx pillow`).

## What's included

**Workspace**
- Open PDFs, images (PNG, JPG, WebP, BMP, GIF, TIFF) and Word `.docx` together; drag & drop anywhere, or `Ctrl+O`.
  Password-protected PDFs prompt for their password.
- Page grid with thumbnails: click / `Ctrl`-click / `Shift`-click selection, drag-to-reorder, context menu, search,
  per-card move/rotate/delete buttons and a fullscreen preview with zoom.
- Rotate, duplicate, delete (with confirmation), reverse, insert blank pages, add text or cover blocks to selected
  pages, undo/redo for every change.

**Merge & export** — current order or selected pages only; keep page sizes or fit everything to A3/A4/A5/Folio/Letter/
Legal (pages stay vector, orientation follows each page); diagonal DRAFT / CONFIDENTIAL / INTERNAL USE ONLY / custom
watermark with colour, opacity, angle and live preview; page numbers; title/author metadata; lossless optimization
(object streams, stream compression, unused-object pruning) or compact/smallest raster modes; **AES-256** open
password (verified with `qpdf`).

**Edit PDF** (own tab, stays open while you switch)
- **Edits existing content in the PDF itself**: click a paragraph and type. It rewraps as you type and keeps the
  document's own fonts when their glyphs allow, otherwise a matching installed or bundled font. Select words to
  change font, size, colour, bold or italic; set alignment and line spacing; drag the side handles to change the
  width. The original objects are really changed or removed, not covered with a patch.
- **Images**: move, resize, replace, crop, turn, mirror, save as a file.
- **Pages**: all pages scroll in one view. Drag thumbnails to reorder; rotate, duplicate, delete, extract, insert a
  blank page or another PDF.
- Find and replace across the document (`Ctrl+F`).
- Add text, images, signatures (draw / type / upload, saved for reuse), highlight, underline and strikeout that
  follow the text, freehand, rectangle, oval, line, whiteout, status stamps and sticky notes.
- Multiple selection, align and distribute, stacking order, snapping guides, rulers, copy and paste, right-click
  menus, full undo/redo. **Save** writes a new PDF and then keeps that copy up to date; the original is never
  overwritten.

**Convert**
- **PDF → Word**: *Editable* rebuilds the document with real Word content: headings, paragraphs with their fonts,
  sizes, colours, alignment and spacing, bulleted and numbered lists, **native tables** (merged cells, shading,
  borderless ones too), columns, headers and footers with page numbers, links, contents lines and pictures. *Exact
  layout* puts editable text frames over the page artwork, *Page pictures* keeps every page as an image, *Automatic*
  is editable, with OCR or a picture for scanned pages.
- **Word → PDF**: Microsoft Word (when installed, exact), LibreOffice, or the built-in renderer (paragraph styles,
  headings, lists, tables, images, page size/margins, page breaks).
- **PDF → images** (PNG/JPG, 96–300 DPI, all/selected/range), **Split** (every page / every N / ranges, into a new
  folder), **Images → PDF**.
- **Format converter**: JPG/PNG/WebP/BMP, max dimensions, **size limit** (quality search then downscale), flags and
  strips GPS/EXIF.
- **Image → text** (OCR) with the Windows built-in recognizer (or Tesseract when installed), language picker,
  copy/save `.txt`.

**Compress PDF** — analysis (images, fonts, annotations, links, forms, signatures, scan detection); presets from
Lossless to Ultra or a **target as % of the original or in MB**; image optimizer that downsamples each image to the
DPI it is actually displayed at, JPEG for photos / lossless for flat artwork, grayscale option, duplicate-image
merging; optional Ghostscript second engine; optional raster fallback; integrity check (page count/sizes, text,
links) and before/after preview. Example from the tests: a 6.0 MB image PDF → 89 KB with all text intact.

**Design Studio** (own tab) — slides, posters, signs, menus, cards, documents and social posts built from layers.
103 templates (presentations with 6 to 8 pages, social media, print, cards, documents) that can be seen with all pages in any
style before one is used; single pages can be added to an open design. 26 page sizes or your own in pixels, mm or inches,
17 slide layouts, 32 styles (colours and fonts for the whole design, shuffle, light or dark), 34 painted pictures that take
on the colours of the design, and 129 ready-made components. Your own components come from layers, SVG, pictures or files and
can be renamed, changed, copied and shared; designs can be kept as templates. Text with rich formatting, lists, eight
effects and a bend; 89 shapes, straight, bent and curved lines, icons, pictures with crop, frames and corrections, tables,
14 kinds of charts, 10 patterns, ready-made styles for every kind of layer, QR codes, pen,
highlighter and eraser. Move, resize, rotate, snap, align, space evenly, group, lock, hide, rename and reorder layers;
shadows, opacity, gradients, links and entrances; copy a style; undo for everything. Find and replace, slide numbers and
footer, and slides from a list (`{Name}` on the slide, rows from Excel or CSV). See all slides at once (`F6`) to sort, copy or hide them.
Present full screen, in the window or with a speaker view for a second screen: 12 transitions, entrances on click, slides
that go on by themselves, pen, laser pointer and notes. Export to PDF (vector, searchable text), PowerPoint (editable text,
shapes and tables), PNG, JPG, a moving GIF or a handout with several slides on a page, or send it
to the workspace or Edit PDF. Opens `.psdesign`, `.pptx` and PDF files. Designs save themselves in
`%APPDATA%\PDF Studio\designs`, components in `components` and templates in `templates` next to it.

**Photo Editing** (own tab) — crop with aspect presets, rotate, flip, resize, brightness/contrast/saturation, blur,
black & white, sepia, text watermark (position/size/opacity/colour), export JPG/PNG/WebP without EXIF/GPS, save one
or all, apply settings to all photos.

**Interface** — follows the Electron design: custom title bar with document tabs, status bar with date, time and developer, breadcrumb bar, collapsible
sidebar (`Ctrl+B`), card-based Overview, Convert and workspace screens. The sidebar and the side panels of Edit PDF,
Design Studio and Photo Editing can be resized by dragging their edge and collapsed; the app remembers it. Dialogs close with `Esc` or a
click outside them.

**App** — light/dark/system theme, six accents, text size, density, high contrast, reduced motion; guided tour that points at the real controls (F1);
keyboard shortcuts dialog; recent activity; About with developer signature.

**Universal App Monitor** (same contract as the Electron/C# clients, through `client-gateway.php`) — usage sessions
(open / 60 s heartbeat / close) with an offline queue, device access policy with lock screen (cached so a disabled
device stays locked offline; errors never change state), verified updates (SHA-256 + size, ZIP package or raw EXE,
staged then "Update now / Later"), and in-app reviews after 30 minutes of use. Data files keep the Electron names in
`%APPDATA%\PDF Studio` so upgraded PCs keep their install ID. Set `PDFSTUDIO_NO_MONITOR=1` to disable all Monitor
traffic for development.

**Where data is kept.** Everything the app stores is in `%APPDATA%\PDF Studio` (Roaming) of the signed-in user: settings,
signatures, recent sources, the extracted engine, downloaded updates and logs (`update.log`, `crash.log`).

The folder, its subfolders and `settings.json` are created at the first start. *About* shows the path and opens it.

**Updating from version 3.** Publish version 4 on the Monitor as usual. Version 3 downloads and verifies it, and version 4
then takes the place of the old EXE under the same name and removes the old file. On its first start it copies the
settings and signatures of version 3 (`src/legacy.rs`); version 3's own data is only read.

Command line: `PdfStudio.exe files…` adds files to the workspace, `--edit file.pdf` opens Edit PDF,
`--photo images…` opens Photo Editing.

## Optional helpers

| Helper | Used for | Without it |
|---|---|---|
| Tesseract OCR (`tesseract.exe` on PATH, in `C:\Program Files\Tesseract-OCR`, or an `ocr` folder next to the EXE) | More OCR languages | The Windows built-in recognizer |
| Microsoft Word or LibreOffice | Highest-fidelity Word → PDF | Built-in renderer |
| Ghostscript (`gswin64c.exe`) | Second compression engine | Built-in optimizer only |

## Architecture

```text
src/
├── main.rs              entry point (panic log → %APPDATA%\PDF Studio\crash.log)
├── update.rs            replaces the EXE (from version 3 and 4) and cleans up
├── legacy.rs            reads the settings and signatures of version 3
├── instance.rs          one running copy per user
├── engine.rs            PDFium binding (embedded DLL extraction, password errors)
├── workspace.rs         sources, page list, selection, undo/redo
├── pdf/                 compose · render · split · images · compress · secure (lopdf, AES-256)
│                        word_export (PDF→DOCX) · word_import (DOCX→PDF) · edit (Edit PDF engine) · geometry
├── design/              Design Studio engine: layers, text, shapes, charts, templates, renderer, PDF and PowerPoint
├── imaging.rs           format conversion, photo pipeline, watermark text
├── ocr.rs               Windows OCR / Tesseract
├── services/            monitor (telemetry/access/updates/reviews) · history
└── ui/                  app shell · views · modals · editor · design · photo · signature · theme · widgets · icons · jobs · thumbs
```

Long operations run on worker threads with a progress overlay; thumbnails and editor pages render on background
threads so the UI stays responsive.

**UI test driver** — `cargo build --release --features uidriver` makes a developer build that replays a script of
clicks and keys against the real window and saves screenshots (see the header of `src/ui/driver.rs`). Never ship it.

## Known limitations

- Whiteout and cover blocks are visual, not secure redaction (the dialogs say so). Deleting an existing text object in
  Edit PDF does remove it from the page content.
- When an edited word needs characters the original embedded font subset doesn't contain (or a different weight), the
  matching installed font is used, or Helvetica/Times/Courier/Liberation when there is none.
- Text is edited paragraph by paragraph: text that grows does not push the paragraphs below it down. Scanned pages
  have no editable text, and content inside a PDF form group cannot be edited piece by piece.
- A password-protected PDF edited in Edit PDF is saved without its password (the app says so).
- WebP output is lossless (size limits are met by reducing dimensions). HEIC input is not supported.
- PDF → Word rebuilds the structure from the look of the page, so unusual layouts can need touching up. *Exact layout*
  is the safer choice for those.
- The chunked delta updater of the Electron build is replaced by a verified full download (ZIP when the Monitor
  offers it).

Third-party notices: PDFium (`vendor/pdfium/licenses`), Liberation fonts (`assets/fonts/LICENSE-Liberation.txt`, SIL OFL),
Lucide icon outlines (`vendor/lucide/LICENSE`, ISC).
