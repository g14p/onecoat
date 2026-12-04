// SPDX-License-Identifier: GPL-3.0-or-later
//! Renaming notes and folders in the library, as xnotes does it (Editor.renameDocument,
//! moveItemColor): the file or folder gets the new name and its colour tag in the parent folder's
//! `.xnote/colors.json` moves to the new name.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// [raw] trimmed, if it can name a file: not empty, no path separators or NUL, not hidden.
fn clean(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("the name is empty".into());
    }
    if name.contains(['/', '\\', '\0']) {
        return Err("a name cannot contain / or \\".into());
    }
    if name.starts_with('.') {
        return Err("a name cannot start with a dot (that would hide it)".into());
    }
    Ok(name.to_string())
}

/// Rename the note at [path] to [title], keeping its kind (`.xnote` or `.xcanvas` is added unless
/// typed). Returns the new path.
pub fn rename_note(path: &Path, title: &str) -> Result<PathBuf, String> {
    let name = clean(title)?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("xnote");
    let file = if name.to_ascii_lowercase().ends_with(&format!(".{}", ext.to_ascii_lowercase())) { name } else { format!("{name}.{ext}") };
    rename(path, &file)
}

/// Rename the folder at [path] to [name]. Returns the new path.
pub fn rename_folder(path: &Path, name: &str) -> Result<PathBuf, String> {
    let name = clean(name)?;
    if !path.is_dir() {
        return Err(format!("{} is not a folder", path.display()));
    }
    rename(path, &name)
}

fn rename(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    let parent = path.parent().ok_or("this cannot be renamed")?;
    let old_name = path.file_name().ok_or("this cannot be renamed")?.to_string_lossy().into_owned();
    let target = parent.join(new_name);
    if old_name == new_name {
        return Ok(target);
    }
    // Something else already has that name: refuse, unless it is this very item spelled with
    // other capitals (on a case-insensitive file system it reports as existing).
    let same_item = old_name.to_lowercase() == new_name.to_lowercase();
    if target.exists() && !same_item {
        return Err(format!("\"{new_name}\" already exists here"));
    }
    if same_item {
        // Through a temporary name, so case-insensitive file systems take the new capitals.
        let tmp = parent.join(format!(".{old_name}.~renaming"));
        std::fs::rename(path, &tmp).map_err(|e| format!("cannot rename: {e}"))?;
        std::fs::rename(&tmp, &target).map_err(|e| format!("cannot rename: {e}"))?;
    } else {
        std::fs::rename(path, &target).map_err(|e| format!("cannot rename: {e}"))?;
    }
    move_color(parent, &old_name, new_name);
    Ok(target)
}

/// Move the colour tag [old] → [new] in [dir]'s sidecar, when there is one. A sidecar that cannot
/// be updated only costs the colour, so failures are ignored.
fn move_color(dir: &Path, old: &str, new: &str) {
    let file = dir.join(".xnote").join("colors.json");
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    let Ok(mut v) = serde_json::from_str::<Value>(&text) else { return };
    let Some(colors) = v.get_mut("colors").and_then(Value::as_object_mut) else { return };
    let Some(c) = colors.remove(old) else { return };
    colors.insert(new.to_string(), c);
    if v.get("version").is_none() {
        v["version"] = json!(1);
    }
    if let Ok(out) = serde_json::to_string(&v) {
        let tmp = file.with_file_name(".colors.json.~onecoat");
        if std::fs::write(&tmp, out).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
    }
}
