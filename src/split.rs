// SPDX-License-Identifier: GPL-3.0-or-later
//! Two notes side by side in the content pane (INTENTIONS 111): `v` in the notes pane, or
//! right-click a note → Split vertical left, opens it on the left beside the note shown, and the
//! navigation panes (folder pane and notes pane) hide. Ctrl+W h / l move the keys between the two
//! notes; `:q` closes the one that has them, and the navigation panes come back.
//!
//! Only which side has the keys is decided here; the notes themselves are in the app, the one
//! with the keys in its usual fields, the other one parked beside it.

use crate::panes::Step;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    active: Side,
}

impl Default for Split {
    fn default() -> Self {
        Self::new()
    }
}

impl Split {
    /// The note just opened in parallel: on the left, with the keys (as vim's `:vsplit`).
    pub fn new() -> Split {
        Split { active: Side::Left }
    }

    /// The side whose note has the keys.
    pub fn active(&self) -> Side {
        self.active
    }

    /// The other side.
    pub fn other(&self) -> Side {
        match self.active {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }

    /// `:switch` / Ctrl+W S: the two notes trade places; the keys stay with their note, which is
    /// now on the other side.
    pub fn exchange(&mut self) {
        self.active = self.other();
    }

    /// Ctrl+W h / l: whether the keys moved to the other note (at either end they stay).
    pub fn step(&mut self, s: Step) -> bool {
        let to = match s {
            Step::Left => Side::Left,
            Step::Right => Side::Right,
        };
        let moved = to != self.active;
        self.active = to;
        moved
    }
}

/// Focus follows the mouse (owner): the step that gives the keys to the note the pointer moved
/// onto, at [x] (None: not over the window), when it [moved] this frame with no button [held] (a
/// stroke or a drag stays where it began). [left] and [right] are the two notes' x spans.
pub fn hover_switch(s: &Split, x: Option<f32>, moved: bool, held: bool, left: [f32; 2], right: [f32; 2]) -> Option<Step> {
    let x = x?;
    if !moved || held {
        return None;
    }
    let over = if (left[0]..=left[1]).contains(&x) {
        Side::Left
    } else if (right[0]..=right[1]).contains(&x) {
        Side::Right
    } else {
        return None;
    };
    (over != s.active()).then_some(if over == Side::Left { Step::Left } else { Step::Right })
}
