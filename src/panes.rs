// SPDX-License-Identifier: GPL-3.0-or-later
//! The three panes side by side, the folder list, the notes list and the page, and vim's
//! window keys between them (INTENTIONS 85): Ctrl+W h one to the left, Ctrl+W l one to the
//! right. Only with "Vim keys on the page" on, and not while typing.

use crate::settings::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Folders,
    Notes,
    Content,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
}

impl Pane {
    /// The pane beside this one; at either end it stays (vim does not wrap).
    pub fn step(self, s: Step) -> Pane {
        match (self, s) {
            (Pane::Content, Step::Left) => Pane::Notes,
            (Pane::Notes, Step::Left) | (Pane::Folders, Step::Left) => Pane::Folders,
            (Pane::Folders, Step::Right) => Pane::Notes,
            (Pane::Notes, Step::Right) | (Pane::Content, Step::Right) => Pane::Content,
        }
    }
}

/// What a key asks of the folder or notes list that has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListCmd {
    Down,
    Up,
    /// h: a level higher (a subnote becomes a note, a subfolder goes to the vault's top).
    Out,
    /// l: a level deeper (a note becomes a subnote; folders are never put into folders).
    In,
    /// ciw (vim) or F2.
    Rename,
    /// A or %: a new note of the default kind (INTENTIONS 93).
    New,
    /// v: open the note beside the one shown (INTENTIONS 111).
    Split,
    /// ms: pick or unpick the note at the cursor (INTENTIONS 118).
    MarkSelect,
    /// s: mark the note for the split view (right first, then left), or unmark it; v opens them.
    MarkSplit,
    /// Shift+J / Shift+K: pick the notes below / above as well.
    SelectDown,
    SelectUp,
}

/// The shortcuts that work in [pane] before the page or the lists see the keys (owner: "make
/// all shortcuts of onecoat variable"): Ctrl+B A with a note open, Ctrl+W H / L, and in a list
/// its own keys (a new note, the split view and picking only in the notes list, INTENTIONS 93).
/// [flow_owns]: typing in the text has the keys (Ctrl+B is bold there).
pub fn live_actions(pane: Pane, note_open: bool, flow_owns: bool) -> Vec<Action> {
    let mut out = vec![];
    if pane != Pane::Content || !flow_owns {
        if note_open {
            out.push(Action::BookmarkAdd);
        }
        out.extend([Action::PaneLeft, Action::PaneRight, Action::PaneSwitch, Action::DeskSave, Action::DeskLoad]);
    }
    if pane != Pane::Content {
        out.extend([Action::ListDown, Action::ListUp, Action::ListOut, Action::ListIn, Action::ListRename, Action::ListRenameVim]);
        if pane == Pane::Notes {
            out.extend([Action::ListNew, Action::ListSplit, Action::ListMarkSplit, Action::ListMarkSelect, Action::ListSelectDown, Action::ListSelectUp]);
        }
    }
    out
}

/// What a list's shortcut asks of the list.
pub fn list_cmd(a: Action) -> Option<ListCmd> {
    Some(match a {
        Action::ListDown => ListCmd::Down,
        Action::ListUp => ListCmd::Up,
        Action::ListOut => ListCmd::Out,
        Action::ListIn => ListCmd::In,
        Action::ListRename | Action::ListRenameVim => ListCmd::Rename,
        Action::ListNew => ListCmd::New,
        Action::ListSplit => ListCmd::Split,
        Action::ListMarkSplit => ListCmd::MarkSplit,
        Action::ListMarkSelect => ListCmd::MarkSelect,
        Action::ListSelectDown => ListCmd::SelectDown,
        Action::ListSelectUp => ListCmd::SelectUp,
        _ => return None,
    })
}

/// A character typed in the notes list: "%" asks for a new note too (as in vim's file lists).
pub fn is_new_note_text(s: &str) -> bool {
    s == "%"
}
