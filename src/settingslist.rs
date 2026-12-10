// SPDX-License-Identifier: GPL-3.0-or-later
//! Every setting and every shortcut, by topic: the one list the settings window shows (under
//! its search field) and the Ctrl+P palette searches, so neither can miss one. Names in English
//! and German; a search finds either.

use crate::settings::{Action, Settings};

/// The topics of the settings window, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Saving,
    Moving,
    Tools,
    Pages,
    Typing,
    Notes,
    Search,
    App,
    Debug,
}

impl Topic {
    pub const ALL: [Topic; 9] = [Topic::Saving, Topic::Moving, Topic::Tools, Topic::Pages, Topic::Typing, Topic::Notes, Topic::Search, Topic::App, Topic::Debug];

    pub fn title(self, de: bool) -> &'static str {
        match (self, de) {
            (Topic::Saving, false) => "Saving and undo",
            (Topic::Saving, true) => "Speichern und Rückgängig",
            (Topic::Moving, false) => "Moving around",
            (Topic::Moving, true) => "Bewegen",
            (Topic::Tools, false) => "Tools and drawing",
            (Topic::Tools, true) => "Werkzeuge und Zeichnen",
            (Topic::Pages, false) => "Pages and pictures",
            (Topic::Pages, true) => "Seiten und Bilder",
            (Topic::Typing, false) => "Typing and formatting",
            (Topic::Typing, true) => "Schreiben und Formatieren",
            (Topic::Notes, false) => "Notes and folders",
            (Topic::Notes, true) => "Notizen und Ordner",
            (Topic::Search, false) => "Search",
            (Topic::Search, true) => "Suchen",
            (Topic::App, false) => "Language, help and settings",
            (Topic::App, true) => "Sprache, Hilfe und Einstellungen",
            (Topic::Debug, _) => "Debug",
        }
    }
}

/// The settings that are switched on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    SmartSync,
    VimPaging,
    GpuStrokes,
    FormatWholePart,
    VimEditing,
    NoteOrder,
    Subnotes,
    UsageMetrics,
    Debug,
    IgnoreScrollWhilePinching,
    TapDragDraw,
}

impl Toggle {
    pub const ALL: [Toggle; 11] = [
        Toggle::SmartSync,
        Toggle::VimPaging,
        Toggle::GpuStrokes,
        Toggle::TapDragDraw,
        Toggle::FormatWholePart,
        Toggle::VimEditing,
        Toggle::NoteOrder,
        Toggle::Subnotes,
        Toggle::UsageMetrics,
        Toggle::Debug,
        Toggle::IgnoreScrollWhilePinching,
    ];
}

/// The setting [t] in [s].
pub fn toggle_mut(s: &mut Settings, t: Toggle) -> &mut bool {
    match t {
        Toggle::SmartSync => &mut s.smart_sync,
        Toggle::VimPaging => &mut s.vim_paging,
        Toggle::GpuStrokes => &mut s.gpu_strokes,
        Toggle::FormatWholePart => &mut s.format_whole_part,
        Toggle::VimEditing => &mut s.vim_editing,
        Toggle::NoteOrder => &mut s.note_order,
        Toggle::Subnotes => &mut s.subnotes,
        Toggle::UsageMetrics => &mut s.usage_metrics,
        Toggle::Debug => &mut s.debug,
        Toggle::IgnoreScrollWhilePinching => &mut s.ignore_scroll_while_pinching,
        Toggle::TapDragDraw => &mut s.tap_drag_draw,
    }
}

/// One line of the settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Toggle(Toggle),
    Language,
    /// What "+ Add note" makes (INTENTIONS 93).
    NewNoteKind,
    /// The notes list's width (INTENTIONS 94).
    NotesWidth,
    ScrollSpeed,
    ScrollSmoothing,
    ZoomSmoothing,
    SmoothingStages,
    Shortcut(Action),
}

impl Item {
    /// A name for [self] that stays when the wording changes: "shortcut.bold",
    /// "setting.SmartSync". The settings window marks each row with it, so the help can point at it.
    pub fn key(self) -> String {
        match self {
            Item::Shortcut(a) => format!("shortcut.{}", a.id()),
            Item::Toggle(t) => format!("setting.{t:?}"),
            other => format!("setting.{other:?}"),
        }
    }

