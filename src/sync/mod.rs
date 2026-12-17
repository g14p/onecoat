// SPDX-License-Identifier: GPL-3.0-or-later
//! Keeping an open note and its file in step: the editor's only way to load and save. Kept apart
//! on purpose, so a later sync design can replace what is in here without touching the editor
//! (README.md next to this file is the contract; ../../md/sync_concept.md the design).
//!
//! Smart mode: edits are saved shortly after they are made. Whenever the file turns out to have
//! changed (another device, through the synced folder), the version it grew from is looked up in
//! the history and the two are merged three-way ([merge]). Where both changed the same thing
//! differently, both are kept and listed as [Conflict]s, which never block editing.
//!
//! Manual mode: nothing is merged or saved on its own; [Session::force_save] writes over the file.

pub mod copies;
pub mod history;
pub mod lineage;
pub mod merge;
pub mod store;
pub mod text;
pub mod twins;

pub use history::History;
pub use lineage::Lineage;
pub use merge::{Base, Conflict};
pub use store::{FileStore, MemoryStore, Stamp, Store};

use crate::doc::Doc;
use serde_json::Value;
use crate::ops::{apply_all, locate, Op};
use history::now_ms;
use merge::{close, fnv, merge3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Save on its own, merge what other devices change (the default).
    Smart,
    /// Save with Ctrl+S, over whatever the file holds.
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Mine,
    Theirs,
    Both,
}

/// What a check or a save did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The file is as last read or written.
    Unchanged,
    /// The edits were written.
    Saved,
    /// The note now shows the file as it is (it changed, and nothing here needed merging).
    Reloaded,
    /// The file changed and was merged with the edits here; this many items are in conflict.
    Merged(usize),
    /// Manual mode: the file changed while there are unsaved edits here; nothing was merged.
    ChangedOnDisk,
    /// The file is gone (deleted or renamed elsewhere).
    Gone,
    /// The file cannot be read as a note right now (most likely still arriving): try again soon.
    Busy(String),
    Error(String),
}

/// A save begun by [Session::begin_save]: [SaveJob::run] it on any thread, then hand the result
/// to [Session::finish_save].
pub struct SaveJob {
    snapshot: crate::doc::Snapshot,
    stager: store::Stager,
    /// The file's hash and stamp, and the note's version, when it began.
    hash: u64,
    stamp: Option<Stamp>,
    version: u64,
    /// What catching up with the file found first.
    checked: Outcome,
}

/// A [SaveJob] that ran: the note written aside, not yet in place.
pub struct SaveDone {
    result: Result<Written, String>,
    hash: u64,
    stamp: Option<Stamp>,
    version: u64,
    checked: Outcome,
}

struct Written {
    staged: store::Staged,
    hash: u64,
    base: Base,
}

impl SaveJob {
    /// What catching up with the file found before the save began (a merge is to be shown now,
    /// not when the save is done).
    pub fn checked(&self) -> &Outcome {
        &self.checked
    }

    /// The slow part of a save: zip the note, write it aside, and work out the version it is.
    pub fn run(self) -> SaveDone {
        let SaveJob { snapshot, stager, hash, stamp, version, checked } = self;
        let result = (|| {
            let crate::doc::Written { bytes, json, all } = snapshot.into_file()?;
            let written = fnv(&bytes);
            let manifest = crate::doc::Snapshot::manifest_of(&json)?;
            let base = Base { manifest: std::sync::Arc::new(manifest), entries: all.iter().map(|e| (e.name.clone(), fnv(&e.data))).collect() };
            let staged = stager(bytes).map_err(|e| format!("cannot save: {e}"))?;
            Ok(Written { staged, hash: written, base })
        })();
        SaveDone { result, hash, stamp, version, checked }
    }
}

