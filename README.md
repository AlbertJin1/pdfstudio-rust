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
- **Edits existing content in the PDF itself**: double-click text to retype it (kept in the document's own font when
  its glyphs allow, otherwise a matching standard font at the same position/size/colour), change size, colour,
  bold/italic; move, resize or delete existing text and images. The original objects are really changed/removed —
  not covered with a patch.
- Add text (click for a line, drag for a wrapping box; Helvetica/Times/Courier, bold/italic, any Unicode via embedded
  fonts), images, signatures (draw / type / upload, saved for reuse), highlight (multiply blend), underline,
  strikeout, freehand, rectangle, oval, line, whiteout, status stamps and sticky notes.
- Select, move, resize with handles, marquee select, snapping guides, rulers, nudge with arrows, duplicate, z-order,
  per-item properties, zoom/fit, page thumbnails, full undo/redo. **Save as** writes a new PDF; the original is never
  overwritten.

**Convert**
- **PDF → Word**: *Editable* (paragraphs with fonts/sizes/colours/alignment/indents and real vertical spacing, ruled
  grids rebuilt as **native Word tables** incl. merged cells, pictures in place), *Exact layout* (page artwork behind
  positioned editable text frames), *Page pictures*, *Automatic* (editable + OCR or picture for scanned pages).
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

**Photo Editing** (own tab) — crop with aspect presets, rotate, flip, resize, brightness/contrast/saturation, blur,
black & white, sepia, text watermark (position/size/opacity/colour), export JPG/PNG/WebP without EXIF/GPS, save one
or all, apply settings to all photos.

**Interface** — follows the Electron design: custom title bar with document tabs, breadcrumb bar, collapsible
sidebar (`Ctrl+B`), card-based Overview, Convert and workspace screens.

**App** — light/dark/system theme, six accents, text size, density, high contrast, reduced motion; quick tour (F1);
keyboard shortcuts dialog; recent activity; About with developer signature.

**Universal App Monitor** (same contract as the Electron/C# clients, through `client-gateway.php`) — usage sessions
(open / 60 s heartbeat / close) with an offline queue, device access policy with lock screen (cached so a disabled
device stays locked offline; errors never change state), verified updates (SHA-256 + size, ZIP package or raw EXE,
staged then "Update now / Later"), and in-app reviews after 30 minutes of use. Data files keep the Electron names in
`%APPDATA%\PDF Studio` so upgraded PCs keep their install ID. Set `PDFSTUDIO_NO_MONITOR=1` to disable all Monitor
traffic for development.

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
├── engine.rs            PDFium binding (embedded DLL extraction, password errors)
├── workspace.rs         sources, page list, selection, undo/redo
├── pdf/                 compose · render · split · images · compress · secure (lopdf, AES-256)
│                        word_export (PDF→DOCX) · word_import (DOCX→PDF) · edit (Edit PDF engine) · geometry
├── imaging.rs           format conversion, photo pipeline, watermark text
├── ocr.rs               Windows OCR / Tesseract
├── services/            monitor (telemetry/access/updates/reviews) · history
└── ui/                  app shell · views · modals · editor · photo · signature · theme · widgets · icons · jobs · thumbs
```

Long operations run on worker threads with a progress overlay; thumbnails and editor pages render on background
threads so the UI stays responsive.

**UI test driver** — `cargo build --release --features uidriver` makes a developer build that replays a script of
clicks and keys against the real window and saves screenshots (see the header of `src/ui/driver.rs`). Never ship it.

## Known limitations

- Whiteout and cover blocks are visual, not secure redaction (the dialogs say so). Deleting an existing text object in
  Edit PDF does remove it from the page content.
- When an edited word needs characters the original embedded font subset doesn't contain (or a different weight), the
  replacement uses Helvetica/Times/Courier (or bundled Liberation for non-Latin text) at the same position and size.
- WebP output is lossless (size limits are met by reducing dimensions). HEIC input is not supported.
- PDF → Word does not reconstruct borderless tables or semantic headers/footers.
- The chunked delta updater of the Electron build is replaced by a verified full download (ZIP when the Monitor
  offers it).

Third-party notices: PDFium (`vendor/pdfium/licenses`), Liberation fonts (`assets/fonts/LICENSE-Liberation.txt`, SIL OFL).