    /// Every item, topic after topic: in each, the settings, then the shortcuts.
    pub fn all() -> Vec<Item> {
        use Action as A;
        let sc = |v: &[Action]| v.iter().map(|a| Item::Shortcut(*a)).collect::<Vec<_>>();
        let mut out = vec![];
        for t in Topic::ALL {
            let (settings, shortcuts): (Vec<Item>, Vec<Item>) = match t {
                Topic::Saving => (vec![Item::Toggle(Toggle::SmartSync)], sc(&[A::Undo, A::Redo, A::Save])),
                Topic::Moving => (vec![Item::ScrollSpeed, Item::Toggle(Toggle::VimPaging)], sc(&[A::ScrollDown, A::ScrollUp, A::FirstPage, A::LastPage, A::ScrollLeft, A::ScrollRight, A::Fullscreen, A::ToggleSidebar])),
                Topic::Tools => (vec![Item::Toggle(Toggle::TapDragDraw), Item::Toggle(Toggle::GpuStrokes)], sc(&[A::Hand, A::Lasso, A::Text, A::Pen, A::Pencil, A::Highlighter, A::Eraser, A::Colors])),
                Topic::Pages => (vec![], sc(&[A::InsertPicture, A::InsertPage, A::DeletePage])),
                Topic::Typing => (
                    vec![Item::Toggle(Toggle::FormatWholePart), Item::Toggle(Toggle::VimEditing)],
                    sc(&[A::Bold, A::Italic, A::Underline, A::Heading1, A::Heading2, A::Heading3, A::BulletList, A::NumberedList]),
                ),
                Topic::Notes => (vec![Item::NewNoteKind, Item::NotesWidth, Item::Toggle(Toggle::NoteOrder), Item::Toggle(Toggle::Subnotes)], sc(&[A::NewNote, A::NewFolder, A::ExportPdf])),
                Topic::Search => (vec![], sc(&[A::Search, A::SearchSlash, A::FindNotes])),
                Topic::App => (vec![Item::Language, Item::Toggle(Toggle::UsageMetrics)], sc(&[A::Palette, A::Settings, A::Help])),
                Topic::Debug => (
                    vec![Item::Toggle(Toggle::Debug), Item::ScrollSmoothing, Item::ZoomSmoothing, Item::SmoothingStages, Item::Toggle(Toggle::IgnoreScrollWhilePinching)],
                    vec![],
                ),
            };
            out.extend(settings);
            out.extend(shortcuts);
        }
        out
    }

    pub fn topic(self) -> Topic {
        match self {
            Item::Toggle(Toggle::SmartSync) => Topic::Saving,
            Item::ScrollSpeed | Item::Toggle(Toggle::VimPaging) => Topic::Moving,
            Item::Toggle(Toggle::GpuStrokes | Toggle::TapDragDraw) => Topic::Tools,
            Item::Toggle(Toggle::FormatWholePart | Toggle::VimEditing) => Topic::Typing,
            Item::Toggle(Toggle::NoteOrder | Toggle::Subnotes) | Item::NewNoteKind | Item::NotesWidth => Topic::Notes,
            Item::Language | Item::Toggle(Toggle::UsageMetrics) => Topic::App,
            Item::Toggle(Toggle::Debug | Toggle::IgnoreScrollWhilePinching) | Item::ScrollSmoothing | Item::ZoomSmoothing | Item::SmoothingStages => Topic::Debug,
            Item::Shortcut(a) => match a {
                Action::Undo | Action::Redo | Action::Save => Topic::Saving,
                Action::ScrollDown | Action::ScrollUp | Action::FirstPage | Action::LastPage | Action::ScrollLeft | Action::ScrollRight | Action::Fullscreen | Action::ToggleSidebar => Topic::Moving,
                Action::Hand | Action::Lasso | Action::Text | Action::Pen | Action::Pencil | Action::Highlighter | Action::Eraser | Action::Colors => Topic::Tools,
                Action::InsertPicture | Action::InsertPage | Action::DeletePage => Topic::Pages,
                Action::NewNote | Action::NewFolder | Action::ExportPdf => Topic::Notes,
                Action::Search | Action::SearchSlash | Action::FindNotes => Topic::Search,
                Action::Palette | Action::Settings | Action::Help => Topic::App,
                _ => Topic::Typing,
            },
        }
    }

