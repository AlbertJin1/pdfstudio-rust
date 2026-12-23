//! PDFium runtime binding.
//!
//! PDF Studio loads PDFium once per process and shares a single `'static` handle. With pdfium-render's
//! `thread_safe` feature every call is serialized through a mutex, so background jobs and the UI thread can
//! both use it safely (documents themselves are never sent between threads).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result, anyhow};
use pdfium_render::prelude::*;

static PDFIUM: OnceLock<Result<Pdfium, String>> = OnceLock::new();

/// Returns the shared PDFium instance, binding it on first use.
pub fn pdfium() -> Result<&'static Pdfium> {
    PDFIUM.get_or_init(|| bind().map_err(|error| format!("{error:#}"))).as_ref().map_err(|message| anyhow!("PDF engine unavailable: {message}"))
}

pub fn is_available() -> bool {
    pdfium().is_ok()
}

fn bind() -> Result<Pdfium> {
    let mut tried = Vec::new();
    for candidate in candidate_paths() {
        if candidate.exists() {
            match Pdfium::bind_to_library(&candidate) {
                Ok(bindings) => return Ok(Pdfium::new(bindings)),
                Err(error) => tried.push(format!("{}: {error}", candidate.display())),
            }
        }
    }
    match Pdfium::bind_to_system_library() {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        Err(error) => {
            tried.push(format!("system library: {error}"));
            Err(anyhow!("could not load the PDFium library ({})", tried.join("; ")))
        }
    }
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let name = Pdfium::pdfium_platform_library_name();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join(&name));
            paths.push(dir.join("resources").join(&name));
        }
    }
    // The data folder of the user; the temporary folder only where Windows denies writing there.
    if let Ok(path) = extract_embedded(&crate::paths::data_dir()).or_else(|_| extract_embedded(&std::env::temp_dir().join("PDF Studio"))) {
        paths.push(path);
    }
    if let Ok(dir) = std::env::current_dir() {
        paths.push(dir.join(&name));
    }
    paths
}

#[cfg(embedded_pdfium)]
fn extract_embedded(root: &Path) -> Result<PathBuf> {
    static BYTES: &[u8] = include_bytes!(env!("PDFSTUDIO_PDFIUM_PATH"));
    let dir = root.join("runtime").join(env!("PDFSTUDIO_PDFIUM_SHA"));
    let target = dir.join(env!("PDFSTUDIO_PDFIUM_NAME"));
    if target.exists() && std::fs::metadata(&target).map(|m| m.len() as usize == BYTES.len()).unwrap_or(false) {
        return Ok(target);
    }
    std::fs::create_dir_all(&dir).context("creating the PDF engine folder")?;
    let temp = dir.join(format!("{}.tmp-{}", env!("PDFSTUDIO_PDFIUM_NAME"), std::process::id()));
    std::fs::write(&temp, BYTES).context("extracting the PDF engine")?;
    if std::fs::rename(&temp, &target).is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    // Remove engines extracted by older builds.
    if let Some(parent) = dir.parent() {
        if let Ok(entries) = std::fs::read_dir(parent) {
            for entry in entries.flatten() {
                if entry.path() != dir {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            }
        }
    }
    Ok(target)
}

#[cfg(not(embedded_pdfium))]
fn extract_embedded(_root: &Path) -> Result<PathBuf> {
    Err(anyhow!("no embedded engine"))
}

/// Loads a PDF from memory, mapping password failures to a recognizable error.
pub fn load(bytes: &[u8], password: Option<&str>) -> Result<PdfDocument<'static>> {
    let pdfium = pdfium()?;
    pdfium.load_pdf_from_byte_vec(bytes.to_vec(), password).map_err(map_load_error)
}

pub fn load_file(path: &Path, password: Option<&str>) -> Result<PdfDocument<'static>> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    load(&bytes, password)
}

pub const PASSWORD_REQUIRED: &str = "PASSWORD_REQUIRED";

fn map_load_error(error: PdfiumError) -> anyhow::Error {
    let text = format!("{error:?}");
    if text.contains("PasswordError") || text.contains("Password") {
        anyhow!(PASSWORD_REQUIRED)
    } else if text.contains("FormatError") || text.contains("Format") {
        anyhow!("The file is not a valid PDF or it is damaged.")
    } else {
        anyhow!("PDF could not be opened: {text}")
    }
}

pub fn is_password_error(error: &anyhow::Error) -> bool {
    error.to_string().contains(PASSWORD_REQUIRED)
}
