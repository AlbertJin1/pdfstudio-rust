//! Replacing the portable EXE with a newer one, without changing its name or place.
//!
//! The steps, file names and the note left for the new build are the ones PDF Studio 3 uses, so that an installed 3.x
//! can update itself to this version:
//! 1. The verified build is copied to `<name>.exe.new`.
//! 2. A note (`cleanup-old-version.json`) is written to the data folder.
//! 3. `<name>.exe` is renamed to `<name>.exe.old`, which Windows allows while it runs, and the new file takes its name.
//! 4. The new build starts, and removes the old file once the previous version has closed.
//!
//! The EXE of version 3 usually refuses step 3. It then copies the new build to `<name>.updating.exe` and starts it with
//! [`TARGET`] and [`SOURCE`] set: this program does the swap from there ([`finish_for_previous`]). No scripts are involved.

use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::services::monitor::compare_versions;

/// Set by version 3 for its helper: the EXE to replace, and the helper's own path.
pub const TARGET: &str = "PDFSTUDIO_FINISH_UPDATE_TARGET";
pub const SOURCE: &str = "PDFSTUDIO_FINISH_UPDATE_SOURCE";
/// Tells the new build that the previous one is still closing.
pub const RESTARTED: &str = "PDFSTUDIO_RESTARTED";
const MARKER: &str = "cleanup-old-version.json";
const MARKER_AGE: Duration = Duration::from_secs(3 * 24 * 60 * 60);

/// Note for the new build about what to clean up.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Marker {
    #[serde(default)]
    mode: String,
    old_path: PathBuf,
    old_version: String,
    new_path: PathBuf,
    new_version: String,
    #[serde(default)]
    old_size: f64,
    #[serde(default)]
    created_at: f64,
}

static EXE: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Where this program's file is. Windows keeps reporting the first name after the file has been renamed.
pub fn exe_path() -> std::io::Result<PathBuf> {
    if let Some(path) = EXE.read().ok().and_then(|p| p.clone()) {
        return Ok(path);
    }
    std::env::current_exe()
}

fn log(line: &str) {
    let path = crate::paths::file("update.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| writeln!(f, "{} | {line}", chrono::Utc::now().to_rfc3339()));
}

pub fn file_sha256(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(hex::encode(hasher.finalize()));
        }
        hasher.update(&buf[..n]);
    }
}

/// `C:\a\PdfStudio.exe` + `.old` → `C:\a\PdfStudio.exe.old`
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    name.into()
}

fn helper_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_stem().unwrap_or_default().to_os_string();
    name.push(".updating.exe");
    exe.with_file_name(name)
}

fn is_exe(path: &Path) -> bool {
    path.is_absolute() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

fn same_file(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| {
        let text = p.components().collect::<PathBuf>().to_string_lossy().replace('/', "\\").to_lowercase();
        text.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(text)
    };
    plain(a) == plain(b)
}

fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// The file is in use, or a virus scanner is looking at it. Trying again helps.
fn is_busy(error: &std::io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(5 | 32 | 33))
}

fn remove_retrying(path: &Path, attempts: u32, pause: Duration) -> bool {
    for attempt in 1..=attempts {
        match remove(path) {
            Ok(()) => return true,
            Err(e) if !is_busy(&e) => return false,
            Err(_) if attempt < attempts => std::thread::sleep(pause),
            Err(_) => {}
        }
    }
    false
}

fn write_marker(at: &Path, old: &Path, old_version: &str, new: &Path, new_version: &str) -> std::io::Result<()> {
    let marker = Marker {
        mode: "swap".into(),
        old_path: old.to_path_buf(),
        old_version: old_version.into(),
        new_path: new.to_path_buf(),
        new_version: new_version.into(),
        old_size: std::fs::metadata(new)?.len() as f64,
        created_at: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64,
    };
    crate::paths::write_atomic(at, &serde_json::to_vec(&marker).map_err(std::io::Error::other)?)
}

fn start(exe: &Path, restarted: bool) -> std::io::Result<()> {
    let mut command = std::process::Command::new(exe);
    // What the launcher of version 3 passes on would only confuse the new build.
    for name in [TARGET, SOURCE, "PORTABLE_EXECUTABLE_FILE", "PORTABLE_EXECUTABLE_DIR", "PORTABLE_EXECUTABLE_APP_FILENAME"] {
        command.env_remove(name);
    }
    if restarted {
        command.env(RESTARTED, "1");
    }
    if let Some(folder) = exe.parent() {
        command.current_dir(folder);
    }
    command.spawn().map(drop)
}

