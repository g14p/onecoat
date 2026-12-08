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
    /// When it was made (ms since 1970): the `created` its manifest holds, as xnotes writes it;
    /// without one, the file's own times. Notes are listed in this order (INTENTIONS 66).
    pub created: i64,
    /// The manifest's own `created`, when it has one: with the file name, it tells this note
    /// from another that later took the same name ([crate::noteorder]).
    pub born: Option<i64>,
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
    rows_ordered(root, &|f: &Folder| (0..f.children.len()).collect())
}

/// As [rows], with each folder's subfolders in the order [order] gives (indices into its
/// `children`), the order they were dragged into (INTENTIONS 84).
pub fn rows_ordered<'a>(root: &'a Folder, order: &dyn Fn(&Folder) -> Vec<usize>) -> Vec<Row<'a>> {
    fn walk<'a>(f: &'a Folder, depth: usize, top: Option<[u8; 4]>, order: &dyn Fn(&Folder) -> Vec<usize>, out: &mut Vec<Row<'a>>) {
        let color = if depth >= 2 { top } else { f.color };
        out.push(Row { folder: f, depth, sub: depth >= 2, color });
        for i in order(f) {
            let Some(c) = f.children.get(i) else { continue };
            walk(c, depth + 1, if depth == 0 { c.color } else { top }, order, out);
        }
    }
    let mut out = vec![];
    walk(root, 0, None, order, &mut out);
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
            let (created, born) = created_ms(&p);
            notes.push(NoteRef { title, path: p, created, born });
        }
    }
    // Oldest first, as made; the same time (or none): by title.
    notes.sort_by(|a, b| a.created.cmp(&b.created).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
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
        let interesting = is_note(p) || p.file_name().is_some_and(|n| n == "colors.json" || n == crate::noteorder::FILE_NAME);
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
            // Hidden folders are skipped, except the xnotes sidecar that holds colors.json and
            // OneCoat's own (the notes' display order).
            if !name.starts_with('.') || name == ".xnote" || name == crate::noteorder::DIR_NAME {
                f(&p);
                walk(&p, f);
            }
        } else {
            f(&p);
        }
    }
}

/// When the note at [path] was made, in ms since 1970: its manifest's `created` (xnotes writes it
/// into every note and canvas), else the file's creation time, else its last change. Read once per
/// file version (path, size, modified time). Also the manifest's own time, when it has one.
pub fn created_ms(path: &Path) -> (i64, Option<i64>) {
    use std::sync::{Mutex, OnceLock};
    type Key = (PathBuf, u64, Option<std::time::SystemTime>);
    type Made = (i64, Option<i64>);
    static CACHE: OnceLock<Mutex<HashMap<Key, Made>>> = OnceLock::new();
    let meta = std::fs::metadata(path).ok();
    let key = (path.to_path_buf(), meta.as_ref().map_or(0, |m| m.len()), meta.as_ref().and_then(|m| m.modified().ok()));
    let cache = CACHE.get_or_init(Default::default);
    if let Some(v) = cache.lock().ok().and_then(|c| c.get(&key).copied()) {
        return v;
    }
    let ms = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let born = manifest_created(path);
    let v = (born.or_else(|| meta.as_ref().and_then(|m| m.created().ok()).map(ms)).or_else(|| key.2.map(ms)).unwrap_or(0), born);
    if let Ok(mut c) = cache.lock() {
        c.insert(key, v);
    }
    v
}

/// The `created` in a note's manifest.json (RFC 3339), in ms. Only the manifest's start is read
/// (xnotes and OneCoat write it before the pages, which can be large).
pub fn manifest_created(path: &Path) -> Option<i64> {
    use std::io::Read;
    let f = std::fs::File::open(path).ok()?;
    let mut z = zip::ZipArchive::new(f).ok()?;
    let m = z.by_name("manifest.json").ok()?;
    let mut head = Vec::new();
    m.take(64 * 1024).read_to_end(&mut head).ok()?;
    created_in(&String::from_utf8_lossy(&head))
}

/// The top-level `"created": "…"` in the start of a manifest's JSON text, in ms.
pub fn created_in(json: &str) -> Option<i64> {
    let mut rest = json;
    while let Some(i) = rest.find("\"created\"") {
        let after = rest[i + 9..].trim_start();
        if let Some(v) = after.strip_prefix(':').map(str::trim_start).and_then(|v| v.strip_prefix('"')) {
            let end = v.find('"')?;
            if let Ok(t) = chrono::DateTime::parse_from_rfc3339(&v[..end]) {
                return Some(t.timestamp_millis());
            }
        }
        rest = &rest[i + 9..];
    }
    None
}
