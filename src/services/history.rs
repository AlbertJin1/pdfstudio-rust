//! Recent activity: files PDF Studio produced (kept locally, newest first).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub at: i64,
    pub action: String,
    pub path: String,
    pub size: u64,
}

#[derive(Default)]
pub struct History {
    pub entries: Vec<Entry>,
}

impl History {
    fn path() -> std::path::PathBuf {
        crate::paths::file("history.json")
    }

    pub fn load() -> Self {
        let entries = std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { entries }
    }

    pub fn add(&mut self, action: &str, path: &std::path::Path) {
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        self.entries.retain(|e| e.path != path.display().to_string() || e.action != action);
        self.entries.insert(0, Entry { at: crate::util::now_millis(), action: action.to_string(), path: path.display().to_string(), size });
        self.entries.truncate(60);
        self.save();
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }

    fn save(&self) {
        if let Ok(json) = serde_json::to_vec_pretty(&self.entries) {
            let _ = crate::paths::write_atomic(&Self::path(), &json);
        }
    }
}