pub struct Session {
    store: Box<dyn Store>,
    history: History,
    mode: Mode,
    /// The note as shown and edited.
    doc: Doc,
    dirty: bool,
    /// The file as last read or written, and its hash and stamp.
    base: Base,
    hash: u64,
    stamp: Option<Stamp>,
    /// Manual mode: a version on disk already reported (not merged, not to report again).
    seen: Option<u64>,
    gone: bool,
    undo: Vec<Vec<Op>>,
    redo: Vec<Vec<Op>>,
    conflicts: Vec<Conflict>,
    notices: Vec<String>,
    /// The last merge, while nothing was edited since: mine before it, and theirs.
    before_merge: Option<(Doc, Doc, u64)>,
    /// Counts every change to [doc], so the window knows when to redraw what.
    version: u64,
    /// Where versions came from, shared with the other OneCoats on the vault (None: not known).
    lineage: Option<Lineage>,
    /// File versions read or written here, newest last (by hash), to merge against.
    known: std::collections::VecDeque<(u64, Base)>,
    /// The file versions the note has taken in since it was last written.
    grew_from: Vec<u64>,
    /// Versions that turned up as conflict copies: they lost to another device's and never were
    /// the file the others had (§7).
    stranded: std::collections::HashSet<u64>,
    /// Versions read from the file (another device's, so not stranded whatever copies show).
    came_in: std::collections::HashSet<u64>,
    /// The pages the last edit, undo or redo changed.
    touched: Vec<usize>,
}

/// Same note: equal manifests (up to rounding), and the same bytes for every entry [b] has.
fn same_note(a: &Doc, b: &Doc) -> bool {
    close(&a.manifest, &b.manifest) && b.entries.iter().all(|e| a.asset(&e.name).is_some_and(|x| x == &e.data))
}

impl Session {
    /// Open the note in [store], in smart mode, with a history in memory.
    pub fn open(store: Box<dyn Store>) -> Result<Session, String> {
        Session::open_with(store, History::memory(), Mode::Smart)
    }

