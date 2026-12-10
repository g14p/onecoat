// SPDX-License-Identifier: GPL-3.0-or-later
//! Notes marked for the split view with `s` in the notes pane (INTENTIONS 118). The first mark
//! goes right, the next left; `s` again on a marked note unmarks it. Two notes at most: a third
//! takes the left side. `v` opens the split view with them. Marks are by path, so the second note
//! can be in another folder.

use crate::split::Side;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SplitMarks {
    pub left: Option<PathBuf>,
    pub right: Option<PathBuf>,
}

impl SplitMarks {
    /// `s` on [path]: marks it (right first, then left) or unmarks it.
    pub fn toggle(&mut self, path: PathBuf) {
        if self.right.as_ref() == Some(&path) {
            self.right = None;
        } else if self.left.as_ref() == Some(&path) {
            self.left = None;
        } else if self.right.is_none() {
            self.right = Some(path);
        } else {
            self.left = Some(path);
        }
    }

    /// `v` with the cursor on [cursor]: the notes to open as (left, right). Both marked: those;
    /// one marked: it on its side and [cursor] on the other; none: None (v opens beside as before).
    pub fn pair(&self, cursor: Option<&Path>) -> Option<(PathBuf, PathBuf)> {
        let other = |marked: &PathBuf| cursor.filter(|c| *c != marked.as_path()).map(Path::to_path_buf);
        match (&self.left, &self.right) {
            (Some(l), Some(r)) => Some((l.clone(), r.clone())),
            (None, Some(r)) => Some((other(r)?, r.clone())),
            (Some(l), None) => Some((l.clone(), other(l)?)),
            (None, None) => None,
        }
    }

    /// Which side [path] is marked for, if any (the icon in the notes list).
    pub fn side_of(&self, path: &Path) -> Option<Side> {
        if self.right.as_deref() == Some(path) {
            Some(Side::Right)
        } else if self.left.as_deref() == Some(path) {
            Some(Side::Left)
        } else {
            None
        }
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_none() && self.right.is_none()
    }

    /// A note renamed or moved keeps its mark.
    pub fn moved(&mut self, old: &Path, new: &Path) {
        for s in [&mut self.left, &mut self.right] {
            if s.as_deref() == Some(old) {
                *s = Some(new.to_path_buf());
            }
        }
    }
}
