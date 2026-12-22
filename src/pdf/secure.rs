//! Final output pass with lopdf: document metadata, lossless stream optimization and AES-256 encryption.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use anyhow::{Result, anyhow};
use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::encryption::{EncryptionState, EncryptionVersion, Permissions};
use lopdf::{Dictionary, Document, Object, ObjectId, StringFormat};
use rand::RngCore;

#[derive(Clone, Debug, Default)]
pub struct FinalizeOptions {
    pub title: Option<String>,
    pub author: Option<String>,
    /// Lossless optimization: compress uncompressed streams, drop unused objects, use object streams.
    pub optimize: bool,
    /// AES-256 open password (empty = none).
    pub password: String,
    /// Remove the Info dictionary and XMP metadata.
    pub strip_metadata: bool,
}

pub fn finalize(bytes: &[u8], options: &FinalizeOptions) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem(bytes).map_err(|e| anyhow!("Could not read the generated PDF for finalizing: {e}"))?;
    if doc.is_encrypted() {
        return Err(anyhow!("The PDF is already encrypted."));
    }
    if options.strip_metadata {
        strip_metadata(&mut doc);
    } else {
        set_info(&mut doc, options.title.as_deref(), options.author.as_deref());
    }
    if options.optimize {
        optimize(&mut doc);
    }
    let mut out = Vec::with_capacity(bytes.len());
    if !options.password.is_empty() {
        encrypt(&mut doc, &options.password)?;
        doc.save_to(&mut out).map_err(|e| anyhow!("Saving the encrypted PDF failed: {e}"))?;
    } else if options.optimize {
        doc.save_modern(&mut out).map_err(|e| anyhow!("Saving the optimized PDF failed: {e}"))?;
        // Object streams usually help; keep the classic layout if they did not.
        let mut classic = Vec::new();
        if doc.save_to(&mut classic).is_ok() && classic.len() < out.len() {
            out = classic;
        }
    } else {
        doc.save_to(&mut out).map_err(|e| anyhow!("Saving the PDF failed: {e}"))?;
    }
    Ok(out)
}

pub fn pdf_string(text: &str) -> Object {
    if text.is_ascii() {
        Object::String(text.as_bytes().to_vec(), StringFormat::Literal)
    } else {
        let mut bytes = vec![0xFE, 0xFF];
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_be_bytes());
        }
        Object::String(bytes, StringFormat::Hexadecimal)
    }
}

pub fn set_info(doc: &mut Document, title: Option<&str>, author: Option<&str>) {
    let mut info = Dictionary::new();
    if let Ok(Object::Reference(id)) = doc.trailer.get(b"Info") {
        if let Ok(Object::Dictionary(existing)) = doc.get_object(*id) {
            info = existing.clone();
        }
    }
    if let Some(title) = title.filter(|t| !t.trim().is_empty()) {
        info.set("Title", pdf_string(title.trim()));
    }
    if let Some(author) = author.filter(|a| !a.trim().is_empty()) {
        info.set("Author", pdf_string(author.trim()));
    }
    info.set("Creator", pdf_string("PDF Studio"));
    info.set("Producer", pdf_string(&super::producer()));
    let stamp = chrono::Local::now().format("D:%Y%m%d%H%M%S").to_string();
    info.set("ModDate", Object::String(stamp.clone().into_bytes(), StringFormat::Literal));
    if !info.has(b"CreationDate") {
        info.set("CreationDate", Object::String(stamp.into_bytes(), StringFormat::Literal));
    }
    let id = doc.add_object(Object::Dictionary(info));
    doc.trailer.set("Info", Object::Reference(id));
}

pub fn strip_metadata(doc: &mut Document) {
    doc.trailer.remove(b"Info");
    if let Ok(catalog) = doc.catalog_mut() {
        catalog.remove(b"Metadata");
        catalog.remove(b"PieceInfo");
    }
    let mut info = Dictionary::new();
    info.set("Producer", pdf_string(&super::producer()));
    let id = doc.add_object(Object::Dictionary(info));
    doc.trailer.set("Info", Object::Reference(id));
}

