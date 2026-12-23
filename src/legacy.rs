//! Takes over the settings and signatures of PDF Studio 3.
//!
//! Version 3 kept them in the browser storage of its interface, a LevelDB database in the same data folder. This is a
//! small reader for it: it only looks at the files, never changes them, and gives up quietly on anything unexpected.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use crate::pdf::images::ImageFormatChoice;
use crate::prefs::{Accent, Density, FontScale, Prefs, ThemeMode};

/// Settings of version 3, if it was used here. Also copies its signatures.
pub fn import(data: &Path) -> Option<Prefs> {
    let store = read_store(&data.join("Local Storage").join("leveldb"));
    let settings = store.get("pdfstudio-settings").and_then(|s| serde_json::from_str::<Value>(s).ok());
    let copied = store.get("pdfstudio.signatures.v1").map(|s| signatures(s, &data.join("signatures"))).unwrap_or(0);
    if settings.is_none() && copied == 0 && !store.contains_key("pdfstudio-sidebar-collapsed") {
        return None;
    }
    let mut prefs = Prefs::default();
    apply(&mut prefs, &settings.unwrap_or(Value::Null), &store);
    Some(prefs)
}

fn apply(prefs: &mut Prefs, settings: &Value, store: &HashMap<String, String>) {
    let text = |key: &str| settings.get(key).and_then(Value::as_str);
    let flag = |key: &str, slot: &mut bool| {
        if let Some(on) = settings.get(key).and_then(Value::as_bool) {
            *slot = on;
        }
    };
    if settings.get("themeModeVersion").and_then(Value::as_i64) == Some(1) {
        prefs.theme = match text("theme") {
            Some("light") => ThemeMode::Light,
            Some("dark") => ThemeMode::Dark,
            _ => ThemeMode::System,
        };
    }
    if let Some(accent) = text("accentTheme").and_then(|a| serde_json::from_value::<Accent>(a.into()).ok()).filter(|a| *a != Accent::Custom) {
        prefs.accent = accent;
    }
    prefs.font_scale = match text("fontScale") {
        Some("large") => FontScale::Large,
        Some("xlarge") => FontScale::XLarge,
        _ => FontScale::Standard,
    };
    if text("density") == Some("compact") {
        prefs.density = Density::Compact;
    }
    flag("highContrast", &mut prefs.high_contrast);
    flag("reduceMotion", &mut prefs.reduce_motion);
    flag("hideGuide", &mut prefs.hide_guide);
    flag("confirmDelete", &mut prefs.confirm_delete);
    if text("defaultImageFormat") == Some("jpeg") {
        prefs.image_format = ImageFormatChoice::Jpeg;
    }
    if let Some(quality) = settings.get("defaultImageQuality").and_then(Value::as_f64) {
        let percent = if quality <= 1.0 { quality * 100.0 } else { quality };
        prefs.image_quality = percent.round().clamp(40.0, 100.0) as u8;
    }
    prefs.sidebar_collapsed = store.get("pdfstudio-sidebar-collapsed").is_some_and(|v| v == "1");
    if let Some(folder) = store.get("pdfstudio.imageExport.folder").filter(|f| Path::new(f).is_dir()) {
        prefs.last_export_folder = folder.clone();
    }
    if let Some(dpi) = store.get("pdfstudio.imageExport.dpi").and_then(|d| d.parse().ok()).filter(|d| [96, 150, 200, 300].contains(d)) {
        prefs.image_dpi = dpi;
    }
}

