//! Page-level changes to a whole document (order, rotation, copies, blank pages) made on the page tree, so
//! form fields, links, bookmarks and everything else in the file are kept.

use anyhow::{Result, anyhow, bail};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use pdfium_render::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub enum PageSlot {
    /// Page `index` of the current document, turned clockwise by `rotate` degrees.
    Keep { index: usize, rotate: i32 },
    Blank { width: f32, height: f32 },
}

impl PageSlot {
    pub fn keep(index: usize) -> Self {
        PageSlot::Keep { index, rotate: 0 }
    }
}

/// Opens a document for structural editing. Protected files are decrypted in memory.
fn open(bytes: &[u8], password: Option<&str>) -> Result<Document> {
    let mut doc = match password {
        Some(password) => Document::load_from_with_options(bytes, lopdf::LoadOptions::with_password(password)),
        None => Document::load_mem(bytes),
    }
    .map_err(|e| anyhow!("The PDF structure could not be read: {e}"))?;
    if doc.is_encrypted() && doc.encryption_state.is_none() {
        doc.decrypt("").map_err(|e| anyhow!("The PDF could not be decrypted: {e}"))?;
    }
    doc.trailer.remove(b"Encrypt");
    doc.encryption_state = None;
    Ok(doc)
}

/// Attribute a page may inherit from its parents.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut id = page;
    for _ in 0..64 {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(value) = dict.get(key) {
            return Some(value.clone());
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// Rewrites the page list as described by `plan`. The result is not encrypted.
pub fn arrange(bytes: &[u8], password: Option<&str>, plan: &[PageSlot]) -> Result<Vec<u8>> {
    if plan.is_empty() {
        bail!("A document needs at least one page.");
    }
    let mut doc = open(bytes, password)?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let root = doc.catalog().and_then(|c| c.get(b"Pages")).and_then(|p| p.as_reference()).map_err(|e| anyhow!("The PDF has no page tree: {e}"))?;
    let mut used = std::collections::HashSet::new();
    let mut kids = Vec::with_capacity(plan.len());
    for slot in plan {
        let id = match slot {
            PageSlot::Keep { index, rotate } => {
                let source = *pages.get(*index).ok_or_else(|| anyhow!("Page {} does not exist.", index + 1))?;
                let mut dict = doc.get_dictionary(source).map_err(|e| anyhow!("Page {}: {e}", index + 1))?.clone();
                for key in [b"Resources".as_slice(), b"MediaBox", b"CropBox", b"Rotate"] {
                    if !dict.has(key)
                        && let Some(value) = inherited(&doc, source, key)
                    {
                        dict.set(key, value);
                    }
                }
                if *rotate != 0 {
                    let current = dict.get(b"Rotate").ok().and_then(|r| doc.dereference(r).ok()).and_then(|(_, r)| r.as_i64().ok()).unwrap_or(0);
                    dict.set("Rotate", (current + *rotate as i64).rem_euclid(360));
                }
                dict.set("Parent", root);
                if used.insert(source) {
                    doc.objects.insert(source, Object::Dictionary(dict));
                    source
                } else {
                    // A copy shares content and resources; its annotations stay with the first page.
                    dict.remove(b"Annots");
                    doc.add_object(dict)
                }
            }
            PageSlot::Blank { width, height } => {
                let contents = doc.add_object(Stream::new(Dictionary::new(), Vec::new()));
                doc.add_object(dictionary! {
                    "Type" => "Page",
                    "Parent" => root,
                    "MediaBox" => vec![0.into(), 0.into(), Object::Real(*width), Object::Real(*height)],
                    "Resources" => Dictionary::new(),
                    "Contents" => contents,
                })
            }
        };
        kids.push(Object::Reference(id));
    }
    let tree = doc.get_object_mut(root).and_then(|o| o.as_dict_mut()).map_err(|e| anyhow!("{e}"))?;
    tree.set("Count", kids.len() as i64);
    tree.set("Kids", kids);
    for key in [b"Rotate".as_slice(), b"MediaBox", b"CropBox"] {
        tree.remove(key);
    }
    let mut out = Vec::with_capacity(bytes.len());
    doc.save_to(&mut out).map_err(|e| anyhow!("The pages could not be saved: {e}"))?;
    // What was written must open again before it replaces the document being edited.
    let check = crate::engine::load(&out, None)?;
    if check.pages().len() as usize != plan.len() {
        bail!("The page list could not be rebuilt for this PDF.");
    }
    Ok(out)
}

/// Appends every page of `other` to the document and returns it with the number of pages added.
pub fn append(bytes: &[u8], password: Option<&str>, other: &[u8], other_password: Option<&str>) -> Result<(Vec<u8>, usize)> {
    let mut doc = crate::engine::load(bytes, password)?;
    let extra = crate::engine::load(other, other_password)?;
    let added = extra.pages().len() as usize;
    doc.pages_mut().append(&extra).map_err(|e| anyhow!("The pages could not be inserted: {e:?}"))?;
    let out = doc.save_to_bytes().map_err(|e| anyhow!("The pages could not be inserted: {e:?}"))?;
    Ok((out, added))
}

/// A new PDF with just the given pages.
pub fn extract(bytes: &[u8], password: Option<&str>, pages: &[usize]) -> Result<Vec<u8>> {
    let source = crate::engine::load(bytes, password)?;
    let mut doc = crate::engine::pdfium()?.create_new_pdf().map_err(|e| anyhow!("{e:?}"))?;
    for (at, index) in pages.iter().enumerate() {
        doc.pages_mut().copy_page_from_document(&source, *index as PdfPageIndex, at as PdfPageIndex).map_err(|e| anyhow!("Page {}: {e:?}", index + 1))?;
    }
    doc.save_to_bytes().map_err(|e| anyhow!("{e:?}"))
}
