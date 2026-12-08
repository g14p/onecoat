// SPDX-License-Identifier: GPL-3.0-or-later
//! Finding notes in the open folder by name, by the text in them, or by the text of their PDF.
//!
//! Like Joplin, every note is read once into an index (its title, its text boxes, its PDF's text
//! page by page), and a search only scans that text in memory, folded to lower case ahead of time,
//! with the standard library's substring search (the same two-way/SIMD search ripgrep's literal
//! path uses). The index is kept on disk between runs, and a note is read again only when its size
//! or modification time changed, so the PDF text, the slow part, is extracted once per file version.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

const CACHE_VERSION: u64 = 1;

/// A note as the finder knows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    pub path: PathBuf,
    pub title: String,
    /// The note's text boxes, one per line.
    pub text: String,
    /// Its PDF's text, by PDF page.
    pub pdf: Vec<String>,
    folded_title: String,
    folded_text: String,
    folded_pdf: Vec<String>,
}

fn fold_char(c: char) -> char {
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

/// [s] in lower case, character for character (so positions carry over to [s]).
fn fold(s: &str) -> String {
    s.chars().map(fold_char).collect()
}

fn title_of(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    crate::library::title_of(&name)
}

impl Doc {
    pub fn new(path: PathBuf, text: String, pdf: Vec<String>) -> Doc {
        let title = title_of(&path);
        Doc { folded_title: fold(&title), folded_text: fold(&text), folded_pdf: pdf.iter().map(|p| fold(p)).collect(), path, title, text, pdf }
    }

    /// The note at [path] read: what it says, and what its PDF says. A file that does not read is
    /// still found by its name.
    pub fn read(path: &Path) -> Doc {
        let (text, pdf) = std::fs::read(path).ok().and_then(|b| contents(&b)).unwrap_or_default();
        Doc::new(path.to_path_buf(), text, pdf)
    }
}

/// The text boxes' text and the PDF's text of the note in [bytes].
fn contents(bytes: &[u8]) -> Option<(String, Vec<String>)> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut manifest = Vec::new();
    z.by_name("manifest.json").ok()?.read_to_end(&mut manifest).ok()?;
    let m: Value = serde_json::from_slice(&manifest).ok()?;
    let mut text = String::new();
    for page in m.get("pages").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
        for it in page.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            if crate::doc::kind(it) == "text" {
                if let Some(t) = it.get("text").and_then(Value::as_str) {
                    text.push_str(t);
                    text.push('\n');
                }
            }
        }
    }
    let mut pdf = Vec::new();
    if m.get("has_pdf").and_then(Value::as_bool) == Some(true) {
        let mut data = Vec::new();
        if let Ok(mut f) = z.by_name("assets/source.pdf") {
            let _ = f.read_to_end(&mut data);
        }
        if let Ok(doc) = crate::pdf::PdfDoc::open(data) {
            pdf = (0..doc.page_count()).map(|i| doc.page_text(i).text).collect();
        }
    }
    Some((text, pdf))
}

/// Where a note matched, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Name,
    Text,
    /// On this PDF page (0-based).
    Pdf(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    pub title: String,
    pub place: Place,
    /// Some of the text around the match (for a name match: the folder the note is in).
    pub snippet: String,
}