fn signatures(json: &str, folder: &Path) -> usize {
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(json) else { return 0 };
    let mut copied = 0;
    for (i, entry) in list.iter().take(50).enumerate() {
        let picture = entry.get("data").and_then(Value::as_str).and_then(|d| d.split_once(";base64,")).and_then(|(_, b)| base64(b));
        let Some(image) = picture.and_then(|b| image::load_from_memory(&b).ok()) else { continue };
        if std::fs::create_dir_all(folder).is_ok() && image.save_with_format(folder.join(format!("signature-v3-{:02}.png", i + 1)), image::ImageFormat::Png).is_ok() {
            copied += 1;
        }
    }
    copied
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for b in text.bytes().filter(|b| !b.is_ascii_whitespace()).take_while(|b| *b != b'=') {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | v as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------------------------------
// Browser storage

/// All values the app itself stored, by key.
fn read_store(folder: &Path) -> HashMap<String, String> {
    // Newest entry of every key: (sequence number, value or deleted).
    let mut newest: HashMap<Vec<u8>, (u64, Option<Vec<u8>>)> = HashMap::new();
    let mut keep = |key: &[u8], sequence: u64, value: Option<&[u8]>| {
        if !key.starts_with(b"_file://\0\x01pdfstudio") {
            return;
        }
        let slot = newest.entry(key.to_vec()).or_insert((0, None));
        if sequence >= slot.0 {
            *slot = (sequence, value.map(<[u8]>::to_vec));
        }
    };
    for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(kind, "log" | "ldb" | "sst") || std::fs::metadata(&path).map(|m| m.len() > 64 * 1024 * 1024).unwrap_or(true) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        if kind == "log" {
            read_log(&bytes, &mut keep);
        } else {
            read_table(&bytes, &mut keep);
        }
    }
    newest
        .into_iter()
        .filter_map(|(key, (_, value))| {
            let name = String::from_utf8(key[b"_file://\0\x01".len()..].to_vec()).ok()?;
            Some((name, decode(&value?)?))
        })
        .collect()
}

/// The first byte tells how the text is stored.
fn decode(value: &[u8]) -> Option<String> {
    match value.split_first()? {
        (0, rest) => String::from_utf16(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).ok(),
        (1, rest) => Some(rest.iter().map(|b| *b as char).collect()),
        _ => None,
    }
}

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn varint(&mut self) -> Option<usize> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            value |= ((b & 0x7f) as u64) << shift;
            if b < 0x80 {
                return usize::try_from(value).ok();
            }
        }
        None
    }

    fn text(&mut self) -> Option<&'a [u8]> {
        let n = self.varint()?;
        self.take(n)
    }
}

type Keep<'k> = dyn FnMut(&[u8], u64, Option<&[u8]>) + 'k;

/// Write-ahead log: blocks of 32 KB with records that may continue in the next block.
fn read_log(bytes: &[u8], keep: &mut Keep) {
    let mut record = Vec::new();
    for block in bytes.chunks(32 * 1024) {
        let mut rest = Bytes(block);
        while let Some(head) = rest.take(7) {
            let (length, kind) = (u16::from_le_bytes([head[4], head[5]]) as usize, head[6]);
            let Some(data) = rest.take(length).filter(|_| (1..=4).contains(&kind)) else { break };
            if kind <= 2 {
                record.clear();
            }
            record.extend_from_slice(data);
            if kind == 1 || kind == 4 {
                read_batch(&record, keep);
                record.clear();
            }
        }
    }
}

fn read_batch(record: &[u8], keep: &mut Keep) -> Option<()> {
    let mut rest = Bytes(record);
    let first = u64::from_le_bytes(rest.take(8)?.try_into().ok()?);
    let count = u32::from_le_bytes(rest.take(4)?.try_into().ok()?);
    for i in 0..count as u64 {
        let put = rest.byte()? == 1;
        let key = rest.text()?;
        let value = if put { Some(rest.text()?) } else { None };
        keep(key, first + i, value);
    }
    Some(())
}

/// Sorted table: an index block that points to the data blocks.
fn read_table(bytes: &[u8], keep: &mut Keep) -> Option<()> {
    let footer = bytes.get(bytes.len().checked_sub(48)?..)?;
    if footer[40..] != 0xdb47_7524_8b80_fb57_u64.to_le_bytes() {
        return None;
    }
    let mut handles = Bytes(footer);
    let _meta = (handles.varint()?, handles.varint()?);
    let index = block(bytes, handles.varint()?, handles.varint()?)?;
    let mut places = Vec::new();
    entries(&index, |_, handle| {
        let mut handle = Bytes(handle);
        if let (Some(at), Some(size)) = (handle.varint(), handle.varint()) {
            places.push((at, size));
        }
    });
    for (at, size) in places {
        let Some(data) = block(bytes, at, size) else { continue };
        entries(&data, |key, value| {
            if let Some((name, tail)) = key.split_last_chunk::<8>() {
                let tag = u64::from_le_bytes(*tail);
                keep(name, tag >> 8, (tag & 0xff == 1).then_some(value));
            }
        });
    }
    Some(())
}

