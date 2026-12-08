// SPDX-License-Identifier: GPL-3.0-or-later
//! Twins: one note in two places (INTENTIONS 81). A note moved (or renamed) on one device and
//! edited on another one before that device heard of the move comes back twice: the edit is
//! uploaded to the old place, the moved note is at the new one. OneCoat merges the two (the same
//! three-way merge as for an open note, src/sync/merge.rs) and keeps the note where the last move
//! put it: **a move counts, an edit does not**. Only when two devices moved it to different places
//! does the later move win.
//!
//! The .xnote format has no ids, so a twin is told by its manifest's `created` time, and by this
//! machine's history of the note ([History], which notes the places the note had). Silent only
//! when it is clear:
//!
//! * this machine moved the note away from where the other file is (its history says so); or
//! * this machine knows only one of the two files, and both changed since a version it knows: the
//!   other one was moved there elsewhere. (A copy made on purpose, of which only one was edited,
//!   is left alone.)
//!
//! Two files both known here, both changed since a shared version, are asked about once
//! ([Verdict::Ask]); "keep both" is remembered ([Kept]). Anything else is left as it is. A copy
//! OneCoat makes gets its own `created` time (`files::copy_note`), so it is never a twin.
//!
//! The file not kept is put into the history (30 days), never just deleted.

use super::history::{choose, now_ms, SEARCH};
use super::merge::{distance, merge3, Base};
use super::{FileStore, History, Store};
use crate::doc::Doc;
use crate::library::NoteRef;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Where the history of the note at a path is kept.
pub type HistoryDir<'a> = Box<dyn Fn(&Path) -> Option<PathBuf> + 'a>;

/// What this machine knows, given from outside so it can be tested.
pub struct Env<'a> {
    /// Where the history of the note at a path is kept ([History::folder_for]).
    pub history_dir: HistoryDir<'a>,
    /// When the file at a path arrived on this machine (ms): for two moves, which was later.
    pub arrived: &'a dyn Fn(&Path) -> u64,
    /// Whether the file at a path has stopped changing (not still being synced).
    pub settled: &'a dyn Fn(&Path) -> bool,
}

impl Env<'_> {
    /// The history of the note at [p], when this machine has kept versions of it.
    fn history(&self, p: &Path) -> Option<History> {
        let dir = (self.history_dir)(p)?;
        let h = History::at(dir);
        (!h.versions(1).is_empty()).then_some(h)
    }
}

/// What to do with two notes of the same `created` time.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// One note: merge [drop] into [keep], which stays where it is; [drop] goes.
    Merge { keep: PathBuf, drop: PathBuf },
    /// Perhaps one note, perhaps a copy made on purpose: the user decides.
    Ask { a: PathBuf, b: PathBuf },
    Leave,
}

/// What [resolve] did.
#[derive(Debug)]
pub struct Resolved {
    pub kept: PathBuf,
    /// Items both sides changed differently, now on the page twice.
    pub conflicts: usize,
    pub notices: Vec<String>,
}

fn read(p: &Path) -> Option<Doc> {
    Doc::from_bytes(&std::fs::read(p).ok()?).ok()
}

/// The version of [h] both [mine] and [theirs] grew from: the one nearest theirs.
fn ancestor(h: &History, theirs: &Doc) -> Option<Base> {
    let cands: Vec<Base> = h.versions(SEARCH).into_iter().map(|(_, b)| b).collect();
    choose(&cands, theirs).map(|i| cands[i].clone())
}

/// Whether [a] and [b] are one note in two places, and if so which place to keep.
pub fn decide(a: &Path, b: &Path, env: &Env) -> Verdict {
    let (Some(da), Some(db)) = (read(a), read(b)) else { return Verdict::Leave };
    let created = |d: &Doc| d.manifest.get("created").and_then(Value::as_str).map(str::to_string);
    if created(&da).is_none() || created(&da) != created(&db) {
        return Verdict::Leave;
    }
    match (env.history(a), env.history(b)) {
        (Some(h), None) => one_known(&h, a, &da, b, &db, env),
        (None, Some(h)) => one_known(&h, b, &db, a, &da, env),
        (Some(ha), Some(_)) => {
            // Both known here (both opened here): a copy, or one note? Asked, if both changed since
            // a version they share.
            match ancestor(&ha, &db) {
                Some(anc) if distance(&anc, &da) > 0 && distance(&anc, &db) > 0 && distance(&anc, &db) <= distance(&Base::of(&da), &db) => {
                    Verdict::Ask { a: a.to_path_buf(), b: b.to_path_buf() }
                }
                _ => Verdict::Leave,
            }
        }
        (None, None) => Verdict::Leave,
    }
}

/// This machine knows the note at [x] (history [h]); [y] is the other file.
fn one_known(h: &History, x: &Path, dx: &Doc, y: &Path, dy: &Doc, env: &Env) -> Verdict {
    let Some(anc) = ancestor(h, dy) else { return Verdict::Leave };
    let mut places = h.places();
    if places.is_empty() {
        places.push((x.to_path_buf(), 0));
    }
    let keep = |k: &Path, d: &Path| Verdict::Merge { keep: k.to_path_buf(), drop: d.to_path_buf() };
    // This machine moved the note away from y: the file there is the old place come back.
    if places[..places.len() - 1].iter().any(|(p, _)| p == y) {
        return keep(x, y);
    }
    // y is a place this machine never knew: moved there elsewhere, or a copy. Only when both
    // changed since a shared version is it the same note.
    if distance(&anc, dx) == 0 || distance(&anc, dy) == 0 {
        return Verdict::Leave;
    }
    match places.len() {
        // Only the other device moved it.
        1 => keep(y, x),
        // Both moved it: the later move wins (the other one as late as the file came here).
        _ => {
            let ours = places.last().map_or(0, |p| p.1);
            if (env.arrived)(y) > ours {
                keep(y, x)
            } else {
                keep(x, y)
            }
        }
    }
}

