// SPDX-License-Identifier: GPL-3.0-or-later
//! Earlier versions of a note, for finding the version another device edited (md/sync_concept.md
//! §5). Only manifests are kept (with their entries' hashes), outside the synced folder, in
//! `$XDG_DATA_HOME/onecoat/history/<hash of the note's path>/`, thinned out as they age.

use super::merge::{distance, fnv, key, Base};
use crate::doc::Doc;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;
/// Every version younger than this is kept.
const ALL: u64 = 15 * MINUTE;
/// Then one per slot of this length, up to [SLOTS_UNTIL].
const SLOT: u64 = 10 * MINUTE;
const SLOTS_UNTIL: u64 = 2 * DAY;
/// Then one a day, up to this age.
const DAYS_UNTIL: u64 = 30 * DAY;
const MAX_VERSIONS: usize = 400;
const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// How many versions the ancestor search looks at, at most.
pub const SEARCH: usize = 60;

const STASH_DAYS: u64 = 30;
/// The file in a history folder listing where the note has been.
const PLACES: &str = "places.json";

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Which of the versions made at [times] (ms) to keep at [now] (§5.2): every recent one, then the
/// newest of each 10-minute slot, then of each day; at most [MAX_VERSIONS].
pub fn keep(times: &[u64], now: u64) -> Vec<bool> {
    let mut order: Vec<usize> = (0..times.len()).collect();
    order.sort_by(|a, b| times[*b].cmp(&times[*a]));
    let mut out = vec![false; times.len()];
    let mut seen = std::collections::HashSet::new();
    let mut kept = 0;
    for i in order {
        let age = now.saturating_sub(times[i]);
        let ok = if age <= ALL {
            true
        } else if age <= SLOTS_UNTIL {
            seen.insert((1, times[i] / SLOT))
        } else if age <= DAYS_UNTIL {
            seen.insert((2, times[i] / DAY))
        } else {
            false
        };
        if ok && kept < MAX_VERSIONS {
            out[i] = true;
            kept += 1;
        }
    }
    out
}

/// The candidate [theirs] grew from (§5.3): the nearest by [distance], and among those about as
/// near, the oldest. Candidates are newest first; an exact match ends the search.
pub fn choose(cands: &[Base], theirs: &Doc) -> Option<usize> {
    let mut d = Vec::with_capacity(cands.len());
    for c in cands {
        let x = distance(c, theirs);
        d.push(x);
        if x == 0 {
            return Some(d.len() - 1);
        }
    }
    let min = *d.iter().min()?;
    let slack = (min / 20).max(1);
    let old = (0..d.len()).rev().find(|&i| d[i] <= min + slack)?;
    // The bias is for the items. Versions with the very same pages differ only in the note's own
    // fields (bookmarks, …): there the one whose fields theirs has wins (INTENTIONS 163).
    let rest = |m: &serde_json::Value| m.as_object().map(|o| o.iter().filter(|(k, _)| k.as_str() != "pages" && k.as_str() != "writer").map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>());
    let theirs_rest = rest(&theirs.manifest);
    if rest(&cands[old].manifest) == theirs_rest {
        return Some(old);
    }
    let same = (0..cands.len()).find(|&i| cands[i].manifest.get("pages") == cands[old].manifest.get("pages") && rest(&cands[i].manifest) == theirs_rest);
    Some(same.unwrap_or(old))
}

pub struct History {
    dir: Option<PathBuf>,
    /// Without a folder (tests, or nowhere to write): versions in memory, newest last.
    mem: Vec<(u64, Base)>,
    /// Without a folder: the places the note had ([History::places]).
    mem_places: Vec<(PathBuf, u64)>,
    /// A version being written in the background (saving does not wait for it); anything that
    /// reads the folder waits first, so it always sees it.
    pending: std::sync::Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Drop for History {
    fn drop(&mut self) {
        self.flush();
    }
}

impl History {
    pub fn memory() -> History {
        History { dir: None, mem: vec![], mem_places: vec![], pending: Default::default() }
    }

    pub fn at(dir: impl Into<PathBuf>) -> History {
        History { dir: Some(dir.into()), mem: vec![], mem_places: vec![], pending: Default::default() }
    }