    pub fn open_with(store: Box<dyn Store>, mut history: History, mode: Mode) -> Result<Session, String> {
        let stamp = store.stamp();
        let bytes = store.read().map_err(|e| e.to_string())?;
        let doc = Doc::from_bytes(&bytes)?;
        history.record(&doc, now_ms());
        let hash = fnv(&bytes);
        let base = Base::of(&doc);
        Ok(Session {
            store,
            history,
            mode,
            base: base.clone(),
            doc,
            dirty: false,
            hash,
            stamp,
            seen: None,
            gone: false,
            undo: vec![],
            redo: vec![],
            conflicts: vec![],
            notices: vec![],
            before_merge: None,
            version: 0,
            touched: vec![],
            lineage: None,
            known: [(hash, base)].into(),
            grew_from: vec![hash],
            stranded: Default::default(),
            came_in: [hash].into(),
        })
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Keep the page the last edit changed as "Most Recent Edit" (INTENTIONS 128): [in_view] when
    /// it is among the changed pages, else the first of them. Whether the bookmark changed.
    pub fn mark_edited(&mut self, in_view: usize) -> bool {
        let page = if self.touched.contains(&in_view) { in_view } else { self.touched.first().copied().unwrap_or(in_view) };
        self.set_bookmark(merge::RECENT_BOOKMARKS[1], page)
    }

    /// An edit not tied to a page (the text flow): the page in view is "Most Recent Edit".
    pub fn mark_edited_in_view(&mut self, in_view: usize) -> bool {
        self.set_bookmark(merge::RECENT_BOOKMARKS[1], in_view)
    }

    /// The pages the last [edit], [undo] or [redo] changed (other changes may touch any page).
    pub fn touched(&self) -> &[usize] {
        &self.touched
    }

    /// Edits not written yet.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Switch modes. Unsaved edits stay; back in smart mode, a file that changed meanwhile is
    /// merged at the next check.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        if self.seen.take().is_some() {
            self.stamp = None; // the version reported but not taken is read again
        }
    }

    /// Manual mode: the file changed under unsaved edits here.
    pub fn changed_on_disk(&self) -> bool {
        self.seen.is_some()
    }

    /// The file was not there at the last check.
    pub fn gone(&self) -> bool {
        self.gone
    }

    pub fn conflicts(&self) -> &[Conflict] {
        &self.conflicts
    }

    /// Things the user should hear of since the last call (a change kept over a deletion, …).
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    pub fn store(&self) -> &dyn Store {
        self.store.as_ref()
    }

    pub fn history(&mut self) -> &mut History {
        &mut self.history
    }

    /// The hash of the file as last read or written (to find it again after a rename).
    pub fn file_hash(&self) -> u64 {
        self.hash
    }

    /// Of [paths], the one holding exactly the file as last read or written: where it went, when
    /// it was renamed elsewhere (§8.3).
    pub fn find_moved(&self, paths: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
        let len = self.stamp.map(|s| s.len);
        paths.iter().find(|p| len.is_none_or(|l| std::fs::metadata(p).is_ok_and(|m| m.len() == l)) && std::fs::read(p).is_ok_and(|b| fnv(&b) == self.hash)).cloned()
    }

    /// Point the session at the note's new place (after a rename): what it holds is unchanged.
    pub fn moved(&mut self, store: Box<dyn Store>) {
        if let (Some(from), Some(p)) = (self.store.path().map(std::path::Path::to_path_buf), store.path()) {
            self.history.move_to(&from, p);
        }
        self.stamp = store.stamp();
        self.store = store;
        self.gone = false;
    }

    fn touch(&mut self, ops: &[Op]) {
        if ops.iter().any(Op::is_page_op) {
            self.touched = (0..self.doc.page_count()).collect();
            return;
        }
        self.touched = ops.iter().filter_map(Op::page).collect();
        self.touched.sort_unstable();
        self.touched.dedup();
    }

    /// The page bookmark [label] marks (the last one so named), if any.
    pub fn bookmark(&self, label: &str) -> Option<usize> {
        self.doc.manifest.get("bookmarks")?.as_array()?.iter().rev().find(|b| b.get("label").and_then(Value::as_str) == Some(label))?.get("page")?.as_u64().map(|p| p as usize)
    }

    /// Put the bookmark [label] on [page] (one of that name; others stay), with no undo step:
    /// OneCoat's "Most Recent View" and "Most Recent Edit" (INTENTIONS 128). Whether it changed.
    pub fn set_bookmark(&mut self, label: &str, page: usize) -> bool {
        if self.read_only().is_some() {
            return false;
        }
        let same = |b: &Value| b.get("label").and_then(Value::as_str) == Some(label);
        let marks = self.doc.manifest.get("bookmarks").and_then(Value::as_array).cloned().unwrap_or_default();
        if marks.iter().filter(|b| same(b)).count() == 1 && self.bookmark(label) == Some(page) {
            return false;
        }
        let mut marks: Vec<Value> = marks.into_iter().filter(|b| !same(b)).collect();
        marks.push(serde_json::json!({"page": page, "label": label}));
        if let Some(m) = self.doc.manifest_mut().as_object_mut() {
            m.insert("bookmarks".into(), Value::Array(marks));
        }
        self.changed();
        true
    }

    /// The note's own bookmarks (not OneCoat's two recent ones), in their order: label, page.
    pub fn own_bookmarks(&self) -> Vec<(String, usize)> {
        let Some(marks) = self.doc.manifest.get("bookmarks").and_then(Value::as_array) else { return vec![] };
        marks.iter().filter_map(|b| Some((b.get("label")?.as_str()?.to_string(), b.get("page")?.as_u64()? as usize))).filter(|(l, _)| !merge::RECENT_BOOKMARKS.contains(&l.as_str())).collect()
    }

    /// Take the bookmark [label] away; whether there was one.
    pub fn remove_bookmark(&mut self, label: &str) -> bool {
        if self.read_only().is_some() {
            return false;
        }
        let Some(marks) = self.doc.manifest_mut().get_mut("bookmarks").and_then(Value::as_array_mut) else { return false };
        let n = marks.len();
        marks.retain(|b| b.get("label").and_then(Value::as_str) != Some(label));
        if marks.len() == n {
            return false;
        }
        self.changed();
        true
    }

    /// Why the note cannot be changed here: it is of a newer format than OneCoat knows (§11).
    pub fn read_only(&self) -> Option<String> {
        self.doc.newer_format().then(|| "This note was made by a newer xnotes: OneCoat shows it but does not change it.".to_string())
    }

    /// Why the flow (the note's text) cannot be changed here: it holds elements OneCoat would
    /// lose writing it back (§11). The ink can still be edited.
    pub fn flow_locked(&self) -> Option<String> {
        if let Some(r) = self.read_only() {
            return Some(r);
        }
        let names = crate::flow::foreign(self.doc.asset(crate::flowview::ENTRY)?);
        (!names.is_empty()).then(|| format!("This note's text holds things OneCoat does not know ({}): it is shown but not changed.", names.join(", ")))
    }

    /// Make an edit: [ops] together, undone together.
    pub fn edit(&mut self, ops: Vec<Op>) -> Result<(), String> {
        if let Some(r) = self.read_only() {
            return Err(r);
        }
        apply_all(&mut self.doc, &ops).map_err(|m| m.to_string())?;
        if !ops.is_empty() {
            self.touch(&ops);
            self.undo.push(ops);
            self.redo.clear();
            self.changed();
        }
        Ok(())
    }

    /// Change the flow (the note's rich text) to [new]. With [join], and when the last undo step
    /// is a flow change too, it becomes part of that step: typing on undoes as one.
    pub fn edit_flow(&mut self, new: Option<std::sync::Arc<Vec<u8>>>, join: bool) -> Result<(), String> {
        let old = self.doc.asset(crate::flowview::ENTRY).cloned();
        if old == new {
            return Ok(());
        }
        if let Some(r) = self.flow_locked() {
            return Err(r);
        }
        let op = Op::Flow { old, new: new.clone() };
        apply_all(&mut self.doc, std::slice::from_ref(&op)).map_err(|m| m.to_string())?;
        self.touch(std::slice::from_ref(&op));
        match self.undo.last_mut().map(|s| s.as_mut_slice()) {
            Some([Op::Flow { new: last, .. }]) if join => *last = new,
            _ => self.undo.push(vec![op]),
        }
        self.redo.clear();
        self.changed();
        Ok(())
    }

    /// Like [edit_flow], with [ops] (ink moved with the text, INTENTIONS 122) in the same undo
    /// step. With no [ops] it is [edit_flow].
    pub fn edit_flow_with(&mut self, new: Option<std::sync::Arc<Vec<u8>>>, join: bool, ops: Vec<Op>) -> Result<(), String> {
        if ops.is_empty() {
            return self.edit_flow(new, join);
        }
        let old = self.doc.asset(crate::flowview::ENTRY).cloned();
        if let Some(r) = if old != new { self.flow_locked() } else { self.read_only() } {
            return Err(r);
        }
        let mut step = Vec::with_capacity(ops.len() + 1);
        if old != new {
            step.push(Op::Flow { old, new });
        }
        step.extend(ops);
        apply_all(&mut self.doc, &step).map_err(|m| m.to_string())?;
        self.touch(&step);
        self.undo.push(step);
        self.redo.clear();
        self.changed();
        Ok(())
    }

    fn changed(&mut self) {
        self.dirty = true;
        self.version += 1;
        self.before_merge = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        self.step(true)
    }

    pub fn redo(&mut self) -> bool {
        self.step(false)
    }

    fn step(&mut self, back: bool) -> bool {
        if self.read_only().is_some() {
            return false;
        }
        let Some(ops) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return false };
        let run: Vec<Op> = if back { ops.iter().rev().map(Op::inverse).collect() } else { ops.clone() };
        if apply_all(&mut self.doc, &run).is_err() {
            self.notices.push("That step was changed on another device and cannot be undone any more.".into());
            return false;
        }
        self.touch(&run);
        if back { self.redo.push(ops) } else { self.undo.push(ops) }
        self.changed();
        true
    }

    /// Undo and redo steps follow their pages to where a merge put them (§8.5).
    fn remap(&mut self, map: &[Option<usize>]) {
        let fix = |steps: &mut Vec<Vec<Op>>| {
            steps.retain_mut(|ops| {
                ops.iter_mut().all(|op| match op {
                    Op::Add { page, .. } | Op::Remove { page, .. } | Op::Replace { page, .. } | Op::AddPage { at: page, .. } | Op::RemovePage { at: page, .. } => match map.get(*page).copied().flatten() {
                        Some(p) => {
                            *page = p;
                            true
                        }
                        None => matches!(op, Op::AddPage { .. }),
                    },
                    Op::Asset { .. } | Op::Flow { .. } => true,
                })
            })
        };
        fix(&mut self.undo);
        fix(&mut self.redo);
        for c in &mut self.conflicts {
            match map.get(c.page).copied().flatten() {
                Some(p) => c.page = p,
                None => c.page = usize::MAX,
            }
        }
        self.conflicts.retain(|c| c.page != usize::MAX);
    }

    /// Share where versions came from with the other OneCoats on the vault ([Lineage]).
    pub fn set_lineage(&mut self, lineage: Lineage) {
        self.lineage = Some(lineage);
    }

    /// Which OneCoat of the tribe last wrote the note as it is on disk now, and when (ms since
    /// the epoch; None for a line of an older OneCoat). None when the lineage does not know the
    /// version (written by xnotes) or there is no lineage.
    pub fn last_writer(&self) -> Option<(String, Option<u64>)> {
        self.lineage.as_ref()?.last_writer(self.hash)
    }

    /// Who wrote the note as it is on disk now, for the writer avatar: a OneCoat of the team,
    /// or, when none noted the version down, an xnotes app (INTENTIONS 184). None without a
    /// lineage (no vault).
    pub fn writer(&self) -> Option<crate::tribe::Writer> {
        let l = self.lineage.as_ref()?;
        Some(match l.last_writer(self.hash) {
            Some((device, at)) => crate::tribe::Writer::OneCoat { device, at },
            None => crate::tribe::Writer::Xnotes,
        })
    }

    /// How many file versions are kept to merge against.
    const KNOWN: usize = 200;

    fn remember(&mut self, hash: u64, base: Base) {
        if self.known.back().is_some_and(|(h, _)| *h == hash) {
            return;
        }
        self.known.retain(|(h, _)| *h != hash);
        self.known.push_back((hash, base));
        if self.known.len() > Self::KNOWN {
            // Freeing a big note's manifest takes tens of milliseconds: not on the UI thread.
            if let Some(old) = self.known.pop_front() {
                std::thread::spawn(move || drop(old));
            }
        }
    }

    /// The version to merge the file version [hash] against, as the lineage tells it (§5.4).
    fn ancestor_by_lineage(&self, hash: Option<u64>) -> Option<Base> {
        let (l, h) = (self.lineage.as_ref()?, hash?);
        let a = l.ancestor(h, self.hash, &|x| self.known.iter().any(|(k, _)| *k == x))?;
        self.known.iter().find(|(k, _)| *k == a).map(|(_, b)| b.clone())
    }

    /// Show [doc], the file as it is: nothing here is unsaved after this.
    fn take(&mut self, doc: Doc, hash: u64, stamp: Option<Stamp>) {
        self.base = Base::of(&doc);
        self.remember(hash, self.base.clone());
        self.grew_from = vec![hash];
        self.doc = doc;
        (self.hash, self.stamp) = (hash, stamp);
        self.dirty = false;
        self.seen = None;
        self.conflicts.clear();
        self.before_merge = None;
        self.version += 1;
    }

    /// Look at the file, and catch up with it if it changed (§8.2; in manual mode §3).
    pub fn check(&mut self) -> Outcome {
        let stamp = self.store.stamp();
        if stamp.is_some() && stamp == self.stamp && !self.gone {
            return Outcome::Unchanged;
        }
        let bytes = match self.store.read() {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.gone = true;
                return Outcome::Gone;
            }
            Err(e) => return Outcome::Error(e.to_string()),
        };
        self.gone = false;
        let h = fnv(&bytes);
        if h == self.hash || Some(h) == self.seen {
            self.stamp = stamp;
            return Outcome::Unchanged;
        }
        let theirs = match Doc::from_bytes(&bytes) {
            Ok(d) => d,
            Err(e) => return Outcome::Busy(e),
        };
        if self.mode == Mode::Manual {
            if self.dirty {
                // Not in the history: nothing here is based on it, so it must not become an
                // ancestor if smart sync is turned on and merges it later.
                self.seen = Some(h);
                self.stamp = stamp;
                return Outcome::ChangedOnDisk;
            }
            self.history.record(&theirs, now_ms());
            self.take(theirs, h, stamp);
            return Outcome::Reloaded;
        }
        // A newer format (here or there) is not merged: the merge would lose what OneCoat does not
        // know. Theirs is shown; unsaved edits here go to a copy next to the note (§11).
        if self.read_only().is_some() || theirs.newer_format() {
            if self.dirty {
                let mine = self.doc.clone();
                let saved = self.store.sibling("my version").and_then(|mut c| mine.to_bytes().ok().and_then(|b| c.write(&b).ok().map(|_| c.path().map(|p| p.display().to_string()))));
                self.notices.push(match saved {
                    Some(Some(p)) => format!("The note was changed by a newer xnotes, which OneCoat cannot merge: your version is saved as {p}"),
                    _ => "The note was changed by a newer xnotes, which OneCoat cannot merge: your version is kept in a copy".into(),
                });
            }
            self.history.record(&theirs, now_ms());
            self.take(theirs, h, stamp);
            self.undo.clear();
            self.redo.clear();
            return Outcome::Reloaded;
        }
        // Recorded only after merging: in the history before, theirs would be its own closest
        // ancestor, and everything it changed would look unchanged.
        self.came_in.insert(h);
        self.stranded.remove(&h);
        let out = self.merge_in(&theirs, Some(h));
        self.history.record(&theirs, now_ms());
        (self.hash, self.stamp) = (h, stamp);
        self.base = Base::of(&theirs);
        self.remember(h, self.base.clone());
        if self.dirty {
            self.grew_from.push(h);
        } else {
            self.grew_from = vec![h];
        }
        out
    }

    /// Merge [theirs] into the note (§6), with the ancestor found in the history (§5.3).
    fn merge_in(&mut self, theirs: &Doc, hash: Option<u64>) -> Outcome {
        self.merge_in_as(theirs, hash, false)
    }

    /// [merge_in]; [copy]: theirs is a conflict copy, which deletes nothing (see [Base::seen_by]).
    fn merge_in_as(&mut self, theirs: &Doc, hash: Option<u64>, copy: bool) -> Outcome {
        let anc = match self.ancestor_by_lineage(hash) {
            Some(b) => b,
            None => {
                let mut cands = vec![self.base.clone()];
                for (_, b) in self.history.versions(history::SEARCH) {
                    if !cands.contains(&b) {
                        cands.push(b);
                    }
                }
                // A version that became a conflict copy never was the file the others had: it is
                // no ancestor of theirs (what it has and theirs lacks would look removed, §5.4).
                let kept: Vec<Base> = cands.iter().filter(|c| !self.known.iter().any(|(h, b)| b == *c && self.stranded.contains(h))).cloned().collect();
                if !kept.is_empty() {
                    cands = kept;
                }
                history::choose(&cands, theirs).map_or_else(|| self.base.clone(), |i| cands[i].clone())
            }
        };
        let anc = if copy { anc.seen_by(theirs) } else { anc };
        let r = merge3(&anc, theirs, &self.doc);
        let was_dirty = self.dirty;
        if r.failed {
            // Safety net (§6.7): mine goes to a copy, theirs is shown.
            let mine = self.doc.clone();
            let saved = self.store.sibling("my version").and_then(|mut s| mine.to_bytes().ok().and_then(|b| s.write(&b).ok().map(|_| s.path().map(|p| p.display().to_string()))));
            self.notices.push(match saved {
                Some(Some(p)) => format!("The two versions could not be merged: yours is saved as {p}"),
                _ => "The two versions could not be merged: yours is kept in a copy".into(),
            });
            let (h, st) = (self.hash, self.stamp);
            self.take(theirs.clone(), h, st);
            return Outcome::Reloaded;
        }
        self.remap(&r.page_map);
        self.notices.extend(r.notices);
        if same_note(theirs, &r.doc) {
            self.doc = theirs.clone();
            self.dirty = false;
            self.version += 1;
            self.before_merge = None;
            return if was_dirty || !r.conflicts.is_empty() { Outcome::Merged(0) } else { Outcome::Reloaded };
        }
        let n = r.conflicts.len();
        let mine = std::mem::replace(&mut self.doc, r.doc);
        self.conflicts.extend(r.conflicts);
        self.dirty = true;
        self.version += 1;
        self.before_merge = Some((mine, theirs.clone(), self.version));
        Outcome::Merged(n)
    }

    /// Write the note (smart mode: after catching up with the file, §8.1; manual mode: nothing
    /// is written on its own, so this only checks).
    pub fn save(&mut self) -> Outcome {
        match self.begin_save() {
            Ok(job) => self.finish_save(job.run()),
            Err(outcome) => outcome,
        }
    }

    /// Start a save that runs on another thread ([SaveJob::run]), so a big note does not hold up
    /// the window (INTENTIONS 176). Catching up with the file happens here, first. Err: there is
    /// nothing to write, with what the check found (manual mode only checks).
    pub fn begin_save(&mut self) -> Result<SaveJob, Outcome> {
        if self.mode == Mode::Manual {
            return Err(self.check());
        }
        for _ in 0..3 {
            let checked = self.check();
            match checked {
                Outcome::Busy(_) | Outcome::Error(_) | Outcome::Gone | Outcome::ChangedOnDisk => return Err(checked),
                _ => {}
            }
            if !self.dirty {
                return Err(checked);
            }
            // Changed again since it was read: catch up once more.
            if self.store.stamp() != self.stamp {
                continue;
            }
            return self.job(checked).map_err(Outcome::Error);
        }
        Err(Outcome::Busy("the file keeps changing".into()))
    }

    /// Finish a save [begin_save] started. If the file or the version it was merged against
    /// changed meanwhile (written elsewhere, merged, reloaded), nothing is written: that would
    /// overwrite theirs. The edits then stay unsaved, and the next save catches up first. Edits
    /// made while it ran stay unsaved too.
    pub fn finish_save(&mut self, done: SaveDone) -> Outcome {
        if self.hash != done.hash || self.store.stamp() != done.stamp {
            return Outcome::Unchanged;
        }
        let checked = done.checked.clone();
        match self.put(done) {
            Err(e) => Outcome::Error(e),
            Ok(()) if matches!(checked, Outcome::Merged(_)) => checked,
            Ok(()) => Outcome::Saved,
        }
    }

    /// Write the note over whatever the file holds now (manual saving; saving a note again that
    /// was deleted elsewhere). A version this session never showed goes into the history first.
    pub fn force_save(&mut self) -> Outcome {
        if let Ok(bytes) = self.store.read() {
            if fnv(&bytes) != self.hash {
                if let Ok(d) = Doc::from_bytes(&bytes) {
                    self.history.record(&d, now_ms());
                }
                let _ = self.history.stash(&bytes, "overwritten", now_ms());
            }
        }
        match self.write() {
            Ok(()) => Outcome::Saved,
            Err(e) => Outcome::Error(e),
        }
    }

    fn write(&mut self) -> Result<(), String> {
        let job = self.job(Outcome::Saved)?;
        self.put(job.run())
    }

    /// The note as it is now, to be written.
    fn job(&self, checked: Outcome) -> Result<SaveJob, String> {
        if let Some(r) = self.read_only() {
            return Err(r);
        }
        Ok(SaveJob { snapshot: self.doc.snapshot()?, stager: self.store.stager(), hash: self.hash, stamp: self.stamp, version: self.version, checked })
    }

    /// Put what [SaveJob::run] wrote aside in place.
    fn put(&mut self, done: SaveDone) -> Result<(), String> {
        let w = done.result?;
        self.store.commit(w.staged).map_err(|e| format!("cannot save: {e}"))?;
        self.hash = w.hash;
        self.stamp = self.store.stamp();
        self.base = w.base;
        let from = std::mem::replace(&mut self.grew_from, vec![self.hash]);
        if let Some(l) = self.lineage.as_mut() {
            l.record(self.hash, &from, now_ms());
        }
        self.remember(self.hash, self.base.clone());
        self.history.record_base(self.base.clone(), now_ms());
        self.dirty = self.version != done.version;
        self.seen = None;
        self.gone = false;
        Ok(())
    }

    /// Throw the edits here away and show the file (manual mode's "Reload").
    pub fn reload(&mut self) -> Outcome {
        let stamp = self.store.stamp();
        match self.store.read() {
            Ok(bytes) => match Doc::from_bytes(&bytes) {
                Ok(d) => {
                    self.take(d, fnv(&bytes), stamp);
                    self.undo.clear();
                    self.redo.clear();
                    Outcome::Reloaded
                }
                Err(e) => Outcome::Busy(e),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Outcome::Gone,
            Err(e) => Outcome::Error(e.to_string()),
        }
    }

    /// Settle conflict [i]: keep mine, theirs, or both (§8.4). Removing a version is an edit, so
    /// it can be undone.
    pub fn settle(&mut self, i: usize, choice: Choice) -> Result<(), String> {
        if i >= self.conflicts.len() {
            return Err("no such conflict".into());
        }
        let c = self.conflicts.remove(i);
        let gone = match choice {
            Choice::Both => return Ok(()),
            Choice::Mine => c.theirs,
            Choice::Theirs => c.mine,
        };
        let items = self.doc.items(c.page);
        // The version to remove, as it is on the page (the user may have touched the other).
        let Some(at) = locate(items, items.len(), &gone) else { return Ok(()) };
        self.edit(vec![Op::Remove { page: c.page, at, item: gone }])
    }

    /// Whether the last merge can still be taken back ([undo_merge]).
    pub fn can_undo_merge(&self) -> bool {
        self.before_merge.as_ref().is_some_and(|(_, _, v)| *v == self.version)
    }

    /// Take the last merge back: theirs goes to a copy of the note, and the note is mine again
    /// (§8.4). Only while nothing was edited since the merge.
    pub fn undo_merge(&mut self) -> Outcome {
        if !self.can_undo_merge() {
            return Outcome::Error("there is no merge to take back".into());
        }
        let (mine, theirs, _) = self.before_merge.take().unwrap();
        let Some(mut copy) = self.store.sibling("other device") else { return Outcome::Error("cannot make a copy here".into()) };
        if let Err(e) = theirs.to_bytes().and_then(|b| copy.write(&b).map_err(|e| e.to_string())) {
            return Outcome::Error(format!("cannot write the copy: {e}"));
        }
        self.doc = mine;
        self.conflicts.clear();
        self.dirty = true;
        self.version += 1;
        match self.write() {
            Ok(()) => Outcome::Saved,
            Err(e) => Outcome::Error(e),
        }
    }

    /// Merge another version of this note in ([bytes]: a conflict copy, §7), as if the file had
    /// changed to it. The note is saved at the next [save].
    pub fn merge_version(&mut self, bytes: &[u8]) -> Outcome {
        self.merge_version_as(bytes, false)
    }

    fn merge_version_as(&mut self, bytes: &[u8], copy: bool) -> Outcome {
        let theirs = match Doc::from_bytes(bytes) {
            Ok(d) => d,
            Err(e) => return Outcome::Busy(e),
        };
        let h = fnv(bytes);
        let out = self.merge_in_as(&theirs, Some(h), copy);
        self.remember(h, Base::of(&theirs));
        self.grew_from.push(h);
        // Unsaved exactly when the note now differs from the file (which did not change).
        self.dirty = !(close(&self.base.manifest, &self.doc.manifest) && self.doc.entries.iter().all(|e| self.base.entries.get(&e.name) == Some(&fnv(&e.data)) || !self.doc.manifest.to_string().contains(&e.name)));
        out
    }

    /// Merge one conflict copy in (§7), from its bytes, and keep it in the history. Edits not yet
    /// saved stay unsaved.
    pub fn merge_copy(&mut self, bytes: &[u8]) -> Outcome {
        let was_dirty = self.dirty;
        let h = fnv(bytes);
        let mut run = vec![h];
        if let Some(l) = &self.lineage {
            run.extend(l.local_run(h));
        }
        // The very same bytes may also have come in as the file (two devices merged alike).
        self.stranded.extend(run.into_iter().filter(|v| !self.came_in.contains(v)));
        let out = self.merge_version_as(bytes, true);
        self.dirty |= was_dirty;
        self.history.stash(bytes, "conflict-copy", now_ms());
        out
    }

    /// Merge the conflict copies next to the note's file in (§7), each then moved into the
    /// history. Returns the names merged.
    pub fn merge_copies(&mut self) -> Vec<String> {
        if self.read_only().is_some() {
            return vec![];
        }
        let Some(path) = self.store.path().map(std::path::Path::to_path_buf) else { return vec![] };
        let mut merged = vec![];
        for copy in copies::copies_of(&path) {
            let Ok(bytes) = std::fs::read(&copy) else { continue };
            if Doc::from_bytes(&bytes).is_err() {
                continue; // not a note (yet): left alone
            }
            self.merge_copy(&bytes);
            if self.history.dir().is_some() {
                let _ = std::fs::remove_file(&copy);
            }
            merged.push(copy.file_name().unwrap_or_default().to_string_lossy().into_owned());
        }
        merged
    }
}
