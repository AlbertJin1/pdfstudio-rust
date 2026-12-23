//! Per-user storage locations.

use std::path::PathBuf;
use std::sync::OnceLock;

static DATA: OnceLock<PathBuf> = OnceLock::new();

/// `%APPDATA%\PDF Studio` on Windows (roaming data, same folder name the Electron build used).
pub fn data_dir() -> PathBuf {
    DATA.get_or_init(|| {
        #[cfg(feature = "uidriver")]
        if let Some(dir) = std::env::var_os("PDFSTUDIO_DATA_DIR").map(PathBuf::from) {
            let _ = std::fs::create_dir_all(&dir);
            return dir;
        }
        let dir = directories::BaseDirs::new().map(|base| base.config_dir().join("PDF Studio")).unwrap_or_else(|| std::env::temp_dir().join("PDF Studio"));
        let _ = std::fs::create_dir_all(&dir);
        dir
    })
    .clone()
}

/// Sets up the data folder at the start: the folder of this Windows user with its subfolders. False when nothing can be
/// saved there.
pub fn prepare() -> bool {
    let dir = data_dir();
    let made = ["runtime", "signatures", "updates", "designs", "components", "templates"].iter().all(|sub| std::fs::create_dir_all(dir.join(sub)).is_ok());
    let probe = dir.join(format!("write-test-{}", std::process::id()));
    let writable = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    made && writable
}

pub fn file(name: &str) -> PathBuf {
    data_dir().join(name)
}

pub fn downloads_dir() -> PathBuf {
    directories::UserDirs::new().and_then(|dirs| dirs.download_dir().map(|p| p.to_path_buf())).unwrap_or_else(|| documents_dir())
}

pub fn documents_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|dirs| dirs.document_dir().map(|p| p.to_path_buf()))
        .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()))
        .unwrap_or_else(std::env::temp_dir)
}

/// Writes a file atomically (temp file + rename) so a crash never leaves half-written settings.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&temp, bytes)?;
    if std::fs::rename(&temp, path).is_err() {
        let _ = std::fs::remove_file(path);
        std::fs::rename(&temp, path)?;
    }
    Ok(())
}