/// Installs a downloaded build over the running one and starts it. The caller closes the app afterwards.
pub fn install(staged: &Path, sha256: &str, new_version: &str) -> Result<(), String> {
    let exe = exe_path().map_err(|e| e.to_string())?;
    let marker = crate::paths::file(MARKER);
    let undo = swap(&exe, staged, sha256, new_version, &marker).inspect_err(|e| log(&format!("update to {new_version} failed: {e}")))?;
    if let Err(error) = start(&exe, true) {
        undo.roll_back();
        log(&format!("{new_version} did not start: {error}"));
        return Err(format!("The new version could not be started, so the current one was kept. ({error})"));
    }
    log(&format!("updated {} to {new_version}", env!("CARGO_PKG_VERSION")));
    Ok(())
}

#[derive(Debug)]
struct Swapped {
    exe: PathBuf,
    old: PathBuf,
    marker: PathBuf,
}

impl Swapped {
    fn roll_back(&self) {
        let _ = remove(&self.marker);
        if self.old.exists() && remove(&self.exe).is_ok() {
            let _ = std::fs::rename(&self.old, &self.exe);
        }
    }
}

fn swap(exe: &Path, staged: &Path, sha256: &str, new_version: &str, marker: &Path) -> Result<Swapped, String> {
    if !is_exe(exe) {
        return Err("The location of PDF Studio is not usable for an update.".into());
    }
    if !staged.exists() {
        return Err("The downloaded update is missing. Check for updates again.".into());
    }
    let (old, new) = (with_suffix(exe, ".old"), with_suffix(exe, ".new"));
    let blocked = |e: std::io::Error| {
        if is_busy(&e) {
            format!("PDF Studio cannot replace its file in {}. Move it to a folder you can write to, for example the Desktop, and try again.", exe.parent().unwrap_or(exe).display())
        } else {
            format!("The update could not be installed: {e}")
        }
    };
    remove(&new).map_err(blocked)?;
    remove(&old).map_err(|e| if is_busy(&e) { "A previous version of PDF Studio is still running. Close it and try again.".into() } else { blocked(e) })?;
    let copied = std::fs::copy(staged, &new).and_then(|_| file_sha256(&new));
    match copied {
        Ok(sum) if sum.eq_ignore_ascii_case(sha256) => {}
        Ok(_) => {
            let _ = remove(&new);
            return Err("The update did not match its checksum. Check for updates again.".into());
        }
        Err(e) => {
            let _ = remove(&new);
            return Err(blocked(e));
        }
    }
    let swapped = Swapped { exe: exe.to_path_buf(), old: old.clone(), marker: marker.to_path_buf() };
    // The note comes first, so that an interruption never leaves an old file nobody removes.
    let done = write_marker(marker, &old, env!("CARGO_PKG_VERSION"), exe, new_version).and_then(|()| std::fs::rename(exe, &old)).and_then(|()| {
        std::fs::rename(&new, exe).inspect_err(|_| {
            let _ = std::fs::rename(&old, exe);
        })
    });
    if let Err(error) = done {
        let _ = remove(&new);
        let _ = remove(marker);
        return Err(blocked(error));
    }
    Ok(swapped)
}

/// Started by version 3 as its helper? Then finishes that update and returns true: there is nothing else to do.
pub fn finish_for_previous() -> bool {
    let (Some(target), Some(source)) = (std::env::var_os(TARGET), std::env::var_os(SOURCE)) else { return false };
    let (target, source) = (PathBuf::from(target), PathBuf::from(source));
    log(&format!("helper: replacing {}", target.display()));
    match helper_swap(&target, &source, Duration::from_secs(180), Duration::from_millis(400)) {
        Ok(()) => log("helper: done"),
        Err(error) => log(&format!("helper: {error}")),
    }
    // Also after a failure: the previous version is back in its place, or was never moved.
    if target.exists() && is_exe(&target) && same_file(&source, &helper_path(&target)) {
        match start(&target, false) {
            Ok(()) => log("helper: started PDF Studio"),
            Err(error) => log(&format!("helper: could not start PDF Studio: {error}")),
        }
    }
    true
}

fn helper_swap(target: &Path, source: &Path, patience: Duration, pause: Duration) -> Result<(), String> {
    if !is_exe(target) || !source.is_absolute() || !same_file(source, &helper_path(target)) {
        return Err("unexpected paths".into());
    }
    let old = with_suffix(target, ".old");
    let started = Instant::now();
    let moved = loop {
        let step = remove(&old).and_then(|()| match std::fs::rename(target, &old) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        });
        match step {
            Ok(moved) => break moved,
            Err(e) if !is_busy(&e) => return Err(format!("the previous version could not be moved: {e}")),
            Err(_) if started.elapsed() > patience => return Err("the previous version never closed".into()),
            Err(_) => std::thread::sleep(pause),
        }
    };
    let copy = std::fs::copy(source, target).and_then(|_| Ok(file_sha256(source)? == file_sha256(target)?));
    if !matches!(copy, Ok(true)) {
        let _ = remove(target);
        if moved {
            std::fs::rename(&old, target).map_err(|e| format!("the copy failed and the previous version could not be put back: {e}"))?;
        }
        return Err(format!("the copy failed, the previous version was put back ({copy:?})"));
    }
    Ok(())
}

