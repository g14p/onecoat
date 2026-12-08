// SPDX-License-Identifier: GPL-3.0-or-later
//! Picking notes in the notes list the way a file manager picks files: a click picks one note,
//! Ctrl+click adds or removes one, Shift+click picks the run from the last plain click; the arrow
//! keys move, with Shift (or Ctrl) they extend. And the clipboard text that carries copied notes:
//! one `file://` URL a line, which file managers read too.

use std::path::{Path, PathBuf};

/// How a click or arrow key picks: plain, with Ctrl, with Shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Only,
    Toggle,
    Range,
}

impl How {
    pub fn from(ctrl: bool, shift: bool) -> How {
        if shift {
            How::Range
        } else if ctrl {
            How::Toggle
        } else {
            How::Only
        }
    }
}

/// The notes picked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picks {
    pub marked: Vec<PathBuf>,
    /// Where a Shift range starts: the last note clicked without Shift.
    anchor: Option<PathBuf>,
    /// The note last clicked or moved to.
    pub cursor: Option<PathBuf>,
}

impl Picks {
    pub fn is_marked(&self, p: &Path) -> bool {
        self.marked.iter().any(|m| m == p)
    }

    /// Only [p] picked (the note shown, picked another way).
    pub fn only(&mut self, p: PathBuf) {
        self.marked = vec![p.clone()];
        self.anchor = Some(p.clone());
        self.cursor = Some(p);
    }

    pub fn clear(&mut self) {
        *self = Picks::default();
    }

    fn index(list: &[PathBuf], p: &Option<PathBuf>) -> Option<usize> {
        p.as_ref().and_then(|p| list.iter().position(|x| x == p))
    }

    pub fn click(&mut self, list: &[PathBuf], i: usize, how: How) {
        let Some(p) = list.get(i).cloned() else { return };
        match how {
            How::Only => self.only(p),
            How::Toggle => {
                match self.marked.iter().position(|m| *m == p) {
                    Some(k) => {
                        self.marked.remove(k);
                    }
                    None => self.marked.push(p.clone()),
                }
                self.anchor = Some(p.clone());
                self.cursor = Some(p);
            }
            How::Range => {
                let a = Self::index(list, &self.anchor).unwrap_or(i);
                let (lo, hi) = (a.min(i), a.max(i));
                self.marked = list[lo..=hi].to_vec();
                self.anchor = Some(list[a].clone());
                self.cursor = Some(p);
            }
        }
    }

    /// An arrow key: [delta] notes down (negative: up). Returns the note moved to.
    pub fn step(&mut self, list: &[PathBuf], delta: isize, how: How) -> Option<PathBuf> {
        if list.is_empty() {
            return None;
        }
        let i = match Self::index(list, &self.cursor) {
            Some(c) => (c as isize + delta).clamp(0, list.len() as isize - 1) as usize,
            None if delta < 0 => list.len() - 1,
            None => 0,
        };
        match how {
            How::Toggle => {
                if !self.is_marked(&list[i]) {
                    self.marked.push(list[i].clone());
                }
                self.cursor = Some(list[i].clone());
            }
            How::Range if self.anchor.is_none() => self.click(list, i, How::Only),
            _ => self.click(list, i, how),
        }
        self.cursor.clone()
    }

    /// Row [at] of [list] and the rows [under] it go together: all picked if it is, else none.
    pub fn spread(&mut self, list: &[PathBuf], at: usize, under: std::ops::Range<usize>) {
        let Some(p) = list.get(at) else { return };
        let on = self.is_marked(p);
        for q in list.get(under).unwrap_or_default() {
            match (on, self.is_marked(q)) {
                (true, false) => self.marked.push(q.clone()),
                (false, true) => self.marked.retain(|m| m != q),
                _ => {}
            }
        }
    }

    /// Forget notes no longer in [list] (deleted, moved away, another subfolder shown).
    pub fn keep(&mut self, list: &[PathBuf]) {
        self.marked.retain(|m| list.contains(m));
        if Self::index(list, &self.anchor).is_none() {
            self.anchor = None;
        }
        if Self::index(list, &self.cursor).is_none() {
            self.cursor = None;
        }
    }

    /// A note was renamed or moved from [old] to [new].
    pub fn moved(&mut self, old: &Path, new: &Path) {
        for p in self.marked.iter_mut().chain(self.anchor.iter_mut()).chain(self.cursor.iter_mut()) {
            if p == old {
                *p = new.to_path_buf();
            }
        }
    }
}

/// The clipboard text for the notes at [paths]: a `file://` URL a line.
pub fn to_clipboard(paths: &[PathBuf]) -> String {
    paths.iter().map(|p| format!("file://{}", crate::files::url_path(p))).collect::<Vec<_>>().join("\n")
}

/// The notes the clipboard text names, if it names nothing but existing note files (as
/// [to_clipboard] writes, as bare paths, or with GNOME's `copy`/`cut` line first); else none.
pub fn from_clipboard(text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (n, line) in text.lines().map(str::trim).filter(|l| !l.is_empty()).enumerate() {
        if n == 0 && (line == "copy" || line == "cut") {
            continue;
        }
        let path = match line.strip_prefix("file://") {
            Some(rest) => PathBuf::from(crate::editor::percent_decode(rest.strip_prefix("localhost").unwrap_or(rest))),
            None => PathBuf::from(line),
        };
        if !(path.is_absolute() && path.is_file() && crate::library::is_note(&path)) {
            return Vec::new();
        }
        out.push(path);
    }
    out
}