    /// Where versions of the note at [path] are kept.
    pub fn folder_for(path: &Path) -> Option<PathBuf> {
        let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        Some(base.join("onecoat").join("history").join(format!("{:016x}", fnv(abs.to_string_lossy().as_bytes()))))
    }

    /// The history of the note at [path] (in memory when there is no data folder).
    pub fn for_note(path: &Path) -> History {
        History::folder_for(path).map_or_else(History::memory, History::at)
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Wait for a version still being written.
    pub fn flush(&self) {
        let h = self.pending.lock().ok().and_then(|mut p| p.take());
        if let Some(h) = h {
            let _ = h.join();
        }
    }

    fn files(&self) -> Vec<(u64, PathBuf)> {
        self.flush();
        let Some(dir) = &self.dir else { return vec![] };
        files_in(dir)
    }

    fn id(b: &Base) -> u64 {
        let mut e: Vec<(&String, &u64)> = b.entries.iter().collect();
        e.sort();
        key(&json!([b.manifest.as_ref(), format!("{e:?}")]))
    }

    /// Keep [doc] as a version made at [now] (ms), unless it is the newest one already.
    pub fn record(&mut self, doc: &Doc, now: u64) {
        self.record_base(Base::of(doc), now);
    }

    /// [record] with the note's [Base] already worked out. With a folder, the version is written
    /// in the background (its id too: for a big note that takes long, INTENTIONS 176).
    pub fn record_base(&mut self, b: Base, now: u64) {
        match &self.dir {
            None => {
                let id = History::id(&b);
                if self.mem.last().is_some_and(|(_, l)| History::id(l) == id) {
                    return;
                }
                self.mem.push((now, b));
                let times: Vec<u64> = self.mem.iter().map(|(t, _)| *t).collect();
                let k = keep(&times, now);
                let mut i = 0;
                self.mem.retain(|_| {
                    i += 1;
                    k[i - 1]
                });
            }
            Some(dir) => {
                // The UI thread never waits here (INTENTIONS 176): the version before this one
                // is waited for on the new thread, so they are still written in order.
                let before = self.pending.lock().ok().and_then(|mut p| p.take());
                let dir = dir.clone();
                let h = std::thread::spawn(move || {
                    if let Some(before) = before {
                        let _ = before.join();
                    }
                    let id = History::id(&b);
                    let files = files_in(&dir);
                    if files.last().is_some_and(|(_, p)| p.to_string_lossy().contains(&format!("-{id:016x}."))) {
                        return;
                    }
                    if std::fs::create_dir_all(&dir).is_err() {
                        return;
                    }
                    let entries: serde_json::Map<String, Value> = b.entries.iter().map(|(n, h)| (n.clone(), json!(format!("{h:016x}")))).collect();
                    let body = json!({"manifest": b.manifest.as_ref(), "entries": entries});
                    let path = dir.join(format!("{now}-{id:016x}.version"));
                    let _ = write_zip(&path, "version.json", body.to_string().as_bytes());
                    prune_dir(&dir, now);
                });
                if let Ok(mut p) = self.pending.lock() {
                    *p = Some(h);
                }
            }
        }
    }

    /// Thin the versions out (§5.2), and keep the folder under [MAX_BYTES].
    pub fn prune(&mut self, now: u64) {
        self.flush();
        if let Some(dir) = &self.dir {
            prune_dir(dir, now);
        }
    }

    /// Up to [limit] versions, newest first.
    pub fn versions(&self, limit: usize) -> Vec<(u64, Base)> {
        if self.dir.is_none() {
            return self.mem.iter().rev().take(limit).cloned().collect();
        }
        self.files().into_iter().rev().take(limit).filter_map(|(t, p)| Some((t, read_version(&p)?))).collect()
    }

    /// Put a whole file away here (a merged conflict copy, a version a manual save overwrote).
    pub fn stash(&mut self, bytes: &[u8], label: &str, now: u64) -> Option<PathBuf> {
        self.flush();
        let dir = self.dir.as_ref()?;
        std::fs::create_dir_all(dir).ok()?;
        let p = dir.join(format!("{now}-{label}.xnote"));
        std::fs::write(&p, bytes).ok()?;
        Some(p)
    }

    /// The note went from [from] to [path] (moved or renamed, here or elsewhere): its history
    /// goes along, and the move is noted ([History::places]).
    pub fn move_to(&mut self, from: &Path, path: &Path) {
        self.flush();
        match History::folder_for(path) {
            Some(new) if self.dir.is_some() => self.move_dir(from, path, new),
            _ => self.note_place(from, path),
        }
    }

    /// [move_to] with the new history folder given ([new]).
    pub fn move_dir(&mut self, from: &Path, path: &Path, new: PathBuf) {
        self.flush();
        if let Some(old) = self.dir.clone() {
            if new != old && old.exists() && !new.exists() {
                if let Some(parent) = new.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::rename(&old, &new);
            }
            self.dir = Some(new);
        }
        self.note_place(from, path);
    }

    /// Where the note has been, oldest first, with when it got there (ms; 0: from the start,
    /// as far as this machine knows). Empty: it never moved since this machine knew it. Twins
    /// use it to tell where the last move put a note (src/sync/twins.rs).
    pub fn places(&self) -> Vec<(PathBuf, u64)> {
        let Some(dir) = &self.dir else { return self.mem_places.clone() };
        let Ok(text) = std::fs::read_to_string(dir.join(PLACES)) else { return vec![] };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return vec![] };
        v.as_array().into_iter().flatten().filter_map(|p| Some((PathBuf::from(p.get(0)?.as_str()?), p.get(1)?.as_u64()?))).collect()
    }