/// Removes what an update left behind, in the background.
pub fn clean_up() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(2));
        remove_staged(&crate::paths::data_dir().join("updates"), env!("CARGO_PKG_VERSION"));
        let Ok(exe) = exe_path() else { return };
        for line in clean_after(&crate::paths::file(MARKER), &exe, env!("CARGO_PKG_VERSION"), 30, Duration::from_secs(1)) {
            log(&line);
        }
    });
}

/// Downloads of this version and older ones are no longer needed.
fn remove_staged(folder: &Path, version: &str) {
    for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let staged = name.strip_prefix("PDF-Studio-").map(|n| n.trim_end_matches(".zip").trim_end_matches(".part").trim_end_matches(".exe").trim_end_matches("-Portable"));
        if staged.and_then(plain_version).is_some_and(|v| compare_versions(v, version).is_le()) {
            let _ = remove(&path);
        }
    }
}

fn plain_version(text: &str) -> Option<&str> {
    let parts: Vec<&str> = text.split('.').collect();
    (parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))).then_some(text)
}

/// `PdfStudio-3.0.7.exe` and `PdfStudio-3.0.7 (2).exe`, the names version 3 gives when it cannot replace its own file.
fn versioned_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?.to_lowercase();
    let middle = name.strip_prefix("pdfstudio-")?.strip_suffix(".exe")?;
    let number = match middle.split_once(" (") {
        Some((number, copy)) if copy.strip_suffix(')').is_some_and(|c| c.bytes().all(|b| b.is_ascii_digit())) => number,
        Some(_) => return None,
        None => middle,
    };
    plain_version(number).map(String::from)
}