/// About [around] (a char index into [s]): a line's worth of [s], white space folded.
fn snippet(s: &str, around: usize, len: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let from = around.saturating_sub(30);
    let to = (around + len + 60).min(chars.len());
    let mut out = String::new();
    if from > 0 {
        out.push('…');
    }
    let mut space = false;
    for &c in &chars[from..to] {
        if c.is_whitespace() {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    if to < chars.len() {
        out.push('…');
    }
    out.trim().to_string()
}

/// The char index of [needle] in [hay], both folded.
fn find(hay: &str, needle: &str) -> Option<usize> {
    hay.find(needle).map(|b| hay[..b].chars().count())
}

/// The notes in [within] (and below) that hold every word of [query], in its name, its text or
/// its PDF, in any case. Name matches first, then text, then PDF; at most [limit].
pub fn search(docs: &[Arc<Doc>], within: &Path, query: &str, limit: usize) -> Vec<Hit> {
    let terms: Vec<String> = query.split_whitespace().map(fold).collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for d in docs.iter().filter(|d| d.path.starts_with(within)) {
        let in_title = |t: &str| d.folded_title.contains(t);
        let in_text = |t: &str| d.folded_text.contains(t);
        let in_pdf = |t: &str| d.folded_pdf.iter().position(|p| p.contains(t));
        if !terms.iter().all(|t| in_title(t) || in_text(t) || in_pdf(t).is_some()) {
            continue;
        }
        let first = &terms[0];
        let hit = if terms.iter().any(|t| in_title(t)) {
            let folder = d.path.parent().and_then(|p| p.strip_prefix(within).ok()).map(|p| p.display().to_string()).unwrap_or_default();
            Hit { path: d.path.clone(), title: d.title.clone(), place: Place::Name, snippet: folder }
        } else if let Some(t) = terms.iter().find(|t| in_text(t)) {
            let at = find(&d.folded_text, t).unwrap_or(0);
            Hit { path: d.path.clone(), title: d.title.clone(), place: Place::Text, snippet: snippet(&d.text, at, t.chars().count()) }
        } else {
            let page = in_pdf(first).unwrap_or(0);
            let at = find(&d.folded_pdf[page], first).unwrap_or(0);
            Hit { path: d.path.clone(), title: d.title.clone(), place: Place::Pdf(page), snippet: snippet(&d.pdf[page], at, first.chars().count()) }
        };
        hits.push(hit);
    }
    hits.sort_by_key(|h| (h.place, h.title.to_lowercase()));
    hits.truncate(limit);
    hits
}

// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Stamped {
    len: u64,
    modified: u128,
    doc: Arc<Doc>,
}

fn stamp(path: &Path) -> Option<(u64, u128)> {
    let m = std::fs::metadata(path).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((m.len(), t))
}

fn notes_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.')) {
            continue;
        }
        if p.is_dir() {
            notes_under(&p, out);
        } else if crate::library::is_note(&p) {
            out.push(p);
        }
    }
}

/// Every note read so far, with the size and time it was read at.
#[derive(Default, Clone)]
pub struct Index {
    notes: HashMap<PathBuf, Stamped>,
}

impl Index {
    /// Read again what changed under [root] and forget what is gone; the number of notes read.
    pub fn refresh(&mut self, root: &Path) -> usize {
        self.refresh_with(root, &mut |_, _, _| {})
    }

    /// [refresh], telling [progress] after each note read: the index so far, notes read, notes to read.
    pub fn refresh_with(&mut self, root: &Path, progress: &mut dyn FnMut(&Index, usize, usize)) -> usize {
        let mut found = Vec::new();
        notes_under(root, &mut found);
        let seen: std::collections::HashSet<&PathBuf> = found.iter().collect();
        self.notes.retain(|p, _| !p.starts_with(root) || seen.contains(p));
        let stale: Vec<(PathBuf, (u64, u128))> = found
            .iter()
            .filter_map(|p| {
                let s = stamp(p)?;
                let same = self.notes.get(p).is_some_and(|n| (n.len, n.modified) == s);
                (!same).then(|| (p.clone(), s))
            })
            .collect();
        let total = stale.len();
        for (i, (p, (len, modified))) in stale.into_iter().enumerate() {
            let doc = Arc::new(Doc::read(&p));
            self.notes.insert(p, Stamped { len, modified, doc });
            progress(self, i + 1, total);
        }
        total
    }

    pub fn docs(&self) -> Vec<Arc<Doc>> {
        self.notes.values().map(|n| n.doc.clone()).collect()
    }

