//! Splitting a PDF into several files.

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use pdfium_render::prelude::*;

/// Writes one PDF per group into `folder` and returns the created files.
pub fn split_to_folder(bytes: &[u8], password: Option<&str>, groups: &[Vec<usize>], base: &str, folder: &Path, mut progress: impl FnMut(usize, usize)) -> Result<Vec<PathBuf>> {
    let pdfium = crate::engine::pdfium()?;
    let src = crate::engine::load(bytes, password)?;
    let total = src.pages().len() as usize;
    std::fs::create_dir_all(folder).map_err(|e| anyhow!("Could not create {}: {e}", folder.display()))?;
    let mut written = Vec::new();
    for (i, group) in groups.iter().enumerate() {
        progress(i, groups.len());
        let mut out = pdfium.create_new_pdf().map_err(|e| anyhow!("{e:?}"))?;
        for (dest, index) in group.iter().enumerate() {
            if *index >= total {
                return Err(anyhow!("Page {} is outside this document.", index + 1));
            }
            out.pages_mut().copy_page_from_document(&src, *index as PdfPageIndex, dest as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
        }
        let raw = out.save_to_bytes().map_err(|e| anyhow!("{e:?}"))?;
        let finished = super::secure::finalize(&raw, &super::secure::FinalizeOptions { title: Some(base.to_string()), optimize: true, ..Default::default() }).unwrap_or(raw);
        let name = crate::util::split_file_name(base, group, total);
        let path = crate::util::unique_path(folder, &name);
        std::fs::write(&path, finished).map_err(|e| anyhow!("Could not write {}: {e}", path.display()))?;
        written.push(path);
    }
    progress(groups.len(), groups.len());
    Ok(written)
}

/// Extracts the given pages (zero-based, in order) into a new PDF.
pub fn extract_pages(bytes: &[u8], password: Option<&str>, pages: &[usize]) -> Result<Vec<u8>> {
    let pdfium = crate::engine::pdfium()?;
    let src = crate::engine::load(bytes, password)?;
    let mut out = pdfium.create_new_pdf().map_err(|e| anyhow!("{e:?}"))?;
    for (dest, index) in pages.iter().enumerate() {
        out.pages_mut().copy_page_from_document(&src, *index as PdfPageIndex, dest as PdfPageIndex).map_err(|e| anyhow!("{e:?}"))?;
    }
    out.save_to_bytes().map_err(|e| anyhow!("{e:?}"))
}
