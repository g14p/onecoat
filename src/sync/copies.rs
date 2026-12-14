// SPDX-License-Identifier: GPL-3.0-or-later
//! Conflict copies that sync clients leave next to a note (md/sync_concept.md §7).

use std::path::{Path, PathBuf};

/// The note [file_name] is a conflict copy of (`Name.xnote`, `Name.xcanvas`), if it is one.
pub fn original_of(file_name: &str) -> Option<String> {
    let ext = [".xnote", ".xcanvas"].into_iter().find(|e| file_name.ends_with(e))?;
    let stem = file_name.strip_suffix(ext)?;
    let cut = |at: Option<usize>| at.filter(|&i| i > 0).map(|i| format!("{}{ext}", stem[..i].trim_end()));
    // Nextcloud desktop: "Name (conflicted copy 2026-12-04 093012)"; Dropbox: "Name (Ann's conflicted copy 2026-12-04)".
    if let Some(i) = stem.find("conflicted copy") {
        return cut(stem[..i].rfind(" ("));
    }
    // Nextcloud Android and others: "Name (conflict 2026-12-04-09-30-12)".
    if let Some(i) = stem.find(" (conflict ") {
        return cut(Some(i));
    }
    // "Name_conflict-20261204-093012".
    if let Some(i) = stem.rfind("_conflict-") {
        if stem[i + 10..].chars().all(|c| c.is_ascii_digit() || c == '-') {
            return cut(Some(i));
        }
    }
    // Syncthing: "Name.sync-conflict-20261204-093012-ABCDEFG".
    if let Some(i) = stem.find(".sync-conflict-") {
        return cut(Some(i));
    }
    None
}

/// The conflict copies of the note at [path], oldest first.
pub fn copies_of(path: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else { return vec![] };
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let n = p.file_name()?.to_str()?;
            (original_of(n).as_deref() == Some(name)).then(|| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, p)| p).collect()
}