fn block(bytes: &[u8], at: usize, size: usize) -> Option<Vec<u8>> {
    let data = bytes.get(at..at.checked_add(size)?)?;
    match bytes.get(at + size)? {
        0 => Some(data.to_vec()),
        1 => snappy(data),
        _ => None,
    }
}

/// Entries share the beginning of their key with the one before.
fn entries(block: &[u8], mut add: impl FnMut(&[u8], &[u8])) -> Option<()> {
    let restarts = u32::from_le_bytes(*block.last_chunk::<4>()?) as usize;
    let mut rest = Bytes(block.get(..block.len().checked_sub(restarts.checked_mul(4)?.checked_add(4)?)?)?);
    let mut key = Vec::new();
    while !rest.0.is_empty() {
        let (shared, fresh, length) = (rest.varint()?, rest.varint()?, rest.varint()?);
        key.truncate(shared);
        key.extend_from_slice(rest.take(fresh)?);
        add(&key, rest.take(length)?);
    }
    Some(())
}

fn snappy(data: &[u8]) -> Option<Vec<u8>> {
    let mut rest = Bytes(data);
    let size = rest.varint()?;
    if size > 64 * 1024 * 1024 {
        return None;
    }
    let number = |b: &[u8]| b.iter().rev().fold(0usize, |n, b| n << 8 | *b as usize);
    let mut out = Vec::with_capacity(size);
    while !rest.0.is_empty() {
        let tag = rest.byte()? as usize;
        let (length, back) = match tag & 3 {
            0 => {
                let length = match tag >> 2 {
                    short @ 0..60 => short,
                    long => number(rest.take(long - 59)?),
                } + 1;
                out.extend_from_slice(rest.take(length)?);
                continue;
            }
            1 => ((tag >> 2 & 7) + 4, (tag >> 5) << 8 | rest.byte()? as usize),
            2 => ((tag >> 2) + 1, number(rest.take(2)?)),
            _ => ((tag >> 2) + 1, number(rest.take(4)?)),
        };
        let from = out.len().checked_sub(back).filter(|_| back > 0)?;
        for i in from..from + length {
            out.push(out[i]);
        }
    }
    (out.len() == size).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compressed_blocks() {
        // "abcdabcdabcd": four letters, then a copy that overlaps itself.
        assert_eq!(snappy(&[12, 3 << 2, b'a', b'b', b'c', b'd', (4 << 2) | 1, 4]), Some(b"abcdabcdabcd".to_vec()));
        assert_eq!(snappy(&[12, 1]), None);
        assert_eq!(base64("aGVsbG8h").as_deref(), Some(&b"hello!"[..]));
        assert_eq!(base64("aGk=").as_deref(), Some(&b"hi"[..]));
    }

    #[test]
    fn log_with_settings() {
        let mut batch = 7u64.to_le_bytes().to_vec();
        batch.extend(2u32.to_le_bytes());
        for json in [r#"{"accentTheme":"teal"}"#, r#"{"accentTheme":"rose","fontScale":"large","themeModeVersion":1,"theme":"dark","defaultImageQuality":0.8}"#] {
            let key = b"_file://\0\x01pdfstudio-settings";
            batch.push(1);
            batch.push(key.len() as u8);
            batch.extend(key);
            assert!(json.len() < 127);
            batch.push(json.len() as u8 + 1);
            batch.push(1);
            batch.extend(json.bytes());
        }
        let dir = std::env::temp_dir().join(format!("pdfstudio-legacy-{}", std::process::id()));
        let level = dir.join("Local Storage/leveldb");
        std::fs::create_dir_all(&level).unwrap();
        // Split over two records, as at the end of a block.
        let (a, b) = batch.split_at(40);
        let mut log = Vec::new();
        for (kind, part) in [(2u8, a), (4, b)] {
            log.extend([0; 4]);
            log.extend((part.len() as u16).to_le_bytes());
            log.push(kind);
            log.extend(part);
        }
        std::fs::write(level.join("000003.log"), log).unwrap();
        let prefs = import(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(prefs.accent == Accent::Rose && prefs.theme == ThemeMode::Dark && prefs.font_scale == FontScale::Large && prefs.image_quality == 80);
        assert!(import(&dir).is_none());
    }
}
