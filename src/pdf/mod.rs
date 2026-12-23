//! PDF operations built on PDFium (rendering, composing, editing) and lopdf (low-level object rewriting).

pub mod blocks;
pub mod compose;
pub mod compress;
pub mod edit;
pub mod geometry;
pub mod images;
pub mod ownfont;
pub mod pages;
pub mod render;
pub mod secure;
pub mod split;
pub mod word_export;
pub mod word_import;

use anyhow::Result;
use pdfium_render::prelude::*;

/// Basic facts about a PDF file, used by pickers and dialogs.
#[derive(Clone, Debug, Default)]
pub struct PdfInfo {
    pub pages: usize,
    pub title: String,
    pub encrypted: bool,
}

pub fn probe(bytes: &[u8], password: Option<&str>) -> Result<PdfInfo> {
    let doc = crate::engine::load(bytes, password)?;
    let title = doc.metadata().get(PdfDocumentMetadataTagType::Title).map(|t| t.value().to_string()).unwrap_or_default();
    Ok(PdfInfo { pages: doc.pages().len() as usize, title, encrypted: password.is_some() })
}

pub fn producer() -> String {
    format!("PDF Studio {}", env!("CARGO_PKG_VERSION"))
}