    /// The index kept in [file], or an empty one when there is none that reads.
    pub fn load(file: &Path) -> Index {
        let v: Value = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        if v.get("onecoat_index").and_then(Value::as_u64) != Some(CACHE_VERSION) {
            return Index::default();
        }
        let mut notes = HashMap::new();
        for n in v.get("notes").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            let (Some(path), Some(len), Some(modified)) = (n.get("path").and_then(Value::as_str), n.get("len").and_then(Value::as_u64), n.get("modified").and_then(Value::as_str).and_then(|s| s.parse().ok())) else {
                continue;
            };
            let text = n.get("text").and_then(Value::as_str).unwrap_or("").to_string();
            let pdf = n.get("pdf").and_then(Value::as_array).map(|a| a.iter().map(|p| p.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
            let path = PathBuf::from(path);
            notes.insert(path.clone(), Stamped { len, modified, doc: Arc::new(Doc::new(path, text, pdf)) });
        }
        Index { notes }
    }

    /// Keep the index in [file] (written beside it first, then moved over it).
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let notes: Vec<Value> = self
            .notes
            .iter()
            .map(|(p, n)| json!({"path": p.to_string_lossy(), "len": n.len, "modified": n.modified.to_string(), "text": n.doc.text, "pdf": n.doc.pdf}))
            .collect();
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = file.with_extension("json.~onecoat");
        std::fs::write(&tmp, serde_json::to_vec(&json!({"onecoat_index": CACHE_VERSION, "notes": notes}))?)?;
        std::fs::rename(&tmp, file)
    }

    /// Where the index is kept: the user's cache folder.
    pub fn default_file() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
        Some(base.join("onecoat").join("search-index.json"))
    }
}

/// The index kept up to date on a thread of its own.
pub struct Finder {
    ask: Sender<PathBuf>,
    docs: Arc<Mutex<Arc<Vec<Arc<Doc>>>>>,
    /// Notes read and to read in the current pass; 0 of 0 when idle.
    pub done: Arc<AtomicUsize>,
    pub total: Arc<AtomicUsize>,
    busy: Arc<AtomicBool>,
    version: Arc<AtomicUsize>,
}

impl Finder {
    pub fn start(cache: Option<PathBuf>, repaint: impl Fn() + Send + 'static) -> Finder {
        let (ask, rx): (Sender<PathBuf>, Receiver<PathBuf>) = channel();
        let docs: Arc<Mutex<Arc<Vec<Arc<Doc>>>>> = Arc::default();
        let (done, total, busy, version) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let (d, dn, tt, b, v) = (docs.clone(), done.clone(), total.clone(), busy.clone(), version.clone());
        std::thread::Builder::new()
            .name("onecoat-finder".into())
            .spawn(move || {
                let mut ix = cache.as_deref().map(Index::load).unwrap_or_default();
                let publish = |ix: &Index| {
                    *d.lock().unwrap() = Arc::new(ix.docs());
                    v.fetch_add(1, Ordering::SeqCst);
                };
                publish(&ix);
                while let Ok(mut root) = rx.recv() {
                    // Only the latest request matters.
                    while let Ok(r) = rx.try_recv() {
                        root = r;
                    }
                    b.store(true, Ordering::SeqCst);
                    let mut last = std::time::Instant::now();
                    let read = ix.refresh_with(&root, &mut |ix, n, of| {
                        dn.store(n, Ordering::SeqCst);
                        tt.store(of, Ordering::SeqCst);
                        // Results grow while a big folder is read for the first time.
                        if last.elapsed() > std::time::Duration::from_millis(300) {
                            last = std::time::Instant::now();
                            publish(ix);
                            repaint();
                        }
                    });
                    publish(&ix);
                    if read > 0 {
                        if let Some(c) = &cache {
                            let _ = ix.save(c);
                        }
                    }
                    dn.store(0, Ordering::SeqCst);
                    tt.store(0, Ordering::SeqCst);
                    b.store(false, Ordering::SeqCst);
                    repaint();
                }
            })
            .expect("cannot start the finder thread");
        Finder { ask, docs, done, total, busy, version }
    }

    /// Bring the index up to date with what is under [root].
    pub fn update(&self, root: &Path) {
        let _ = self.ask.send(root.to_path_buf());
    }

    pub fn docs(&self) -> Arc<Vec<Arc<Doc>>> {
        self.docs.lock().unwrap().clone()
    }

    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    /// Goes up each time the index changes.
    pub fn version(&self) -> usize {
        self.version.load(Ordering::SeqCst)
    }
}

/// Where the magnifier searches: the whole vault [root], or only the folder chosen [folder] when
/// that is asked for (INTENTIONS 90).
pub fn scope_for(root: &Path, folder: &Path, only_here: bool) -> PathBuf {
    if only_here { folder } else { root }.to_path_buf()
}