    fn note_place(&mut self, from: &Path, to: &Path) {
        let mut places = self.places();
        if places.is_empty() {
            places.push((from.to_path_buf(), 0));
        }
        if places.last().is_some_and(|p| p.0 == to) {
            return;
        }
        places.push((to.to_path_buf(), now_ms()));
        // The last 50 are plenty.
        let skip = places.len().saturating_sub(50);
        places.drain(..skip);
        match &self.dir {
            None => self.mem_places = places,
            Some(dir) => {
                let v: Vec<Value> = places.iter().map(|(p, t)| json!([p.to_string_lossy(), t])).collect();
                if std::fs::create_dir_all(dir).is_ok() {
                    let _ = std::fs::write(dir.join(PLACES), Value::Array(v).to_string());
                }
            }
        }
    }
}

fn prune_dir(dir: &Path, now: u64) {
    let files = files_in(dir);
    let times: Vec<u64> = files.iter().map(|(t, _)| *t).collect();
    let k = keep(&times, now);
    let mut size = 0u64;
    for ((_, p), keep) in files.iter().zip(&k).rev() {
        let len = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        if !keep || size + len > MAX_BYTES {
            let _ = std::fs::remove_file(p);
        } else {
            size += len;
        }
    }
    // Whole files put away (overwritten versions, merged conflict copies): kept 30 days.
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let t = name.split('-').next().and_then(|t| t.parse::<u64>().ok());
        if let (true, Some(t)) = (name.ends_with(".xnote"), t) {
            if now.saturating_sub(t) > STASH_DAYS * DAY {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// The versions kept in [dir], oldest first.
fn files_in(dir: &Path) -> Vec<(u64, PathBuf)> {
    let mut v: Vec<(u64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?;
            if !name.ends_with(".version") {
                return None;
            }
            Some((name.split('-').next()?.parse().ok()?, p))
        })
        .collect();
    v.sort();
    v
}

fn write_zip(path: &Path, name: &str, data: &[u8]) -> std::io::Result<()> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    z.start_file(name, opt).map_err(std::io::Error::other)?;
    z.write_all(data)?;
    let bytes = z.finish().map_err(std::io::Error::other)?.into_inner();
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, path)
}

fn read_version(p: &Path) -> Option<Base> {
    let bytes = std::fs::read(p).ok()?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut s = String::new();
    z.by_name("version.json").ok()?.read_to_string(&mut s).ok()?;
    let v: Value = serde_json::from_str(&s).ok()?;
    let entries: HashMap<String, u64> = v.get("entries")?.as_object()?.iter().filter_map(|(k, h)| Some((k.clone(), u64::from_str_radix(h.as_str()?, 16).ok()?))).collect();
    Some(Base { manifest: std::sync::Arc::new(v.get("manifest")?.clone()), entries })
}