    /// Shown in the settings window only in debug mode (or when searched for).
    pub fn debug_only(self) -> bool {
        matches!(self, Item::ScrollSmoothing | Item::ZoomSmoothing | Item::SmoothingStages | Item::Toggle(Toggle::IgnoreScrollWhilePinching))
    }

    pub fn label(self, de: bool) -> String {
        let t = |en: &str, de_: &str| if de { de_.to_string() } else { en.to_string() };
        match self {
            Item::Toggle(Toggle::SmartSync) => t("Smart sync", "Intelligentes Synchronisieren"),
            Item::Toggle(Toggle::VimPaging) => t("Vim keys on the page", "Vim-Tasten auf der Seite"),
            Item::Toggle(Toggle::TapDragDraw) => t("Draw on the touchpad after a tap", "Auf dem Touchpad nach einem Tippen zeichnen"),
            Item::Toggle(Toggle::GpuStrokes) => t("Use GPU for strokes", "Striche mit der Grafikkarte zeichnen"),
            Item::Toggle(Toggle::FormatWholePart) => t("Formatting shortcuts take the part of the line", "Formatierungs-Shortcuts nehmen den Teil der Zeile"),
            Item::Toggle(Toggle::VimEditing) => t("Vim keys while typing", "Vim-Tasten beim Schreiben"),
            Item::Toggle(Toggle::NoteOrder) => t("Sort notes by dragging", "Notizen durch Ziehen sortieren"),
            Item::Toggle(Toggle::Subnotes) => t("Subnotes", "Unterseiten"),
            Item::Toggle(Toggle::UsageMetrics) => t("Usage metrics", "Nutzungsstatistik"),
            Item::Toggle(Toggle::Debug) => t("Debug mode", "Debug-Modus"),
            Item::Toggle(Toggle::IgnoreScrollWhilePinching) => t("Ignore touchpad scrolling during a pinch", "Touchpad-Scrollen beim Zoomen mit zwei Fingern ignorieren"),
            Item::Language => t("Language", "Sprache"),
            Item::NewNoteKind => t("New notes are", "Neue Notizen sind"),
            Item::NotesWidth => t("Width of the notes list", "Breite der Notizliste"),
            Item::ScrollSpeed => t("Scroll speed", "Scrollgeschwindigkeit"),
            Item::ScrollSmoothing => t("Scroll smoothing", "Scroll-Glättung"),
            Item::ZoomSmoothing => t("Zoom smoothing", "Zoom-Glättung"),
            Item::SmoothingStages => t("Filter stages", "Filterstufen"),
            Item::Shortcut(a) => t(a.label(), a.label_de()),
        }
    }

