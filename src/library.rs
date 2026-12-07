// SPDX-License-Identifier: GPL-3.0-or-later
//! The folder tree: every folder that holds notes (at any depth), its colour from the xnotes
//! `.xnote/colors.json` sidecar, and the notes in it. Hidden folders are skipped.

use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct NoteRef {
    /// The file name without `.xnote`.
    pub title: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Folder {
    pub name: String,
    pub path: PathBuf,
    pub color: Option<[u8; 4]>,
    pub notes: Vec<NoteRef>,
    pub children: Vec<Folder>,
}

impl Folder {
    /// Notes in this folder and below.
    pub fn count(&self) -> usize {
        self.notes.len() + self.children.iter().map(Folder::count).sum::<usize>()
    }

    /// The folder at [path], here or below.
    pub fn find(&self, path: &Path) -> Option<&Folder> {
        if self.path == path {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(path))
    }
}

/// A row of the folder list. In a vault (the synced folder all notes live in) there are
/// **folders**; a folder inside a folder is a **subfolder**: OneCoat never makes one (a new
/// folder always goes into the vault), but other clients may. A subfolder shows its top folder's
/// colour, whatever its own sidecar says (INTENTIONS 60).
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    pub folder: &'a Folder,
    /// 0: the vault itself, 1: a folder, 2 and more: a subfolder.
    pub depth: usize,
    pub sub: bool,
    /// The colour shown: a folder's own, a subfolder's top folder's.
    pub color: Option<[u8; 4]>,
}

/// The vault [root] and every folder below it, in order, as the folder list shows them.
pub fn rows(root: &Folder) -> Vec<Row<'_>> {
    fn walk<'a>(f: &'a Folder, depth: usize, top: Option<[u8; 4]>, out: &mut Vec<Row<'a>>) {
        let color = if depth >= 2 { top } else { f.color };
        out.push(Row { folder: f, depth, sub: depth >= 2, color });
        for c in &f.children {
            walk(c, depth + 1, if depth == 0 { c.color } else { top }, out);
        }
    }
    let mut out = vec![];
    walk(root, 0, None, &mut out);
    out
}

/// The file kinds shown as notes: paged notes and infinite canvases.
pub const NOTE_EXTS: [&str; 2] = ["xnote", "xcanvas"];

pub fn is_note(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| NOTE_EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// A note's title: its file name without `.xnote` or `.xcanvas` (in any case).
pub fn title_of(file_name: &str) -> String {
    for ext in NOTE_EXTS {
        let n = file_name.len();
        if n > ext.len() + 1 && file_name.is_char_boundary(n - ext.len() - 1) {
            let (stem, tail) = file_name.split_at(n - ext.len() - 1);
            if tail.strip_prefix('.').is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
                return stem.to_string();
            }
        }
    }
    file_name.to_string()
}

fn hidden(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'))
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
    v
}

/// The colours a folder's sidecar gives its children, by name. xnotes writes `#rrggbb`;
/// `#aarrggbb` (alpha first, Android's form) is read too.
fn colors(dir: &Path) -> HashMap<String, [u8; 4]> {
    let text = std::fs::read_to_string(dir.join(".xnote").join("colors.json")).unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let mut out = HashMap::new();
    if let Some(m) = v.get("colors").and_then(Value::as_object) {
        for (k, c) in m {
            if let Some(c) = c.as_str().and_then(parse_hex) {
                out.insert(k.clone(), c);
            }
        }
    }
    out
}

fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    let b = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some([b(0)?, b(2)?, b(4)?, 255]),
        8 => Some([b(2)?, b(4)?, b(6)?, b(0)?]),
        _ => None,
    }
}

/// The tree under [root]. Folders with no notes anywhere below are left out (the root stays),
/// except empty ones: a folder just made, waiting for its first note.
pub fn scan(root: &Path) -> Folder {
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| root.display().to_string());
    scan_dir(root, name, None)
}

fn scan_dir(dir: &Path, name: String, color: Option<[u8; 4]>) -> Folder {
    let cols = colors(dir);
    let mut notes = Vec::new();
    let mut children = Vec::new();
    for p in entries(dir) {
        if hidden(&p) {
            continue;
        }
        if p.is_dir() {
            let n = p.file_name().unwrap().to_string_lossy().into_owned();
            let c = cols.get(&n).copied();
            let f = scan_dir(&p, n, c);
            if f.count() > 0 || is_empty(&p, &f) {
                children.push(f);
            }
        } else if is_note(&p) {
            let title = title_of(&p.file_name().unwrap().to_string_lossy());
            notes.push(NoteRef { title, path: p });
        }
    }
    Folder { name, path: dir.to_path_buf(), color, notes, children }
}

/// Whether [dir] holds nothing but (hidden entries and) folders that are shown as empty.
fn is_empty(dir: &Path, f: &Folder) -> bool {
    let files = entries(dir).into_iter().filter(|p| !hidden(p) && !p.is_dir()).count();
    let dirs = entries(dir).into_iter().filter(|p| !hidden(p) && p.is_dir()).count();
    files == 0 && dirs == f.children.len()
}

/// A cheap summary of every note and colour file under [root] (path, size, modified time). It
/// changes when one is added, removed or rewritten; polling compares it.
pub fn fingerprint(root: &Path) -> u64 {
    let mut h = DefaultHasher::new();
    walk(root, &mut |p: &Path| {
        // Folders count too, so one made or removed elsewhere shows up.
        if p.is_dir() {
            p.hash(&mut h);
            return;
        }
        let interesting = is_note(p) || p.file_name().is_some_and(|n| n == "colors.json");
        if interesting {
            if let Ok(m) = std::fs::metadata(p) {
                p.hash(&mut h);
                m.len().hash(&mut h);
                m.modified().ok().hash(&mut h);
            }
        }
    });
    h.finish()
}

fn walk(dir: &Path, f: &mut dyn FnMut(&Path)) {
    for p in entries(dir) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if p.is_dir() {
            // Hidden folders are skipped, except the xnotes sidecar that holds colors.json.
            if !name.starts_with('.') || name == ".xnote" {
                f(&p);
                walk(&p, f);
            }
        } else {
            f(&p);
        }
    }
}
