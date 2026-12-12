// SPDX-License-Identifier: GPL-3.0-or-later
//! The command line (INTENTIONS 111): the palette (Ctrl+P) is also where commands are typed.
//! With vim keys, `:` opens it with the colon typed: `:q` closes the pane the keys are in, `:qa`
//! closes OneCoat. Without vim keys the same commands are found in the palette by their names
//! ("close", "quit", "beenden" …).

use crate::panes::Pane;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// `:q`: close the pane the keys are in.
    Close,
    /// `:qa`: close OneCoat.
    QuitAll,
    /// `:w`: save the note (with smart sync it saves by itself: a message says so).
    Write,
    /// `:q!`: throw the unsaved changes away, then close as `:q`.
    ForceClose,
    /// `:wq`, `:x`: save, then close.
    WriteClose,
    /// `:switch`: the two notes side by side trade places.
    Switch,
}

impl Command {
    pub const ALL: [Command; 6] = [Command::Close, Command::QuitAll, Command::Write, Command::ForceClose, Command::WriteClose, Command::Switch];

    /// The vim form, after the colon.
    pub fn ex(self) -> &'static str {
        match self {
            Command::Close => "q",
            Command::QuitAll => "qa",
            Command::Write => "w",
            Command::ForceClose => "q!",
            Command::WriteClose => "wq",
            Command::Switch => "switch",
        }
    }

    /// Every spelling vim accepts (after the colon; a `!` at the end is allowed too, except where
    /// it means something: `:q!`).
    fn spellings(self) -> &'static [&'static str] {
        match self {
            Command::Close => &["q", "quit", "clo", "close"],
            Command::QuitAll => &["qa", "qall", "quita", "quitall"],
            Command::Write => &["w", "write"],
            Command::ForceClose => &["q!", "quit!", "clo!", "close!"],
            Command::WriteClose => &["wq", "x", "xit", "exit"],
            Command::Switch => &["switch", "swap", "exchange"],
        }
    }

    pub fn label(self, de: bool) -> &'static str {
        match (self, de) {
            (Command::Close, false) => "Close this pane",
            (Command::Close, true) => "Diesen Bereich schließen",
            (Command::QuitAll, false) => "Quit OneCoat",
            (Command::QuitAll, true) => "OneCoat beenden",
            (Command::Write, false) => "Save the note",
            (Command::Write, true) => "Notiz speichern",
            (Command::ForceClose, false) => "Discard the unsaved changes and close",
            (Command::ForceClose, true) => "Ungespeicherte Änderungen verwerfen und schließen",
            (Command::WriteClose, false) => "Save and close",
            (Command::WriteClose, true) => "Speichern und schließen",
            (Command::Switch, false) => "Switch the two notes side by side",
            (Command::Switch, true) => "Die beiden Notizen nebeneinander tauschen",
        }
    }

    /// More words it is found by, besides its names.
    fn words(self) -> &'static str {
        match self {
            Command::Close => "close pane split hide note folder notes schließen bereich notiz ordner",
            Command::QuitAll => "quit exit close all beenden schließen alles",
            Command::Write => "save write speichern sichern",
            Command::ForceClose => "discard throw away revert close verwerfen schließen",
            Command::WriteClose => "save write close speichern schließen",
            Command::Switch => "switch swap exchange windows split sides tauschen wechseln fenster seiten",
        }
    }
}

/// A whole command typed with its colon (`:q`, `:qa!`), or none.
pub fn parse(text: &str) -> Option<Command> {
    let t = text.trim().strip_prefix(':')?.trim();
    // Where "!" means something (:q!) it counts; elsewhere it is let be (:qa!).
    Command::ALL.into_iter().find(|c| c.spellings().contains(&t)).or_else(|| {
        let t = t.strip_suffix('!')?.trim();
        Command::ALL.into_iter().find(|c| c.spellings().contains(&t))
    })
}

/// The commands the palette offers for [query]: after a colon those whose vim form starts
/// with what follows it; otherwise those with every word of the query in their names (an empty
/// query: none, the settings are shown).
pub fn matching(query: &str) -> Vec<Command> {
    let q = query.trim().to_lowercase();
    if let Some(rest) = q.strip_prefix(':') {
        let rest = rest.trim();
        let bare = rest.strip_suffix('!').unwrap_or(rest);
        return Command::ALL.into_iter().filter(|c| c.spellings().iter().any(|s| s.starts_with(rest) || (!s.ends_with('!') && s.starts_with(bare) && rest.ends_with('!')))).collect();
    }
    if q.is_empty() {
        return vec![];
    }
    // "close" alone is the pane's; quitting OneCoat needs "quit", "exit" or "all".
    Command::ALL
        .into_iter()
        .filter(|c| {
            let hay = format!("{} {} {}", c.label(false), c.label(true), c.words()).to_lowercase();
            q.split_whitespace().all(|w| hay.contains(w)) && !(*c == Command::QuitAll && q.split_whitespace().all(|w| "close schließen".contains(w)))
        })
        .collect()
}

/// What `:q` does in [pane] (with two notes side by side or not).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseEffect {
    /// The note with the keys closes; the other fills the content pane, the navigation panes
    /// come back.
    CloseSide,
    /// The only note closes; the navigation panes show.
    CloseNote,
    /// The folder and notes panes hide, as Ctrl+Shift+B does.
    HideLists,
}

pub fn close_effect(pane: Pane, split: bool) -> CloseEffect {
    match pane {
        Pane::Content if split => CloseEffect::CloseSide,
        Pane::Content => CloseEffect::CloseNote,
        Pane::Folders | Pane::Notes => CloseEffect::HideLists,
    }
}

/// Whether a key press closes the command line (the palette): Escape, or the palette's own
/// shortcut (Ctrl+P unless changed).
pub fn closes_palette(key: eframe::egui::Key, m: eframe::egui::Modifiers, palette: &crate::settings::Binding) -> bool {
    (key == eframe::egui::Key::Escape && !(m.ctrl || m.command || m.alt || m.shift)) || palette.matches(key, m)
}

/// What `:w` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteEffect {
    /// Smart sync saves by itself: a small green message says so.
    AlreadySaving,
    /// Manual saving: the note is saved (as Ctrl+S).
    Save,
}

pub fn write_effect(smart_sync: bool) -> WriteEffect {
    if smart_sync { WriteEffect::AlreadySaving } else { WriteEffect::Save }
}
