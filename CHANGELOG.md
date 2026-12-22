# Changelog

## Unreleased

- Interface redesigned to match the Electron app: custom title bar and tabs, breadcrumb bar, collapsible sidebar,
  new Overview, Page workspace, Convert and Recent sources screens; dialog actions stay visible on long dialogs.
- Keyboard: `Ctrl+B` now collapses the sidebar (blank page moved to `Ctrl+Shift+N`); added export-selected,
  invert, move and range-selection shortcuts. The page inspector panel was removed in favour of card actions.
- OCR works without Tesseract, using the recognizer built into Windows.
- Fixed: `Enter` did nothing in the PDF password prompt.
- Fixed: merged and split PDFs stored a separate copy of shared images and fonts for every page.

## 4.0.0 — Rust edition

Complete rebuild of PDF Studio 3.0.10 (Electron + React + Tailwind) as a native Rust application.

- New native shell: egui/eframe interface with the same layout (title tabs, sidebar, Overview, Page workspace,
  Convert, Recent sources, Settings) and persistent **Edit PDF** and **Photo Editing** tabs.
- PDF engine moved from PDF.js + pdf-lib + QPDF/WASM + Ghostscript/WASM to PDFium + lopdf, embedded in the single
  portable EXE.
- Edit PDF now changes existing text and images inside the PDF content (in-place text replacement with font
  fallback, real deletion, move/scale) instead of covering them with overlays.
- Paper-size fitting keeps pages vector (form XObjects) and follows each page's orientation.
- PDF → Word: native tables with merged cells, vertical spacing, alignment and indents, exact-layout mode with
  editable frames over page artwork, OCR for scanned pages.
- Compression: per-image DPI targeting from on-page placement, % or MB targets, duplicate merging, integrity check.
- Word → PDF: Microsoft Word / LibreOffice when present, otherwise a built-in renderer.
- Universal App Monitor client ported (telemetry, access policy and lock screen, verified updates, reviews) using the
  same `%APPDATA%\PDF Studio` files as the Electron build.
