//! The modes the keyboard is in (INTENTIONS 110), decided once per frame from what is open and
//! where the keys are, so every key handler asks the same question:
//!
//! - **Overlay**: something over everything has the keys (a shortcut being set, the colour menu).
//! - **Typing**: into a field (a rename, a search box), a text box, or the note's text; in the
//!   text, vim's normal mode is a typing mode of its own.
//! - **Navigation**, in one of the three panes: the folder list, the notes list, or the page.
//!   On the page it is **paging mode**: j k gg G and counts page the note, v p Shift+P … pick
//!   the tools. Ctrl+W h / l move between the panes.
//!
//! Each shortcut has a [Scope], the modes it works in ([reaches]). The settings window lists the
//! shortcuts by these modes.

use crate::panes::Pane;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typing {
    /// A text field: a rename, a search box, the settings' search.
    Field,
    /// A text box on the page.
    Box,
    /// The note's text (its flow).
    Text,
    /// Vim's normal or visual mode in the text or a box.
    VimNormal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Overlay,
    Typing(Typing),
    Navigation(Pane),
}

/// What the mode is decided from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub overlay: bool,
    pub field: bool,
    pub text_box: bool,
    pub flow: bool,
    pub flow_vim_normal: bool,
    pub pane: Pane,
}

impl Default for Facts {
    fn default() -> Self {
        Facts { overlay: false, field: false, text_box: false, flow: false, flow_vim_normal: false, pane: Pane::Content }
    }
}

/// The mode: an overlay over a field, over a text box, over the text, over the panes.
pub fn mode(f: &Facts) -> Mode {
    if f.overlay {
        Mode::Overlay
    } else if f.field {
        Mode::Typing(Typing::Field)
    } else if f.text_box {
        Mode::Typing(Typing::Box)
    } else if f.flow && f.flow_vim_normal {
        Mode::Typing(Typing::VimNormal)
    } else if f.flow {
        Mode::Typing(Typing::Text)
    } else {
        Mode::Navigation(f.pane)
    }
}

/// Where a shortcut works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// In every mode but an overlay (while typing only with Ctrl or Alt, see the window).
    Everywhere,
    /// Between the panes: Ctrl+W h / l.
    Panes,
    /// Paging mode: on the page, nothing typed.
    Page,
    /// In the folder and notes lists.
    Lists,
    /// While typing into the text or a text box.
    Typing,
}

/// Whether keys of [scope] work in [m].
pub fn reaches(scope: Scope, m: Mode) -> bool {
    match (scope, m) {
        (_, Mode::Overlay) => false,
        (Scope::Everywhere, _) => true,
        (Scope::Panes, Mode::Navigation(_) | Mode::Typing(Typing::VimNormal)) => true,
        (Scope::Page, Mode::Navigation(Pane::Content)) => true,
        (Scope::Lists, Mode::Navigation(Pane::Folders | Pane::Notes)) => true,
        (Scope::Typing, Mode::Typing(Typing::Text | Typing::Box | Typing::VimNormal)) => true,
        _ => false,
    }
}

/// Whether keys of [a] and [b] can be live at the same moment (so one key cannot serve both).
pub fn meet(a: Scope, b: Scope) -> bool {
    use Scope::*;
    match (a, b) {
        (Everywhere, _) | (_, Everywhere) | (Panes, _) | (_, Panes) => true,
        (x, y) => x == y,
    }
}
