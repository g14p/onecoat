// SPDX-License-Identifier: GPL-3.0-or-later
//! Desks (INTENTIONS 147): a split view kept in one of ten slots, `Ctrl+W A <digit>` to keep,
//! `Ctrl+W <digit>` to bring back. Kept per vault in `.onecoat/split-view-slots.json`, in the
//! owner's shape `{"slots": {"1": {"left": …, "right": …}}}`, paths relative to the vault so a
//! synced vault works on every computer. The scroll place is not kept: opening a note goes to its
//! "Most Recent View" bookmark anyway (INTENTIONS 128).

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "split-view-slots.json";

/// One desk: the left note, and the right one (none when only one note was open).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desk {
    pub left: String,
    pub right: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Desks {
    pub slots: BTreeMap<String, Desk>,
}

fn file(root: &Path) -> PathBuf {
    root.join(crate::noteorder::DIR_NAME).join(FILE_NAME)
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().into_owned()
}

impl Desks {
    /// The desks of the vault [root]; none when the file is missing or unreadable.
    pub fn load(root: &Path) -> Desks {
        let v: Option<Value> = std::fs::read_to_string(file(root)).ok().and_then(|t| serde_json::from_str(&t).ok());
        let mut out = Desks::default();
        let Some(slots) = v.as_ref().and_then(|v| v.get("slots")).and_then(Value::as_object) else { return out };
        for (k, d) in slots {
            let text = |key: &str| d.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
            if let Some(left) = text("left") {
                out.slots.insert(k.clone(), Desk { left, right: text("right") });
            }
        }
        out
    }

    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        let f = file(root);
        if let Some(d) = f.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut slots = Map::new();
        for (k, d) in &self.slots {
            let mut o = json!({ "left": d.left });
            if let Some(r) = &d.right {
                o["right"] = json!(r);
            }
            slots.insert(k.clone(), o);
        }
        let text = serde_json::to_string_pretty(&json!({ "slots": slots })).map_err(std::io::Error::other)?;
        let tmp = f.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, f)
    }

    /// Keep [left] and [right] in [slot], over what was there.
    pub fn put(&mut self, slot: u8, root: &Path, left: &Path, right: Option<&Path>) {
        self.slots.insert(slot.to_string(), Desk { left: rel(root, left), right: right.map(|r| rel(root, r)) });
    }

    pub fn get(&self, slot: u8) -> Option<&Desk> {
        self.slots.get(&slot.to_string())
    }

    /// The notes of [slot] as paths in the vault [root].
    pub fn paths(&self, slot: u8, root: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
        self.get(slot).map(|d| (root.join(&d.left), d.right.as_ref().map(|r| root.join(r))))
    }
}

/// Whether the note [shown] should now be fitted to the width because a desk was loaded for it
/// ([waiting]), now that the page area is [width] points wide (INTENTIONS 160). Paths match also
/// when only one of them is canonical.
pub fn fit_due(waiting: Option<&Path>, shown: &Path, width: f32) -> bool {
    let Some(w) = waiting else { return false };
    width > 0.0 && (w == shown || std::fs::canonicalize(shown).ok().as_deref() == Some(w) || std::fs::canonicalize(w).ok().as_deref() == Some(shown))
}