pub fn optimize(doc: &mut Document) {
    doc.delete_zero_length_streams();
    merge_identical_streams(doc);
    doc.prune_objects();
    doc.compress();
    doc.renumber_objects();
}

/// Copying pages one at a time gives every page its own copy of shared images and font files. Streams whose
/// dictionary and bytes are identical are folded back into one object.
fn merge_identical_streams(doc: &mut Document) {
    // Repeats because images only become identical once the soft masks they point to have been merged.
    loop {
        let mut seen: HashMap<(String, &[u8]), ObjectId> = HashMap::new();
        let mut remap: HashMap<ObjectId, ObjectId> = HashMap::new();
        for (id, object) in doc.objects.iter() {
            let Ok(stream) = object.as_stream() else { continue };
            match seen.entry((format!("{:?}", stream.dict), stream.content.as_slice())) {
                Entry::Occupied(first) => {
                    remap.insert(*id, *first.get());
                }
                Entry::Vacant(slot) => {
                    slot.insert(*id);
                }
            }
        }
        if remap.is_empty() {
            return;
        }
        drop(seen);
        for id in remap.keys() {
            doc.objects.remove(id);
        }
        doc.traverse_objects(move |object| {
            if let Object::Reference(id) = object
                && let Some(target) = remap.get(id)
            {
                *id = *target;
            }
        });
    }
}

pub fn encrypt(doc: &mut Document, password: &str) -> Result<()> {
    if password.len() > 127 {
        return Err(anyhow!("The password is too long (127 characters at most)."));
    }
    // A document ID is required by many readers alongside the encryption dictionary.
    if !doc.trailer.has(b"ID") {
        let mut id = [0u8; 16];
        rand::rng().fill_bytes(&mut id);
        let id = Object::String(id.to_vec(), StringFormat::Hexadecimal);
        doc.trailer.set("ID", Object::Array(vec![id.clone(), id]));
    }
    let mut key = [0u8; 32];
    rand::rng().fill_bytes(&mut key);
    let mut owner = [0u8; 24];
    rand::rng().fill_bytes(&mut owner);
    let owner_password = hex::encode(owner);
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let crypt_filters = BTreeMap::from([(b"StdCF".to_vec(), filter)]);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters,
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: &owner_password,
        user_password: password,
        permissions: Permissions::all(),
    })
    .map_err(|e| anyhow!("Could not prepare AES-256 encryption: {e}"))?;
    doc.encrypt(&state).map_err(|e| anyhow!("Encrypting the PDF failed: {e}"))
}

/// Removes an open password (used when the user supplies the password of an input file for compression).
pub fn decrypt_bytes(bytes: &[u8], password: &str) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem_with_options(bytes, lopdf::LoadOptions::with_password(password)).map_err(|e| anyhow!("The password is not correct or the PDF could not be decrypted: {e}"))?;
    if doc.is_encrypted() {
        doc.decrypt(password).map_err(|e| anyhow!("Decrypting failed: {e}"))?;
    }
    doc.trailer.remove(b"Encrypt");
    let mut out = Vec::new();
    doc.save_to(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Stream, dictionary};

    #[test]
    fn identical_streams_are_merged_and_references_follow() {
        let mut doc = Document::with_version("1.7");
        let ids: Vec<ObjectId> = [b"same".to_vec(), b"same".to_vec(), b"other".to_vec()].into_iter().map(|c| doc.add_object(Stream::new(dictionary! {}, c))).collect();
        let holder = doc.add_object(dictionary! { "A" => ids[0], "B" => ids[1], "C" => ids[2] });
        doc.trailer.set("Root", holder);
        merge_identical_streams(&mut doc);
        let dict = doc.get_dictionary(holder).unwrap();
        let target = |k: &[u8]| dict.get(k).unwrap().as_reference().unwrap();
        assert_eq!(target(b"A"), target(b"B"));
        assert_ne!(target(b"A"), target(b"C"));
        assert!(doc.get_object(target(b"A")).is_ok());
    }
}