fn clean_after(marker_path: &Path, exe: &Path, version: &str, attempts: u32, pause: Duration) -> Vec<String> {
    let mut report = Vec::new();
    let Ok(bytes) = std::fs::read(marker_path) else { return report };
    let Ok(marker) = serde_json::from_slice::<Marker>(&bytes) else {
        let _ = remove(marker_path);
        return report;
    };
    // Only the build the note is meant for cleans up. If the old one was started again, everything stays.
    if !same_file(&marker.new_path, exe) {
        let age = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64 - marker.created_at;
        if age > MARKER_AGE.as_millis() as f64 {
            let _ = remove(marker_path);
        }
        return report;
    }
    let swap = marker.mode == "swap";
    let order = compare_versions(&marker.old_version, version);
    // The same version may replace itself with a corrected build.
    if order.is_gt() || order.is_eq() && !swap {
        let _ = remove(marker_path);
        return report;
    }
    let old = &marker.old_path;
    // Never anything but the file the old version named: beside this one, and of the size it had.
    let named = if swap { same_file(old, &with_suffix(exe, ".old")) } else { is_exe(old) };
    let beside = matches!((old.parent(), exe.parent()), (Some(a), Some(b)) if same_file(a, b));
    let sized = marker.old_size <= 0.0 || std::fs::metadata(old).map(|m| m.len() as f64 == marker.old_size).unwrap_or(true);
    let safe = named && beside && sized && !same_file(old, exe);
    let mut finished = true;
    let mut gone = !old.exists();
    if safe && !gone {
        gone = remove_retrying(old, attempts, pause);
        finished &= gone;
        report.push(format!("clean-up: {} {}", if gone { "removed" } else { "could not remove yet" }, old.display()));
    }
    for sibling in std::fs::read_dir(exe.parent().unwrap_or(exe)).into_iter().flatten().flatten().map(|e| e.path()) {
        if !same_file(&sibling, exe) && !same_file(&sibling, old) && versioned_name(&sibling).is_some_and(|v| compare_versions(&v, version).is_lt()) && remove_retrying(&sibling, 3, pause) {
            report.push(format!("clean-up: removed {}", sibling.display()));
        }
    }
    if swap {
        let _ = remove(&with_suffix(exe, ".new"));
        let helper = helper_path(exe);
        if helper.exists() {
            let gone = remove_retrying(&helper, attempts, pause);
            finished &= gone;
            report.push(format!("clean-up: {} {}", if gone { "removed" } else { "could not remove yet" }, helper.display()));
        }
    } else if safe && gone {
        // Take over the name of the old file, so that shortcuts to it keep working.
        for attempt in 1..=3 {
            match std::fs::rename(exe, old) {
                Ok(()) => {
                    if let Ok(mut slot) = EXE.write() {
                        *slot = Some(old.clone());
                    }
                    report.push(format!("clean-up: now named {}", old.display()));
                    break;
                }
                Err(_) if attempt < 3 => std::thread::sleep(pause),
                Err(e) => report.push(format!("clean-up: kept the name {}: {e}", exe.display())),
            }
        }
    }
    if finished {
        let _ = remove(marker_path);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pdfstudio-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, text: &str) {
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn swap_and_clean_up() {
        let dir = folder("swap");
        let (exe, staged, marker) = (dir.join("My PDF.exe"), dir.join("staged"), dir.join("note.json"));
        put(&exe, "old build");
        put(&staged, "new build");
        let sum = file_sha256(&staged).unwrap();
        assert!(swap(&exe, &staged, &"0".repeat(64), "99.0.0", &marker).unwrap_err().contains("checksum"));
        assert_eq!(read(&exe), "old build");
        assert!(!marker.exists());
        let swapped = swap(&exe, &staged, &sum, "99.0.0", &marker).unwrap();
        assert_eq!((read(&exe).as_str(), read(&swapped.old).as_str()), ("new build", "old build"));
        // The old version, started again by mistake, touches nothing.
        assert!(clean_after(&marker, &dir.join("Other.exe"), "99.0.0", 1, Duration::ZERO).is_empty());
        assert!(marker.exists());
        clean_after(&marker, &exe, "99.0.0", 1, Duration::ZERO);
        assert!(!swapped.old.exists() && !marker.exists());
        assert_eq!(read(&exe), "new build");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_can_be_undone() {
        let dir = folder("undo");
        let (exe, staged, marker) = (dir.join("PdfStudio.exe"), dir.join("staged"), dir.join("note.json"));
        put(&exe, "old build");
        put(&staged, "new build");
        swap(&exe, &staged, &file_sha256(&staged).unwrap(), "99.0.0", &marker).unwrap().roll_back();
        assert_eq!(read(&exe), "old build");
        assert!(!marker.exists() && !with_suffix(&exe, ".old").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn helper_of_version_3() {
        let dir = folder("helper");
        let target = dir.join("PdfStudio.exe");
        let source = dir.join("PdfStudio.updating.exe");
        put(&target, "version 3");
        put(&source, "version 4");
        assert!(helper_swap(&target, &dir.join("Other.exe"), Duration::ZERO, Duration::ZERO).is_err());
        assert_eq!(read(&target), "version 3");
        helper_swap(&target, &source, Duration::ZERO, Duration::ZERO).unwrap();
        assert_eq!((read(&target).as_str(), read(&dir.join("PdfStudio.exe.old")).as_str()), ("version 4", "version 3"));
        // The note as version 3 writes it.
        let marker = dir.join("note.json");
        let text = serde_json::json!({ "mode": "swap", "oldPath": dir.join("PdfStudio.exe.old"), "oldVersion": "3.0.9", "newPath": target, "newVersion": "4.0.0", "oldSize": 9, "createdAt": 1 });
        put(&marker, &text.to_string());
        clean_after(&marker, &target, "4.0.0", 1, Duration::ZERO);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn older_note_with_rename() {
        let dir = folder("rename");
        let (old, new, marker) = (dir.join("Studio.exe"), dir.join("PdfStudio-4.0.0.exe"), dir.join("note.json"));
        put(&old, "version 3");
        put(&new, "version 4");
        put(&dir.join("PdfStudio-3.0.1 (2).exe"), "older");
        put(&dir.join("PdfStudio-notes.exe"), "not ours");
        // A file of another size is not the one the note is about.
        let note = |size: u32| serde_json::json!({ "mode": "rename", "oldPath": old, "oldVersion": "3.0.9", "newPath": new, "newVersion": "4.0.0", "oldSize": size, "createdAt": 1 }).to_string();
        put(&marker, &note(1234));
        clean_after(&marker, &new, "4.0.0", 1, Duration::ZERO);
        assert_eq!(read(&old), "version 3");
        put(&marker, &note(9));
        clean_after(&marker, &new, "4.0.0", 1, Duration::ZERO);
        assert_eq!(read(&old), "version 4");
        assert!(!new.exists() && !dir.join("PdfStudio-3.0.1 (2).exe").exists() && dir.join("PdfStudio-notes.exe").exists());
        *EXE.write().unwrap() = None;
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn staged_downloads() {
        let dir = folder("staged");
        for name in ["PDF-Studio-4.0.0-Portable.exe", "PDF-Studio-4.1.0-Portable.exe", "PDF-Studio-3.0.0.zip", "notes.txt"] {
            put(&dir.join(name), "x");
        }
        remove_staged(&dir, "4.0.0");
        let mut left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        left.sort();
        assert_eq!(left, ["PDF-Studio-4.1.0-Portable.exe", "notes.txt"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
