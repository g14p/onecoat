// SPDX-License-Identifier: GPL-3.0-or-later
//! How the notes list shows a folder's notes (INTENTIONS 66): in the order they were dragged
//! into, and as subnotes of other notes (folded away under them, as in OneNote). Both can be
//! switched off in the settings; then notes are listed as they were made, all on one level.
//!
//! What was dragged and indented is kept in `.onecoat/note-display-order.json` at the vault's top.
//! It holds nothing of the notes' content and is not part of the .xnote format: only how
//! OneCoat lists the notes. The xnotes app does not read it (a hidden folder), and without it
//! every note is still there, in the order made.
//!
//! A note is named there by its file name and its manifest's `created` time. The time tells a
//! note apart from a later one that took the same name (after the first was deleted or renamed),
//! and finds a note renamed elsewhere. A note that is gone keeps its entry for a while
//! ([KEEP_GONE_MS]), so an undone delete brings it back to its place.

use crate::library::NoteRef;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The folder at the vault's top that holds OneCoat's own files.
pub const DIR_NAME: &str = ".onecoat";
pub const FILE_NAME: &str = "note-display-order.json";
/// Subnotes go two levels deep, as in OneNote (a note, its subnote, and that one's subnote).
pub const MAX_LEVEL: u8 = 2;
/// How long the entry of a note that is gone is kept: 30 days.
pub const KEEP_GONE_MS: i64 = 30 * 24 * 3600 * 1000;

/// One note's place in its folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The file name (`Title.xnote`).
    pub file: String,
    /// The manifest's `created` (ms), when the note has one.
    pub created: Option<i64>,
    /// 0: a note, 1: a subnote, 2: a subnote's subnote.
    pub level: u8,
    /// Its subnotes are folded away.
    pub collapsed: bool,
    /// When it was last seen missing (ms); None while the note is there.
    pub gone: Option<i64>,
}

/// Which of the two can be switched off in the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Features {
    /// Notes in the order dragged into (else: as made).
    pub order: bool,
    /// Subnotes (else: every note on one level).
    pub subnotes: bool,
}

impl Features {
    pub const ALL: Features = Features { order: true, subnotes: true };
}

/// How a folder's notes are listed: chosen with the sort button above the list (INTENTIONS 88).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// As dragged and indented (subnotes too).
    Custom,
    /// By name, whatever the case; on one level.
    Name,
    /// As made, oldest first; on one level.
    Created,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Name, Sort::Created, Sort::Custom];

    fn word(self) -> &'static str {
        match self {
            Sort::Custom => "custom",
            Sort::Name => "name",
            Sort::Created => "created",
        }
    }

    fn of_word(w: &str) -> Option<Sort> {
        Sort::ALL.into_iter().find(|s| s.word() == w)
    }
}

/// A row of the notes list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// The note: an index into the folder's notes.
    pub note: usize,
    pub level: u8,
    /// It has subnotes.
    pub parent: bool,
    /// Its subnotes are folded away.
    pub collapsed: bool,
    /// Folded away under a note above it.
    pub hidden: bool,
}

/// Every folder's order; folders are named by their path in the vault ("" is the vault itself).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayOrder {
    folders: BTreeMap<String, Vec<Entry>>,
    /// The order of the folders in each folder (by name; "" is the vault's top), once one was
    /// dragged (INTENTIONS 84). Folders not in it come after, as the vault lists them.
    folder_order: BTreeMap<String, Vec<String>>,
    /// Each folder's sort, once one was picked (INTENTIONS 88).
    sorts: BTreeMap<String, Sort>,
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The subnotes of row [at]: the rows after it with a deeper level, up to the next that is not.
pub fn subtree(shown: &[Shown], at: usize) -> std::ops::Range<usize> {
    let Some(top) = shown.get(at) else { return at..at };
    let end = shown[at + 1..].iter().position(|s| s.level <= top.level).map_or(shown.len(), |k| at + 1 + k);
    at + 1..end
}

/// Levels as they may be: the first row on top, none deeper than one under the row above it,
/// none deeper than [MAX_LEVEL].
fn tidy_levels(levels: &mut [u8]) {
    let mut prev: Option<u8> = None;
    for l in levels.iter_mut() {
        let most = prev.map_or(0, |p| (p + 1).min(MAX_LEVEL));
        *l = (*l).min(most);
        prev = Some(*l);
    }
}