    /// What it does, in a sentence (English; the hover text).
    pub fn help(self) -> &'static str {
        match self {
            Item::Toggle(Toggle::SmartSync) => "On: the note is saved on its own, and changes other devices make to it are merged in. Off: manual saving, the note is written only with the Save shortcut, over whatever the file holds; earlier versions stay in the history.",
            Item::Toggle(Toggle::VimPaging) => "When not typing: h and l scroll sideways, J and K go page by page, gg to the first page and G to the last, / searches; a count goes first (4j, 22k, 5G for page 5). Ctrl+W h and Ctrl+W l move between the folders, the notes and the page; in the folder and notes lists j and k browse, h and l take a level out or in, ciw renames. Off: these keys do nothing (F2 still renames).",
            Item::Toggle(Toggle::TapDragDraw) => "Tap the touchpad, then move a finger on it within half a second: the pen draws without a click held down (tap-tap-drag). The stroke ends when the finger rests for a moment, at the next tap, or at a click. A tap with no move after it leaves a dot. Taps reach OneCoat only with tap-to-click on in the system's touchpad settings.",
            Item::Toggle(Toggle::GpuStrokes) => "Draw pencil strokes on the graphics card: faster when it works. If the card cannot do it, OneCoat draws them on the processor as before.",
            Item::Toggle(Toggle::FormatWholePart) => "Ctrl+B, Ctrl+I and Ctrl+Shift+U with nothing selected format the text around the caret, up to a tab or a wide space. Off: they only set how the next letters are typed. A selection is always formatted as it is.",
            Item::Toggle(Toggle::VimEditing) => "In the text and in text boxes, Escape goes to normal mode: h j k l move the caret, commands like 5jdd, dw, ciw, yy and p work, v and V select; i, a or o write on, u undoes, Escape again stops typing.",
            Item::Toggle(Toggle::NoteOrder) => "Drag a note up or down the list. Off: the notes are listed as they were made, oldest first. The order is kept in .onecoat/note-display-order.json at the top of the vault, never in the notes.",
            Item::Toggle(Toggle::Subnotes) => "Tab (or right-click → Make subnote) puts the picked notes under the note above them, Shift+Tab takes them back out; the triangle before a note folds its subnotes away. Kept in the same file as the order.",
            Item::Toggle(Toggle::UsageMetrics) => "Count how often each OneCoat feature is used (bold, full screen, new note …) and on which day last: no keys, no mouse positions, no names of notes, no text. Kept on this computer only (metrics.json beside settings.json); in debug mode the settings show it as a chart and export it. Helps find features few use. The Rentner's reminders of learnt shortcuts need it.",
            Item::Toggle(Toggle::Debug) => "Show status messages, log input and frame times on the terminal, and tune the touchpad smoothing.",
            Item::Toggle(Toggle::IgnoreScrollWhilePinching) => "Touchpads often report some scrolling along with a pinch; with this on it does not move the page.",
            Item::Language => "The language of the date under a note's name and of OneCoat's messages.",
            Item::NotesWidth => "How wide the list of notes is, in inches. Dragging its right edge changes it too; nothing else does.",
            Item::NewNoteKind => "What \"+ Add note\", Ctrl+N and A or % in the notes list make: an A4 page landscape or upright, or an infinite canvas. The others stay in the button's right-click menu.",
            Item::ScrollSpeed => "How far the wheel and the touchpad scroll the page.",
            Item::ScrollSmoothing => "Low-pass filter for touchpad scrolling: a longer time smooths more but lags more; 0 turns it off.",
            Item::ZoomSmoothing => "Low-pass filter for pinch zoom: a longer time smooths more but lags more; 0 turns it off.",
            Item::SmoothingStages => "How many low-pass filters run one after another.",
            Item::Shortcut(_) => "Click the shortcut, then press the new keys (Esc keeps the old one). A key another action had moves over to it.",
        }
    }

    /// Everything a search looks through: both names, the topic in both languages, the help,
    /// and for a shortcut its default keys; lower case.
    fn haystack(self) -> String {
        let mut h = format!("{} | {} | {} | {} | {}", self.label(false), self.label(true), self.topic().title(false), self.topic().title(true), self.help());
        if let Item::Shortcut(a) = self {
            h.push_str(" | shortcut tastenkürzel ");
            h.push_str(&a.default_binding().label());
        }
        h.to_lowercase()
    }
}

/// The items every word of [query] is found in (lower case, any order), best first: those whose
/// name starts with the query, then those whose name holds it, then the rest, each in the
/// window's order. An empty query: everything.
pub fn search(query: &str) -> Vec<Item> {
    let q = query.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut hits: Vec<(u8, usize, Item)> = Item::all()
        .into_iter()
        .enumerate()
        .filter(|(_, i)| {
            let h = i.haystack();
            words.iter().all(|w| h.contains(w))
        })
        .map(|(k, i)| {
            let names = [i.label(false).to_lowercase(), i.label(true).to_lowercase()];
            // The name itself first, then a name with the query as a whole word ("pen" finds the
            // speed fountain pen before the pencil), then one starting with it, then containing it.
            let rank = if q.is_empty() || names.iter().any(|n| n == &q) {
                0
            } else if names.iter().any(|n| n.split(|c: char| !c.is_alphanumeric()).any(|w| w == q)) {
                1
            } else if names.iter().any(|n| n.starts_with(&q)) {
                2
            } else if names.iter().any(|n| n.contains(&q)) {
                3
            } else {
                4
            };
            (rank, k, i)
        })
        .collect();
    hits.sort_by_key(|(r, k, _)| (*r, *k));
    hits.into_iter().map(|(_, _, i)| i).collect()
}
