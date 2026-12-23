# Changelog

<!-- Everything under a version heading is sent as its release notes: one line per item, at most 3900 characters. -->

## 4.0.1 — Design Studio

A whole new part of PDF Studio for making slides, posters, cards and posts, and a bar with the date and time.

### Design Studio (new)
- Make slides, posters, price signs, menus, cards and posts from 103 templates, 26 page sizes or your own size.
- See all pages of a template in any of 32 styles before you use it, or add single pages to your design.
- Everything is a layer: move, resize, turn, group, lock, hide, rename and reorder it, with guides that snap.
- 129 ready-made components, 34 pictures painted in your colours, 89 shapes, icons, tables, QR codes and drawing.
- 14 kinds of charts, 10 patterns, bent and curved lines, and ready-made styles for shapes, text, pictures, tables and charts.
- Save your own components and templates, also from SVG files and pictures.
- Text effects such as neon, sticker and bent text. Copy the style of a layer to others.
- Find and replace, slide numbers, and slides from an Excel list, for example badges or price labels.
- Present on the whole screen, in the window, or with notes and the next slide on your own screen while the audience sees the slides.
- 12 transitions, layers that come in on a click, slides that go on by themselves, a pen and a laser pointer.
- See all slides at once with F6 to sort, copy, hide or delete several together.
- Export as PDF with real text, PowerPoint you can edit, PNG, JPG, a moving GIF or a handout to print. Open PowerPoint files and PDFs as designs.
- Designs are saved by themselves.

### Look and feel
- A bar along the bottom of the window shows the date, the time and the developer. Click the name for About.

### Fixed
- Presenting covers the whole screen, also when the window was maximized, and the window comes back as it was.
- The choices in Split, PDF to Word and Export react to a click again after the dialog has moved.
- PowerPoint opens designs with arc lines, and shows patterns the way they look here.

## 4.0.0 — Rust edition

PDF Studio rebuilt as a fast native Windows app. Your settings and saved signatures from version 3 are kept.

### Edit PDF
- Click a paragraph and type: it rewraps as you type and keeps its font, colour, size and position.
- Format selected words with any installed font; find and replace; copy, paste, align and stack items.
- Replace, crop, turn, mirror or save the images in a PDF. Highlight, underline and strikeout follow the text.
- All pages scroll in one view, with thumbnails to reorder, rotate, insert, duplicate, extract and delete pages.
- The original file is never overwritten; `Ctrl+S` updates the copy you saved.

### Converting
- PDF to Word creates real headings, lists, tables, columns, headers, footers, page numbers and links, or an exact layout.
- Word to PDF uses Microsoft Word or LibreOffice when installed, and a built-in converter otherwise.
- Text recognition (OCR) works without extra software, using Windows.
- Compress to a percentage or a size in MB. Merged and split PDFs share images and fonts, so they are smaller.
- The format converter tells you when an image fails or a size limit cannot be met.

### Look and feel
- 14 accent colours and 9 colour themes, or set your own with a picker or a colour code and save them.
- Buttons, fields, switches, lists and menus redesigned with new icons and consistent alignment.
- A startup splash appears at once and closing is immediate. Animations can be turned off with Reduce motion.
- Slim scroll bars beside the content instead of on top of it.
- Notifications have Open, Show in folder and Undo buttons, and wait while you point at them.
- Panels in Edit PDF and Photo Editing can be collapsed and resized.
- A new About window, with the app's files, update check and details for support in one place.
- The guided tour points at the real controls, and clicking outside a dialog closes it.
- Opening PDF Studio again brings the open window forward and loads the file there.

### Changed
- `Ctrl+B` collapses the sidebar; a blank page is now `Ctrl+Shift+N`. The page inspector is replaced by buttons on each page.
- Updates replace the app in place, keep its name and folder, and remove the old file.
- The company logo is removed.
