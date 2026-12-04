// SPDX-License-Identifier: GPL-3.0-or-later
//! The built-in folder browser behind File → Open folder: used when the desktop has no file
//! dialog to offer (inside Docker, or without an xdg-desktop-portal), and always on request.

use crate::library::is_note;
use std::path::{Path, PathBuf};

/// One folder in the browser.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    /// `.xnote` files directly in it.
    pub notes: usize,
    pub has_subdirs: bool,
}

fn visible(p: &Path) -> bool {
    !p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'))
}

fn children(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| visible(p)).collect()).unwrap_or_default()
}

/// Notes directly in [dir].
pub fn notes_here(dir: &Path) -> usize {
    children(dir).iter().filter(|p| p.is_file() && is_note(p)).count()
}

/// The visible subfolders of [dir], sorted by name (case-insensitive); none if it cannot be read.
pub fn list_dirs(dir: &Path) -> Vec<Entry> {
    let mut out: Vec<Entry> = children(dir)
        .into_iter()
        .filter(|p| p.is_dir())
        .map(|p| {
            let kids = children(&p);
            Entry {
                name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                notes: kids.iter().filter(|k| k.is_file() && is_note(k)).count(),
                has_subdirs: kids.iter().any(|k| k.is_dir()),
                path: p,
            }
        })
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

/// Where to start browsing: home, the usual cloud folders that exist under it, any [extra]
/// folders that exist (the container's /notes), and the file system root.
pub fn places(home: Option<&Path>, extra: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    if let Some(h) = home {
        out.push(("Home".to_string(), h.to_path_buf()));
        for name in ["Nextcloud", "ownCloud", "Seafile", "Dropbox", "OneDrive", "Google Drive", "pCloudDrive", "Sync", "Documents"] {
            let p = h.join(name);
            if p.is_dir() {
                out.push((name.to_string(), p));
            }
        }
    }
    for p in extra {
        if p.is_dir() && !out.iter().any(|(_, q)| q == p) {
            out.push((p.display().to_string(), p.clone()));
        }
    }
    out.push(("/".to_string(), PathBuf::from("/")));
    out
}

/// The notes directly in [dir], by title (file name without `.xnote`), sorted case-insensitively.
pub fn list_notes(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = children(dir)
        .into_iter()
        .filter(|p| p.is_file() && is_note(p))
        .map(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            (crate::library::title_of(&name), p)
        })
        .collect();
    out.sort_by_key(|(t, _)| t.to_lowercase());
    out
}

/// The files directly in [dir] ending in one of [exts] (any case), by name, for picking one (a PDF
/// to import, a picture to insert) when the desktop has no file dialog.
pub fn list_files(dir: &Path, exts: &[&str]) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = children(dir)
        .into_iter()
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x))))
        .map(|p| (p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), p))
        .collect();
    out.sort_by_key(|(n, _)| n.to_lowercase());
    out
}
