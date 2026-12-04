// SPDX-License-Identifier: GPL-3.0-or-later
//! Keeping an open note and its file in step: the editor's only way to load and save. Kept apart
//! on purpose, so a later sync design can replace what is in here without touching the editor
//! (see README.md next to this file for the contract).
//!
//! The rule today: edits are written shortly after they are made. Whenever the file turns out to
//! have changed underneath (another app, another device through the cloud folder), the edits not
//! yet written are replayed on top of the new file ([Merger], [rebase::Rebase]). Where both sides
//! changed the same item, nothing is written until the user picks a side ([Session::resolve]) or
//! keeps both ([Session::keep_both]).

pub mod rebase;
pub mod store;

pub use store::{FileStore, MemoryStore, Stamp, Store};

use crate::doc::Doc;
use crate::ops::{apply_all, locate, Op};
use serde_json::Value;

/// Two sides' edits to one item that cannot both be kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    /// The page, as it was numbered when the edit was made.
    pub page: usize,
    /// The item as it was before either side changed it (None: added here).
    pub base: Option<Value>,
    /// The item as edited here (None: deleted here).
    pub mine: Option<Value>,
    /// The item as the file has it now (None: deleted there, or its page is gone), and where.
    pub theirs: Option<Value>,
    pub theirs_at: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Mine,
    Theirs,
}

/// A merge: the new file with the edits that could be replayed, as replayed, and the rest.
pub struct Merged {
    pub doc: Doc,
    pub applied: Vec<Op>,
    pub conflicts: Vec<Conflict>,
}

/// How unsaved edits are carried over onto a file that changed: [base] is the file they were made
/// on, [theirs] the file now, [mine] the edits in order.
pub trait Merger: Send {
    fn merge(&self, base: &Doc, theirs: &Doc, mine: &[Op]) -> Merged;
}

/// What a check or a save did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The file is as last read or written.
    Unchanged,
    /// The edits were written.
    Saved,
    /// The file changed and there was nothing unsaved here: the note now shows the file.
    Reloaded,
    /// The file changed, and the unsaved edits were replayed on it (and written, by a save).
    Rebased,
    /// The file changed, and this many edits clash with it: nothing is written until resolved.
    Conflicts(usize),
    /// The file cannot be read as a note right now (most likely still arriving): try again soon.
    Busy(String),
    Error(String),
}

struct Question {
    /// The file as it is now, and its identity.
    theirs_hash: u64,
    theirs_stamp: Option<Stamp>,
    /// Everything as edited here, for keeping both.
    mine: Doc,
    merged: Doc,
    applied: Vec<Op>,
    conflicts: Vec<Conflict>,
}

pub struct Session {
    store: Box<dyn Store>,
    merger: Box<dyn Merger>,
    /// The note as shown and edited: the file as last read or written, plus [pending].
    doc: Doc,
    /// Edits not in the file yet, in order.
    pending: Vec<Op>,
    hash: u64,
    stamp: Option<Stamp>,
    undo: Vec<Vec<Op>>,
    redo: Vec<Vec<Op>>,
    question: Option<Question>,
    /// Counts every change to [doc], so the window knows when to redraw what.
    version: u64,
    /// The pages the last edit, undo or redo changed.
    touched: Vec<usize>,
}