impl DisplayOrder {
    /// `.onecoat/note-display-order.json` in the vault [root].
    pub fn file(root: &Path) -> PathBuf {
        root.join(DIR_NAME).join(FILE_NAME)
    }

    /// [folder]'s name here: its path in the vault [root], with '/' ("" for the vault itself).
    pub fn key(root: &Path, folder: &Path) -> String {
        folder.strip_prefix(root).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")).unwrap_or_else(|_| folder.to_string_lossy().into_owned())
    }

    pub fn from_json(v: &Value) -> DisplayOrder {
        let mut folders = BTreeMap::new();
        let folder_order = v
            .get("folder_order")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter_map(|(k, a)| {
                        let names: Vec<String> = a.as_array()?.iter().filter_map(|n| n.as_str().filter(|n| !n.is_empty() && !n.contains('/')).map(str::to_string)).collect();
                        (!names.is_empty()).then(|| (k.clone(), names))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let sorts = v
            .get("sort")
            .and_then(Value::as_object)
            .map(|m| m.iter().filter_map(|(k, w)| Some((k.clone(), Sort::of_word(w.as_str()?)?))).collect())
            .unwrap_or_default();
        let Some(m) = v.get("folders").and_then(Value::as_object) else { return DisplayOrder { folders, folder_order, sorts } };
        for (k, list) in m {
            let entries: Vec<Entry> = list
                .get("notes")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|e| {
                            Some(Entry {
                                file: e.get("file")?.as_str().filter(|f| !f.is_empty() && !f.contains('/'))?.to_string(),
                                created: e.get("created").and_then(Value::as_i64),
                                level: e.get("level").and_then(Value::as_u64).unwrap_or(0).min(MAX_LEVEL as u64) as u8,
                                collapsed: e.get("collapsed").and_then(Value::as_bool).unwrap_or(false),
                                gone: e.get("gone").and_then(Value::as_i64),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !entries.is_empty() {
                folders.insert(k.clone(), entries);
            }
        }
        DisplayOrder { folders, folder_order, sorts }
    }

    pub fn to_json(&self) -> Value {
        let folders: serde_json::Map<String, Value> = self
            .folders
            .iter()
            .map(|(k, entries)| {
                let notes: Vec<Value> = entries
                    .iter()
                    .map(|e| {
                        let mut o = json!({ "file": e.file, "level": e.level });
                        if let Some(c) = e.created {
                            o["created"] = json!(c);
                        }
                        if e.collapsed {
                            o["collapsed"] = json!(true);
                        }
                        if let Some(g) = e.gone {
                            o["gone"] = json!(g);
                        }
                        o
                    })
                    .collect();
                (k.clone(), json!({ "notes": notes }))
            })
            .collect();
        let mut v = json!({
            "about": "How OneCoat lists the notes of each folder: the order they were dragged into, and which are subnotes; and the order folders were dragged into. Nothing of the notes themselves; safe to delete.",
            "version": 1,
            "folders": folders,
        });
        if !self.folder_order.is_empty() {
            v["folder_order"] = json!(self.folder_order);
        }
        if !self.sorts.is_empty() {
            let m: serde_json::Map<String, Value> = self.sorts.iter().map(|(k, s)| (k.clone(), json!(s.word()))).collect();
            v["sort"] = Value::Object(m);
        }
        v
    }

    /// The vault [root]'s order; an empty one when there is none or it cannot be read.
    pub fn load(root: &Path) -> DisplayOrder {
        let text = std::fs::read_to_string(DisplayOrder::file(root)).unwrap_or_default();
        DisplayOrder::from_json(&serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    /// Written whole (a temporary file, then renamed over the old one).
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let file = DisplayOrder::file(root);
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let tmp = file.with_file_name(format!(".{FILE_NAME}.~onecoat"));
        std::fs::write(&tmp, serde_json::to_string_pretty(&self.to_json()).unwrap_or_default()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &file).map_err(|e| e.to_string())
    }

    /// Written over what another device of a synced vault may have saved since [base] was
    /// loaded (INTENTIONS 165): a folder changed here goes as here; one left alone here takes
    /// what the file now has. Returns what was written, the base for the next save.
    pub fn save_over(&self, base: &DisplayOrder, root: &Path) -> Result<DisplayOrder, String> {
        let disk = DisplayOrder::load(root);
        let out = DisplayOrder {
            folders: merge_keys(&base.folders, &self.folders, &disk.folders),
            folder_order: merge_keys(&base.folder_order, &self.folder_order, &disk.folder_order),
            sorts: merge_keys(&base.sorts, &self.sorts, &disk.sorts),
        };
        out.save(root)?;
        Ok(out)
    }

    pub fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.folder_order.is_empty() && self.sorts.is_empty()
    }

    /// How folder [key]'s notes are listed: the sort picked for it, else as dragged; with
    /// dragging switched off ([Features::order]) as made instead of as dragged.
    pub fn sort_of(&self, key: &str, f: Features) -> Sort {
        match self.sorts.get(key).copied() {
            Some(Sort::Custom) | None if !f.order => Sort::Created,
            Some(s) => s,
            None => Sort::Custom,
        }
    }

    pub fn set_sort(&mut self, key: &str, sort: Sort) {
        self.sorts.insert(key.to_string(), sort);
    }

    /// Before a drag or an indent in a folder sorted by name or time: its custom order becomes
    /// the one shown, on one level, and the folder is sorted as dragged from then on.
    fn make_custom(&mut self, key: &str, notes: &[NoteRef], now: i64) {
        let f = Features::ALL;
        if self.sort_of(key, f) == Sort::Custom {
            return;
        }
        let rows: Vec<(usize, u8, bool)> = self.arrange(key, notes, f).iter().map(|s| (s.note, 0, false)).collect();
        self.store(key, notes, &rows, now);
        self.sorts.insert(key.to_string(), Sort::Custom);
    }

    /// The order to show the folders [names] (as the vault lists them) of the folder [parent]
    /// (its key, see [DisplayOrder::key]) in: indices into [names]. Dragged ones as dragged, the
    /// rest after them.
    pub fn arrange_folders(&self, parent: &str, names: &[String]) -> Vec<usize> {
        let mut out: Vec<usize> = vec![];
        if let Some(order) = self.folder_order.get(parent) {
            out.extend(order.iter().filter_map(|n| names.iter().position(|m| m == n)));
        }
        let rest: Vec<usize> = (0..names.len()).filter(|i| !out.contains(i)).collect();
        out.extend(rest);
        out
    }

    /// The folder shown at [from] among [parent]'s folders dropped before the one shown at [to]
    /// ([to] = their count: at the end). False when nothing moves. A folder is never put into
    /// another one: only the order changes (INTENTIONS 84).
    pub fn drag_folder(&mut self, parent: &str, names: &[String], from: usize, to: usize) -> bool {
        let mut shown: Vec<String> = self.arrange_folders(parent, names).into_iter().map(|i| names[i].clone()).collect();
        if from >= shown.len() || to > shown.len() || to == from || to == from + 1 {
            return false;
        }
        let f = shown.remove(from);
        shown.insert(if to > from { to - 1 } else { to }, f);
        self.folder_order.insert(parent.to_string(), shown);
        true
    }

    /// A subfolder of the top folder [parent] moved to the vault's top as [name]: shown right
    /// after [parent]. [top] are the top folders before the move, as the vault lists them.
    pub fn folder_moved_up(&mut self, top: &[String], parent: &str, name: &str) {
        let mut shown: Vec<String> = self.arrange_folders("", top).into_iter().map(|i| top[i].clone()).collect();
        shown.retain(|n| n != name);
        let at = shown.iter().position(|n| n == parent).map_or(shown.len(), |i| i + 1);
        shown.insert(at, name.to_string());
        self.folder_order.insert(String::new(), shown);
    }

    /// Which entry of folder [key] each note is (None: the order has none for it). A note is its
    /// entry when the file name is the same and so is the `created` time (where both have one);
    /// a note no entry names that way is one renamed, when an entry left over has its time.
    fn matches(&self, key: &str, notes: &[NoteRef]) -> Vec<Option<usize>> {
        let Some(entries) = self.folders.get(key) else { return vec![None; notes.len()] };
        let mut used = vec![false; entries.len()];
        let mut out = vec![None; notes.len()];
        for (i, n) in notes.iter().enumerate() {
            let name = file_name(&n.path);
            let hit = entries.iter().enumerate().position(|(j, e)| !used[j] && e.file == name && (e.created.is_none() || n.born.is_none() || e.created == n.born));
            if let Some(j) = hit {
                used[j] = true;
                out[i] = Some(j);
            }
        }
        for (i, n) in notes.iter().enumerate() {
            if out[i].is_some() || n.born.is_none() {
                continue;
            }
            let hit = entries.iter().enumerate().position(|(j, e)| !used[j] && e.created.is_some() && e.created == n.born);
            if let Some(j) = hit {
                used[j] = true;
                out[i] = Some(j);
            }
        }
        out
    }

    /// The rows of the notes list for the notes [notes] (as made, oldest first) of folder [key].
    pub fn arrange(&self, key: &str, notes: &[NoteRef], f: Features) -> Vec<Shown> {
        let sort = self.sort_of(key, f);
        // By name, or by time when picked, on one level; with dragging switched off notes are
        // as made with their subnotes, as before there was a sort button.
        self.arrange_as(key, notes, f, sort, f.order && sort != Sort::Custom)
    }

    fn arrange_as(&self, key: &str, notes: &[NoteRef], f: Features, sort: Sort, flat: bool) -> Vec<Shown> {
        let m = self.matches(key, notes);
        let entries = self.folders.get(key);
        let entry = |i: usize| m[i].and_then(|j| entries.and_then(|e| e.get(j)));
        // The order: the entries' (the notes they are), then notes they do not name, as made.
        let mut order: Vec<usize> = Vec::with_capacity(notes.len());
        if sort == Sort::Name {
            order.extend(0..notes.len());
            order.sort_by(|&a, &b| notes[a].title.to_lowercase().cmp(&notes[b].title.to_lowercase()).then(a.cmp(&b)));
        } else if sort == Sort::Custom {
            let mut by_entry: Vec<(usize, usize)> = m.iter().enumerate().filter_map(|(i, j)| j.map(|j| (j, i))).collect();
            by_entry.sort();
            order.extend(by_entry.into_iter().map(|(_, i)| i));
            order.extend((0..notes.len()).filter(|i| m[*i].is_none()));
        } else {
            order.extend(0..notes.len());
        }
        let custom = !flat;
        let mut levels: Vec<u8> = order.iter().map(|&i| if f.subnotes && custom { entry(i).map_or(0, |e| e.level) } else { 0 }).collect();
        tidy_levels(&mut levels);
        let mut shown: Vec<Shown> = order.iter().zip(&levels).map(|(&i, &level)| Shown { note: i, level, parent: false, collapsed: f.subnotes && custom && entry(i).is_some_and(|e| e.collapsed), hidden: false }).collect();
        for k in 0..shown.len() {
            shown[k].parent = shown.get(k + 1).is_some_and(|n| n.level > shown[k].level);
            if !shown[k].parent {
                shown[k].collapsed = false;
            }
        }
        // Rows under a folded note are hidden.
        let mut fold: Option<u8> = None;
        for s in &mut shown {
            if let Some(l) = fold {
                if s.level > l {
                    s.hidden = true;
                    continue;
                }
                fold = None;
            }
            if s.collapsed {
                fold = Some(s.level);
            }
        }
        shown
    }

    /// Keep folder [key] as [rows] has it (every note: which, level, folded), noting notes
    /// gone since at [now] (each stays after the note it followed) and forgetting those gone
    /// long ago.
    fn store(&mut self, key: &str, notes: &[NoteRef], rows: &[(usize, u8, bool)], now: i64) {
        let m = self.matches(key, notes);
        let old = self.folders.get(key).cloned().unwrap_or_default();
        let matched: std::collections::HashSet<usize> = m.iter().flatten().copied().collect();
        let mut out: Vec<Entry> = rows
            .iter()
            .map(|&(i, level, collapsed)| Entry { file: file_name(&notes[i].path), created: notes[i].born, level, collapsed, gone: None })
            .collect();
        // Gone notes: after the note they followed (or first), while not gone too long.
        let mut after: Option<String> = None;
        let mut gone: Vec<(Option<String>, Entry)> = vec![];
        for (j, e) in old.iter().enumerate() {
            if matched.contains(&j) {
                after = Some(notes[m.iter().position(|x| *x == Some(j)).unwrap_or(0)].path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                continue;
            }
            let since = e.gone.unwrap_or(now);
            if now - since < KEEP_GONE_MS {
                gone.push((after.clone(), Entry { gone: Some(since), ..e.clone() }));
            }
        }
        for (prev, e) in gone.into_iter().rev() {
            let at = prev.and_then(|p| out.iter().position(|x| x.file == p && x.gone.is_none())).map_or(0, |k| k + 1);
            out.insert(at, e);
        }
        if out.is_empty() {
            self.folders.remove(key);
        } else {
            self.folders.insert(key.to_string(), out);
        }
    }

    /// Every note of folder [key] as rows with their real levels (whatever is switched off).
    fn rows(&self, key: &str, notes: &[NoteRef], order: bool) -> Vec<Shown> {
        // The stored order, whatever sort is shown (drags and indents switch to it first).
        self.arrange_as(key, notes, Features { order, subnotes: true }, if order { Sort::Custom } else { Sort::Created }, false)
    }

    /// Bring folder [key]'s entries up to date with its notes: renamed notes get their new name,
    /// notes gone are noted, long-gone ones forgotten. Only for a folder that has entries; whether
    /// anything changed (then it is to be saved).
    pub fn tidy(&mut self, key: &str, notes: &[NoteRef], now: i64) -> bool {
        if !self.folders.contains_key(key) {
            return false;
        }
        let before = self.folders.get(key).cloned();
        let rows: Vec<(usize, u8, bool)> = self.rows(key, notes, true).iter().map(|s| (s.note, s.level, s.collapsed)).collect();
        self.store(key, notes, &rows, now);
        self.folders.get(key).cloned() != before
    }

    /// The note in row [from] (with its subnotes, when subnotes are on) dragged to before row
    /// [to] (`rows.len()`: the end), rows as [arrange] gives them with [f]. Whether it moved.
    pub fn drag(&mut self, key: &str, notes: &[NoteRef], f: Features, from: usize, to: usize, now: i64) -> bool {
        if f.order {
            self.make_custom(key, notes, now);
        }
        let rows = self.rows(key, notes, f.order);
        if from >= rows.len() || to > rows.len() {
            return false;
        }
        let end = if f.subnotes { subtree(&rows, from).end } else { from + 1 };
        if (from..=end).contains(&to) {
            return false;
        }
        let mut rest: Vec<Shown> = rows.clone();
        let mut block: Vec<Shown> = rest.drain(from..end).collect();
        let at = if to > from { to - (end - from) } else { to };
        // The note takes the level of the row it is dropped before (where the drop line is
        // drawn): among subnotes it is one too, below them (or at the end) a note of its own.
        // Its subnotes move with it. (INTENTIONS 79)
        if f.subnotes {
            let level = rest.get(at).map_or(0, |r| r.level);
            let shift = level as i16 - block[0].level as i16;
            for r in &mut block {
                r.level = (r.level as i16 + shift).clamp(0, MAX_LEVEL as i16) as u8;
            }
        }
        // A note dragged without its subnotes leaves them to the note above.
        rest.splice(at..at, block);
        let mut levels: Vec<u8> = rest.iter().map(|s| s.level).collect();
        tidy_levels(&mut levels);
        let out: Vec<(usize, u8, bool)> = rest.iter().zip(levels).map(|(s, l)| (s.note, l, s.collapsed)).collect();
        self.store(key, notes, &out, now);
        true
    }

    /// Rows [which] one level deeper ([more]) or higher; none deeper than one under the row above.
    /// Whether any changed.
    pub fn indent(&mut self, key: &str, notes: &[NoteRef], order: bool, which: &[usize], more: bool, now: i64) -> bool {
        if order {
            self.make_custom(key, notes, now);
        }
        let rows = self.rows(key, notes, order);
        let mut levels: Vec<u8> = rows.iter().map(|s| s.level).collect();
        let before = levels.clone();
        let mut which: Vec<usize> = which.iter().copied().filter(|&k| k < rows.len()).collect();
        which.sort_unstable();
        which.dedup();
        for &k in &which {
            let most = if k == 0 { 0 } else { (levels[k - 1] + 1).min(MAX_LEVEL) };
            levels[k] = if more { (levels[k] + 1).min(most) } else { levels[k].saturating_sub(1) };
        }
        tidy_levels(&mut levels);
        if levels == before {
            return false;
        }
        let out: Vec<(usize, u8, bool)> = rows.iter().zip(levels.iter()).map(|(s, &l)| (s.note, l, s.collapsed)).collect();
        self.store(key, notes, &out, now);
        true
    }

    /// Fold away the subnotes of row [at], or show them again.
    pub fn toggle_collapsed(&mut self, key: &str, notes: &[NoteRef], order: bool, at: usize, now: i64) -> bool {
        let rows = self.rows(key, notes, order);
        if !rows.get(at).is_some_and(|s| s.parent) {
            return false;
        }
        let out: Vec<(usize, u8, bool)> = rows.iter().enumerate().map(|(k, s)| (s.note, s.level, if k == at { !s.collapsed } else { s.collapsed })).collect();
        self.store(key, notes, &out, now);
        true
    }

    /// A note renamed by OneCoat in folder [key]: its entry follows (also for a note with no
    /// `created` time, which a rename elsewhere would lose).
    pub fn renamed(&mut self, key: &str, old: &str, new: &str) {
        if let Some(entries) = self.folders.get_mut(key) {
            // A gone note that had the new name is not this one.
            entries.retain(|e| !(e.file == new && e.gone.is_some()));
            for e in entries.iter_mut().filter(|e| e.file == old && e.gone.is_none()) {
                e.file = new.to_string();
            }
        }
    }

    /// A folder renamed: its entries and its subfolders' go with it.
    pub fn folder_renamed(&mut self, old: &str, new: &str) {
        let keys: Vec<String> = self.folders.keys().filter(|k| *k == old || k.starts_with(&format!("{old}/"))).cloned().collect();
        for k in keys {
            if let Some(v) = self.folders.remove(&k) {
                self.folders.insert(format!("{new}{}", &k[old.len()..]), v);
            }
        }
        let keys: Vec<String> = self.folder_order.keys().filter(|k| *k == old || k.starts_with(&format!("{old}/"))).cloned().collect();
        for k in keys {
            if let Some(v) = self.folder_order.remove(&k) {
                self.folder_order.insert(format!("{new}{}", &k[old.len()..]), v);
            }
        }
        let keys: Vec<String> = self.sorts.keys().filter(|k| *k == old || k.starts_with(&format!("{old}/"))).cloned().collect();
        for k in keys {
            if let Some(v) = self.sorts.remove(&k) {
                self.sorts.insert(format!("{new}{}", &k[old.len()..]), v);
            }
        }
        // Its own place among the folders beside it.
        let (parent, old_name) = old.rsplit_once('/').unwrap_or(("", old));
        let new_name = new.rsplit('/').next().unwrap_or(new);
        if let Some(list) = self.folder_order.get_mut(parent) {
            for n in list.iter_mut().filter(|n| *n == old_name) {
                *n = new_name.to_string();
            }
        }
    }
}

/// Per key: mine where it differs from [base] (changed or dropped here), else the file's.
fn merge_keys<T: Clone + PartialEq>(base: &BTreeMap<String, T>, mine: &BTreeMap<String, T>, disk: &BTreeMap<String, T>) -> BTreeMap<String, T> {
    let keys: std::collections::BTreeSet<&String> = base.keys().chain(mine.keys()).chain(disk.keys()).collect();
    keys.into_iter()
        .filter_map(|k| {
            let m = mine.get(k);
            let pick = if m != base.get(k) { m } else { disk.get(k) };
            pick.map(|v| (k.clone(), v.clone()))
        })
        .collect()
}

/// Milliseconds since 1970, for the times of notes gone.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
