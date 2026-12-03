// SPDX-License-Identifier: GPL-3.0-or-later
//! Recently opened folders, newest first, kept in `$XDG_CONFIG_HOME/onecoat/viewer.json`.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MAX: usize = 8;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recent {
    pub folders: Vec<PathBuf>,
}

impl Recent {
    /// Where the list is kept.
    pub fn default_file() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("onecoat").join("viewer.json"))
    }

    /// Put [folder] first, once, keeping at most eight.
    pub fn add(&mut self, folder: PathBuf) {
        self.folders.retain(|f| *f != folder);
        self.folders.insert(0, folder);
        self.folders.truncate(MAX);
    }

    /// The newest folder that still exists.
    pub fn last_existing(&self) -> Option<PathBuf> {
        self.folders.iter().find(|f| f.is_dir()).cloned()
    }

    /// The list in [file]; empty when it is missing or unreadable.
    pub fn load(file: &Path) -> Recent {
        let v: Value = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let folders = v.get("recent_folders").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(PathBuf::from).take(MAX).collect()).unwrap_or_default();
        Recent { folders }
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let v = json!({ "version": 1, "recent_folders": self.folders.iter().map(|f| f.display().to_string()).collect::<Vec<_>>() });
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&v)?)?;
        std::fs::rename(tmp, file)
    }
}