fn hash(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

impl Session {
    /// Open the note in [store], syncing by replaying edits ([rebase::Rebase]).
    pub fn open(store: Box<dyn Store>) -> Result<Session, String> {
        Session::with_merger(store, Box::new(rebase::Rebase))
    }

    pub fn with_merger(store: Box<dyn Store>, merger: Box<dyn Merger>) -> Result<Session, String> {
        let stamp = store.stamp();
        let bytes = store.read().map_err(|e| e.to_string())?;
        let doc = Doc::from_bytes(&bytes)?;
        Ok(Session { store, merger, doc, pending: vec![], hash: hash(&bytes), stamp, undo: vec![], redo: vec![], question: None, version: 0, touched: vec![] })
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// The pages the last [edit], [undo] or [redo] changed (other changes may touch any page).
    pub fn touched(&self) -> &[usize] {
        &self.touched
    }

    fn touch(&mut self, ops: &[Op]) {
        self.touched = ops.iter().filter_map(Op::page).collect();
        self.touched.sort_unstable();
        self.touched.dedup();
    }

    /// Edits not written yet.
    pub fn dirty(&self) -> bool {
        !self.pending.is_empty() || self.question.is_some()
    }

    pub fn conflicts(&self) -> &[Conflict] {
        self.question.as_ref().map_or(&[], |q| &q.conflicts)
    }

    pub fn store(&self) -> &dyn Store {
        self.store.as_ref()
    }

    /// Point the session at the note's new place (after a rename): what it holds is unchanged.
    pub fn moved(&mut self, store: Box<dyn Store>) {
        self.stamp = store.stamp();
        self.store = store;
    }

    /// Make an edit: [ops] together, undone together. Refused while a conflict is open.
    pub fn edit(&mut self, ops: Vec<Op>) -> Result<(), String> {
        if self.question.is_some() {
            return Err("resolve the conflict with the other device's version first".into());
        }
        apply_all(&mut self.doc, &ops).map_err(|m| m.to_string())?;
        if !ops.is_empty() {
            self.touch(&ops);
            self.pending.extend(ops.iter().cloned());
            self.undo.push(ops);
            self.redo.clear();
            self.version += 1;
        }
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        self.question.is_none() && !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        self.question.is_none() && !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        self.step(true)
    }

    pub fn redo(&mut self) -> bool {
        self.step(false)
    }

    fn step(&mut self, back: bool) -> bool {
        if self.question.is_some() {
            return false;
        }
        let Some(ops) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return false };
        let run: Vec<Op> = if back { ops.iter().rev().map(Op::inverse).collect() } else { ops.clone() };
        if apply_all(&mut self.doc, &run).is_err() {
            return false; // the file changed under it since: this step cannot be undone any more
        }
        self.touch(&run);
        self.pending.extend(run);
        if back { self.redo.push(ops) } else { self.undo.push(ops) }
        self.version += 1;
        true
    }

    /// The file as the unsaved edits found it: the note with them taken back out.
    fn base(&self) -> Doc {
        let mut b = self.doc.clone();
        for op in self.pending.iter().rev() {
            let _ = op.inverse().apply(&mut b);
        }
        b
    }

    /// Look at the file: reload it if it changed and nothing is unsaved here, replay the unsaved
    /// edits on it if it changed and there are some, or open a conflict.
    pub fn check(&mut self) -> Outcome {
        let stamp = self.store.stamp();
        let known = self.question.as_ref().map_or(self.stamp, |q| q.theirs_stamp);
        if stamp.is_some() && stamp == known {
            return Outcome::Unchanged;
        }
        let bytes = match self.store.read() {
            Ok(b) => b,
            Err(e) => return Outcome::Error(e.to_string()),
        };
        let h = hash(&bytes);
        if h == self.question.as_ref().map_or(self.hash, |q| q.theirs_hash) {
            match &mut self.question {
                Some(q) => q.theirs_stamp = stamp,
                None => self.stamp = stamp,
            }
            return Outcome::Unchanged;
        }
        let theirs = match Doc::from_bytes(&bytes) {
            Ok(d) => d,
            Err(e) => return Outcome::Busy(e),
        };
        // An open question is asked again against the newest file.
        let (base, pending) = match self.question.take() {
            Some(q) => {
                let mut b = q.mine.clone();
                for op in self.pending.iter().rev() {
                    let _ = op.inverse().apply(&mut b);
                }
                self.doc = q.mine;
                (b, self.pending.clone())
            }
            None => (self.base(), self.pending.clone()),
        };
        self.version += 1;
        if pending.is_empty() {
            self.doc = theirs;
            (self.hash, self.stamp) = (h, stamp);
            return Outcome::Reloaded;
        }
        let m = self.merger.merge(&base, &theirs, &pending);
        if m.conflicts.is_empty() {
            self.doc = m.doc;
            self.pending = m.applied;
            (self.hash, self.stamp) = (h, stamp);
            self.undo.clear();
            self.redo.clear();
            Outcome::Rebased
        } else {
            let n = m.conflicts.len();
            let mine = std::mem::replace(&mut self.doc, m.doc.clone());
            self.question = Some(Question { theirs_hash: h, theirs_stamp: stamp, mine, merged: m.doc, applied: m.applied, conflicts: m.conflicts });
            Outcome::Conflicts(n)
        }
    }

    /// Write the unsaved edits, after checking (and catching up with) the file.
    pub fn save(&mut self) -> Outcome {
        if let Some(q) = &self.question {
            return Outcome::Conflicts(q.conflicts.len());
        }
        let checked = self.check();
        match checked {
            Outcome::Unchanged | Outcome::Rebased => {}
            Outcome::Reloaded => return Outcome::Reloaded,
            other => return other,
        }
        if self.pending.is_empty() {
            return checked;
        }
        match self.write() {
            Err(e) => Outcome::Error(e),
            Ok(()) if checked == Outcome::Rebased => Outcome::Rebased,
            Ok(()) => Outcome::Saved,
        }
    }

    fn write(&mut self) -> Result<(), String> {
        let bytes = self.doc.to_bytes()?;
        self.store.write(&bytes).map_err(|e| format!("cannot save: {e}"))?;
        self.hash = hash(&bytes);
        self.stamp = self.store.stamp();
        self.pending.clear();
        Ok(())
    }

    /// Answer the open conflicts, one [Choice] each in order (missing ones: theirs), and save.
    pub fn resolve(&mut self, choices: &[Choice]) -> Outcome {
        let Some(q) = self.question.take() else { return self.save() };
        let mut doc = q.merged;
        let mut ops = q.applied;
        for (i, c) in q.conflicts.iter().enumerate() {
            if choices.get(i) != Some(&Choice::Mine) {
                continue;
            }
            let last = doc.page_count().saturating_sub(1);
            let op = match (&c.mine, &c.theirs) {
                (Some(m), Some(t)) => locate(doc.items(c.page), c.theirs_at, t).map(|at| Op::Replace { page: c.page, at, old: t.clone(), new: m.clone() }),
                (None, Some(t)) => locate(doc.items(c.page), c.theirs_at, t).map(|at| Op::Remove { page: c.page, at, item: t.clone() }),
                (Some(m), None) if doc.page_count() > 0 => {
                    let page = c.page.min(last);
                    Some(Op::Add { page, at: doc.items(page).len(), item: m.clone() })
                }
                _ => None,
            };
            if let Some(op) = op {
                if op.apply(&mut doc).is_ok() {
                    ops.push(op);
                }
            }
        }
        self.doc = doc;
        self.pending = ops;
        (self.hash, self.stamp) = (q.theirs_hash, q.theirs_stamp);
        self.undo.clear();
        self.redo.clear();
        self.version += 1;
        if self.pending.is_empty() {
            return Outcome::Saved;
        }
        match self.save() {
            Outcome::Rebased => Outcome::Saved,
            other => other,
        }
    }

    /// Settle the open conflicts by keeping both versions: everything as edited here goes to
    /// [copy] (a new file), and this note becomes the other device's version.
    pub fn keep_both(&mut self, copy: &mut dyn Store) -> Outcome {
        let Some(q) = self.question.take() else { return Outcome::Unchanged };
        let written = q.mine.to_bytes().and_then(|b| copy.write(&b).map_err(|e| e.to_string()));
        if let Err(e) = written {
            self.question = Some(q);
            return Outcome::Error(format!("cannot write the copy: {e}"));
        }
        // The other side's file, as it is.
        let theirs = self.store.read().ok().and_then(|b| Doc::from_bytes(&b).ok().map(|d| (hash(&b), d)));
        match theirs {
            Some((h, d)) => {
                self.doc = d;
                self.hash = h;
                self.stamp = self.store.stamp();
            }
            None => {
                // Gone again meanwhile: what was merged is the best there is of theirs.
                self.doc = q.merged;
                for op in q.applied.iter().rev() {
                    let _ = op.inverse().apply(&mut self.doc);
                }
                (self.hash, self.stamp) = (q.theirs_hash, q.theirs_stamp);
            }
        }
        self.pending.clear();
        self.undo.clear();
        self.redo.clear();
        self.version += 1;
        Outcome::Reloaded
    }
}