/// Merge [drop] into [keep]: the merged note is written at [keep], [drop] goes into the history
/// (which ends up with [keep]).
pub fn resolve(keep: &Path, drop: &Path, env: &Env) -> Result<Resolved, String> {
    let drop_bytes = std::fs::read(drop).map_err(|e| e.to_string())?;
    let mine = read(keep).ok_or("the note to keep cannot be read")?;
    let theirs = Doc::from_bytes(&drop_bytes)?;
    // The history: the kept note's, else the dropped one's, which then goes along to [keep].
    let mut h = match (env.history(keep), env.history(drop)) {
        (Some(h), _) => h,
        (None, Some(mut h)) => {
            if let Some(new) = (env.history_dir)(keep) {
                h.move_dir(drop, keep, new);
            }
            h
        }
        (None, None) => return Err("no earlier version of the note is known here".into()),
    };
    let anc = ancestor(&h, &theirs).or_else(|| ancestor(&h, &mine)).ok_or("no earlier version of the note is known here")?;
    let r = merge3(&anc, &theirs, &mine);
    if r.failed {
        return Err("the two versions could not be merged".into());
    }
    let bytes = r.doc.to_bytes()?;
    FileStore::new(keep).write(&bytes).map_err(|e| e.to_string())?;
    h.stash(&drop_bytes, "twin", now_ms());
    std::fs::remove_file(drop).map_err(|e| e.to_string())?;
    h.record(&r.doc, now_ms());
    Ok(Resolved { kept: keep.to_path_buf(), conflicts: r.conflicts.len(), notices: r.notices })
}

/// The twins among [notes] (every note of the vault) that are settled and not kept apart by the
/// user, with what to do; each file in one verdict at most.
pub fn scan(notes: &[NoteRef], env: &Env, kept: &Kept) -> Vec<Verdict> {
    let mut by_born: std::collections::BTreeMap<i64, Vec<&NoteRef>> = Default::default();
    for n in notes {
        if let Some(b) = n.born {
            by_born.entry(b).or_default().push(n);
        }
    }
    let mut out = vec![];
    let mut used: std::collections::HashSet<PathBuf> = Default::default();
    for group in by_born.values().filter(|g| g.len() > 1) {
        for (i, a) in group.iter().enumerate() {
            for b in &group[i + 1..] {
                let (a, b) = (&a.path, &b.path);
                if used.contains(a) || used.contains(b) || kept.contains(a, b) || !(env.settled)(a) || !(env.settled)(b) {
                    continue;
                }
                let v = decide(a, b, env);
                if v != Verdict::Leave {
                    used.insert(a.clone());
                    used.insert(b.clone());
                    out.push(v);
                }
            }
        }
    }
    out
}

/// How long a file must be unchanged before it counts as arrived (a sync client writes it in parts).
pub const SETTLE_MS: u64 = 5_000;

/// Whether a file last changed at [changed] (ms) has settled by [now].
pub fn settled(changed: u64, now: u64) -> bool {
    now >= changed && now - changed >= SETTLE_MS
}

/// Whether a possible twin among [notes] is still arriving, so [scan] should run again soon.
pub fn waiting(notes: &[NoteRef], env: &Env) -> bool {
    let mut count: std::collections::HashMap<i64, usize> = Default::default();
    for b in notes.iter().filter_map(|n| n.born) {
        *count.entry(b).or_default() += 1;
    }
    notes.iter().any(|n| n.born.is_some_and(|b| count[&b] > 1) && !(env.settled)(&n.path))
}

/// Pairs the user chose to keep apart ("keep both"): never asked about or merged again.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Kept {
    pairs: Vec<(PathBuf, PathBuf)>,
}

impl Kept {
    fn pair(a: &Path, b: &Path) -> (PathBuf, PathBuf) {
        if a <= b {
            (a.to_path_buf(), b.to_path_buf())
        } else {
            (b.to_path_buf(), a.to_path_buf())
        }
    }

    pub fn add(&mut self, a: &Path, b: &Path) {
        let p = Kept::pair(a, b);
        if !self.pairs.contains(&p) {
            self.pairs.push(p);
        }
    }

    pub fn contains(&self, a: &Path, b: &Path) -> bool {
        self.pairs.contains(&Kept::pair(a, b))
    }

    pub fn to_json(&self) -> Value {
        json!({"pairs": self.pairs.iter().map(|(a, b)| json!([a.to_string_lossy(), b.to_string_lossy()])).collect::<Vec<_>>()})
    }

    pub fn from_json(v: &Value) -> Kept {
        let pairs = v.get("pairs").and_then(Value::as_array).into_iter().flatten().filter_map(|p| Some((PathBuf::from(p.get(0)?.as_str()?), PathBuf::from(p.get(1)?.as_str()?)))).collect();
        Kept { pairs }
    }

    /// Where the choices are kept on this machine (next to the histories).
    pub fn file() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
        Some(base.join("onecoat").join("twins-kept.json"))
    }

    pub fn load() -> Kept {
        Kept::file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).map(|v| Kept::from_json(&v)).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(f) = Kept::file() {
            if let Some(d) = f.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(f, self.to_json().to_string());
        }
    }
}
