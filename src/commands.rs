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
}

impl Command {
    pub const ALL: [Command; 2] = [Command::Close, Command::QuitAll];

    /// The vim form, after the colon.
    pub fn ex(self) -> &'static str {
        match self {
            Command::Close => "q",
            Command::QuitAll => "qa",
        }
    }

    /// Every spelling vim accepts (after the colon; a `!` at the end is allowed too).
    fn spellings(self) -> &'static [&'static str] {
        match self {
            Command::Close => &["q", "quit", "clo", "close"],
            Command::QuitAll => &["qa", "qall", "quita", "quitall"],
        }
    }

    pub fn label(self, de: bool) -> &'static str {
        match (self, de) {
            (Command::Close, false) => "Close this pane",
            (Command::Close, true) => "Diesen Bereich schließen",
            (Command::QuitAll, false) => "Quit OneCoat",
            (Command::QuitAll, true) => "OneCoat beenden",
        }
    }

    /// More words it is found by, besides its names.
    fn words(self) -> &'static str {
        match self {
            Command::Close => "close pane split hide note folder notes schließen bereich notiz ordner",
            Command::QuitAll => "quit exit close all beenden schließen alles",
        }
    }
}

/// A whole command typed with its colon (`:q`, `:qa!`), or none.
pub fn parse(text: &str) -> Option<Command> {
    let t = text.trim().strip_prefix(':')?;
    let t = t.strip_suffix('!').unwrap_or(t).trim();
    Command::ALL.into_iter().find(|c| c.spellings().contains(&t))
}

/// The commands the palette offers for [query]: after a colon those whose vim form starts
/// with what follows it; otherwise those with every word of the query in their names (an empty
/// query: none, the settings are shown).
pub fn matching(query: &str) -> Vec<Command> {
    let q = query.trim().to_lowercase();
    if let Some(rest) = q.strip_prefix(':') {
        let rest = rest.strip_suffix('!').unwrap_or(rest).trim();
        return Command::ALL.into_iter().filter(|c| c.spellings().iter().any(|s| s.starts_with(rest))).collect();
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
