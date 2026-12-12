// SPDX-License-Identifier: GPL-3.0-or-later
//! The three panes side by side, the folder list, the notes list and the page, and vim's
//! window keys between them (INTENTIONS 85): Ctrl+W h one to the left, Ctrl+W l one to the
//! right. Only with "Vim keys on the page" on, and not while typing.

use eframe::egui::{Key, Modifiers};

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

/// Ctrl+W, then the key that says where to.
#[derive(Debug, Default)]
pub struct Chord {
    armed: bool,
}

impl Chord {
    /// Whether Ctrl+W was pressed and the next key is awaited.
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// A key pressed: whether it belongs to the chord (and is not the page's), and the step it
    /// asks for. After Ctrl+W any key ends the chord; only h and l move.
    pub fn feed(&mut self, key: Key, m: Modifiers) -> (bool, Option<Step>) {
        if self.armed {
            self.armed = false;
            let step = match key {
                Key::H => Some(Step::Left),
                Key::L => Some(Step::Right),
                _ => None,
            };
            return (true, step);
        }
        if key == Key::W && m.command && !m.alt && !m.shift {
            self.armed = true;
            return (true, None);
        }
        (false, None)
    }
}

/// Ctrl+B, then A: a new page marker for the page in view ("Bookmarks Add", owner).
#[derive(Debug, Default)]
pub struct BookmarkChord {
    armed: bool,
}

impl BookmarkChord {
    /// Whether Ctrl+B was pressed and the next key is awaited.
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// A key pressed: whether it belongs to the chord, and whether it asks for a new marker.
    /// After Ctrl+B any key ends the chord; only A (with Ctrl held or not) adds.
    pub fn feed(&mut self, key: Key, m: Modifiers) -> (bool, bool) {
        if self.armed {
            self.armed = false;
            return (true, key == Key::A && !m.alt && !m.shift);
        }
        if key == Key::B && m.command && !m.alt && !m.shift {
            self.armed = true;
            return (true, false);
        }
        (false, false)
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

/// The keys of the folder and notes lists: the arrows and F2 always; with vim's page keys also
/// j k (down, up), h l (out, in), ciw (rename), v (open beside), ms (pick), s (mark for the
/// split view) and Shift+J / Shift+K (pick below / above).
#[derive(Debug, Default)]
pub struct ListKeys {
    typed: String,
}

impl ListKeys {
    /// A character typed in a list: "%" asks for a new note (as in vim's file lists).
    pub fn feed_text(&mut self, s: &str) -> Option<ListCmd> {
        (s == "%").then(|| {
            self.typed.clear();
            ListCmd::New
        })
    }

    /// A key pressed in a list: whether the list takes it, and what it asks for.
    pub fn feed(&mut self, key: Key, m: Modifiers, vim: bool) -> (bool, Option<ListCmd>) {
        if m.command || m.alt || m.ctrl {
            self.typed.clear();
            return (false, None);
        }
        match key {
            Key::A if !m.shift => {
                self.typed.clear();
                return (true, Some(ListCmd::New));
            }
            Key::ArrowDown if !m.shift => return (true, Some(ListCmd::Down)),
            Key::ArrowUp if !m.shift => return (true, Some(ListCmd::Up)),
            Key::F2 => {
                self.typed.clear();
                return (true, Some(ListCmd::Rename));
            }
            _ => {}
        }
        if vim && m.shift && matches!(key, Key::J | Key::K) {
            self.typed.clear();
            return (true, Some(if key == Key::J { ListCmd::SelectDown } else { ListCmd::SelectUp }));
        }
        if !vim || m.shift {
            self.typed.clear();
            return (false, None);
        }
        // "ms".
        if self.typed == "m" {
            self.typed.clear();
            return (true, (key == Key::S).then_some(ListCmd::MarkSelect));
        }
        // Inside "ciw".
        let next = match key {
            Key::M if self.typed.is_empty() => Some("m"),
            Key::C if self.typed.is_empty() => Some("c"),
            Key::I if self.typed == "c" => Some("ci"),
            Key::W if self.typed == "ci" => Some("ciw"),
            _ => None,
        };
        if let Some(n) = next {
            if n == "ciw" {
                self.typed.clear();
                return (true, Some(ListCmd::Rename));
            }
            self.typed = n.to_string();
            return (true, None);
        }
        self.typed.clear();
        match key {
            Key::J => (true, Some(ListCmd::Down)),
            Key::K => (true, Some(ListCmd::Up)),
            Key::H => (true, Some(ListCmd::Out)),
            Key::L => (true, Some(ListCmd::In)),
            Key::V => (true, Some(ListCmd::Split)),
            Key::S => (true, Some(ListCmd::MarkSplit)),
            _ => (false, None),
        }
    }
}
