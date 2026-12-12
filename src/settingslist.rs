// SPDX-License-Identifier: GPL-3.0-or-later
//! Every setting and every shortcut, by topic: the one list the settings window shows (under
//! its search field) and the Ctrl+P palette searches, so neither can miss one. Names in English
//! and German; a search finds either.

use crate::settings::{Action, Settings};

/// The topics of the settings window, in its order: the settings by subject, then the
/// shortcuts by the mode they work in (INTENTIONS 110, [crate::modes]), the debug settings last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Saving,
    Moving,
    Tools,
    Notes,
    App,
    /// Shortcuts that work in every mode.
    Everywhere,
    /// Navigation mode: between the folder list, the notes list and the page.
    Panes,
    /// Paging mode: on the page, nothing typed.
    Paging,
    /// The folder and notes lists.
    Lists,
    /// Typing into the text or a text box.
    Typing,
    Debug,
}

impl Topic {
    pub const ALL: [Topic; 11] = [Topic::Saving, Topic::Moving, Topic::Tools, Topic::Notes, Topic::App, Topic::Everywhere, Topic::Panes, Topic::Paging, Topic::Lists, Topic::Typing, Topic::Debug];

    pub fn title(self, de: bool) -> &'static str {
        match (self, de) {
            (Topic::Saving, false) => "Saving and undo",
            (Topic::Saving, true) => "Speichern und Rückgängig",
            (Topic::Moving, false) => "Moving around",
            (Topic::Moving, true) => "Bewegen",
            (Topic::Tools, false) => "Tools and drawing",
            (Topic::Tools, true) => "Werkzeuge und Zeichnen",
            (Topic::Notes, false) => "Notes and folders",
            (Topic::Notes, true) => "Notizen und Ordner",
            (Topic::App, false) => "Language, help and settings",
            (Topic::App, true) => "Sprache, Hilfe und Einstellungen",
            (Topic::Everywhere, false) => "Shortcuts everywhere",
            (Topic::Everywhere, true) => "Tastenkürzel überall",
            (Topic::Panes, false) => "Navigation mode: between the panes",
            (Topic::Panes, true) => "Navigationsmodus: zwischen den Bereichen",
            (Topic::Paging, false) => "Paging mode: on the page",
            (Topic::Paging, true) => "Blättermodus: auf der Seite",
            (Topic::Lists, false) => "In the folder and notes lists",
            (Topic::Lists, true) => "In der Ordner- und Notizliste",
            (Topic::Typing, false) => "While typing",
            (Topic::Typing, true) => "Beim Schreiben",
            (Topic::Debug, _) => "Debug",
        }
    }

    /// The mode topic of shortcuts of [scope].
    pub fn of_scope(scope: crate::modes::Scope) -> Topic {
        use crate::modes::Scope;
        match scope {
            Scope::Everywhere => Topic::Everywhere,
            Scope::Panes => Topic::Panes,
            Scope::Page => Topic::Paging,
            Scope::Lists => Topic::Lists,
            Scope::Typing => Topic::Typing,
        }
    }

    /// A topic of shortcuts by mode (shown with a line saying when they work).
    pub fn is_mode(self) -> bool {
        matches!(self, Topic::Everywhere | Topic::Panes | Topic::Paging | Topic::Lists | Topic::Typing)
    }

    /// When the shortcuts of a mode topic work, in a sentence.
    pub fn when(self, de: bool) -> &'static str {
        match (self, de) {
            (Topic::Everywhere, false) => "In every mode; while typing only those with Ctrl or Alt.",
            (Topic::Everywhere, true) => "In jedem Modus; beim Schreiben nur die mit Strg oder Alt.",
            (Topic::Panes, false) => "Nothing typed: the folder pane, the notes pane and the content pane side by side (or two notes beside each other), with Vim keys on the page (also from vim's normal mode in the text).",
            (Topic::Panes, true) => "Nichts wird geschrieben: Ordner-, Notiz- und Inhaltsbereich nebeneinander (oder zwei Notizen nebeneinander), mit Vim-Tasten auf der Seite (auch aus Vims Normalmodus im Text).",
            (Topic::Paging, false) => "The page has the keys and nothing is typed: page through the note, pick a tool.",
            (Topic::Paging, true) => "Die Seite hat die Tasten und es wird nichts geschrieben: durch die Notiz blättern, ein Werkzeug wählen.",
            (Topic::Lists, false) => "The folder or the notes list has the keys (Ctrl+W h, or a click into it).",
            (Topic::Lists, true) => "Die Ordner- oder Notizliste hat die Tasten (Strg+W h oder ein Klick hinein).",
            (Topic::Typing, false) => "Typing into the note's text or a text box.",
            (Topic::Typing, true) => "Beim Schreiben in den Text der Notiz oder in ein Textfeld.",
            _ => "",
        }
    }
}

/// The keys that cannot be changed, listed with their mode so each mode's list is whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fixed {
    OpenVault,
    OpenNote,
    Quit,
    RedoAlt,
    AltMenu,
    PaneLeft,
    PaneRight,
    BookmarkAdd,
    CommandLine,
    ColonQuit,
    ColonQuitAll,
    Count,
    PageKeys,
    Arrows,
    HomeEnd,
    Zoom,
    DeleteSelection,
    Deselect,
    ListMove,
    ListOut,
    ListIn,
    ListRename,
    ListNew,
    ListAll,
    ListDelete,
    ListIndent,
    ListSplit,
    ListMarkSplit,
    ListMarkSelect,
    ListSelectRange,
    PageOther,
    VimNormal,
    VimKeys,
    Indent,
    LineDelete,
}

impl Fixed {
    pub const ALL: [Fixed; 35] = [
        Fixed::OpenVault,
        Fixed::OpenNote,
        Fixed::Quit,
        Fixed::RedoAlt,
        Fixed::AltMenu,
        Fixed::PaneLeft,
        Fixed::PaneRight,
        Fixed::BookmarkAdd,
        Fixed::CommandLine,
        Fixed::ColonQuit,
        Fixed::ColonQuitAll,
        Fixed::Count,
        Fixed::PageKeys,
        Fixed::Arrows,
        Fixed::HomeEnd,
        Fixed::Zoom,
        Fixed::DeleteSelection,
        Fixed::Deselect,
        Fixed::ListMove,
        Fixed::ListOut,
        Fixed::ListIn,
        Fixed::ListRename,
        Fixed::ListNew,
        Fixed::ListAll,
        Fixed::ListDelete,
        Fixed::ListIndent,
        Fixed::ListSplit,
        Fixed::ListMarkSplit,
        Fixed::ListMarkSelect,
        Fixed::ListSelectRange,
        Fixed::PageOther,
        Fixed::VimNormal,
        Fixed::VimKeys,
        Fixed::Indent,
        Fixed::LineDelete,
    ];

    /// The keys, the name in English and German, and the mode.
    fn row(self) -> (&'static str, &'static str, &'static str, crate::modes::Scope) {
        use crate::modes::Scope::*;
        match self {
            Fixed::OpenVault => ("Ctrl+O", "Open a vault", "Tresor öffnen", Everywhere),
            Fixed::OpenNote => ("Ctrl+Shift+O", "Open a note file", "Notizdatei öffnen", Everywhere),
            Fixed::Quit => ("Ctrl+Q", "Quit", "Beenden", Everywhere),
            Fixed::RedoAlt => ("Ctrl+Shift+Z", "Redo (also)", "Wiederholen (auch)", Everywhere),
            Fixed::AltMenu => ("Alt", "Alt alone: the File menu", "Alt allein: das Datei-Menü", Everywhere),
            Fixed::PaneLeft => ("Ctrl+W h", "One pane to the left (or to the left note beside)", "Ein Bereich nach links (oder zur linken Notiz daneben)", Panes),
            Fixed::PaneRight => ("Ctrl+W l", "One pane to the right (or to the right note beside)", "Ein Bereich nach rechts (oder zur rechten Notiz daneben)", Panes),
            Fixed::BookmarkAdd => ("Ctrl+B A", "New page marker for the page in view (Bookmarks Add)", "Neues Seitenlesezeichen für die gezeigte Seite", Panes),
            Fixed::CommandLine => (":", "The command line (the palette, with the colon typed)", "Die Befehlszeile (die Palette, mit dem Doppelpunkt)", Panes),
            Fixed::ColonQuit => (":q", "Close this pane: the note beside, the note, or the folder and notes panes", "Diesen Bereich schließen: die Notiz daneben, die Notiz oder Ordner- und Notizbereich", Panes),
            Fixed::ColonQuitAll => (":qa", "Quit OneCoat", "OneCoat beenden", Panes),
            Fixed::Count => ("4j, 22k, 5G", "A count first: that many pages, or page 5", "Erst eine Zahl: so viele Seiten, oder Seite 5", Page),
            Fixed::PageKeys => ("PageDown, Space / PageUp, Shift+Space", "Most of a screen down / up", "Fast eine Bildschirmhöhe hinunter / hinauf", Page),
            Fixed::Arrows => ("Arrow keys", "Scroll a little", "Ein Stück scrollen", Page),
            Fixed::HomeEnd => ("Home / End", "To the note's start / end", "Zum Anfang / Ende der Notiz", Page),
            Fixed::Zoom => ("Ctrl + / Ctrl − / Ctrl 0", "Zoom in / out / to 100 %", "Vergrößern / verkleinern / 100 %", Page),
            Fixed::DeleteSelection => ("Delete", "Delete the selection", "Die Auswahl löschen", Page),
            Fixed::Deselect => ("Escape", "Select nothing", "Nichts auswählen", Page),
            Fixed::ListMove => ("j k / ↓ ↑", "Next / previous row", "Nächste / vorige Zeile", Lists),
            Fixed::ListOut => ("h", "A level out", "Eine Ebene hinaus", Lists),
            Fixed::ListIn => ("l", "A level in, or open", "Eine Ebene hinein oder öffnen", Lists),
            Fixed::ListRename => ("ciw / F2", "Rename", "Umbenennen", Lists),
            Fixed::ListNew => ("A or %", "New note", "Neue Notiz", Lists),
            Fixed::ListAll => ("Ctrl+A", "Pick every note", "Alle Notizen wählen", Lists),
            Fixed::ListDelete => ("Delete", "Delete the picked notes", "Die gewählten Notizen löschen", Lists),
            Fixed::ListIndent => ("Tab / Shift+Tab", "Make subnotes / take them out (with Subnotes on)", "Zu Unterseiten machen / herausnehmen (mit Unterseiten an)", Lists),
            Fixed::ListSplit => ("v", "Open the note beside the one shown (left); :q closes it", "Die Notiz neben der gezeigten öffnen (links); :q schließt sie", Lists),
            Fixed::ListMarkSplit => ("s", "Mark the note for the split view: first right, then left; again unmarks. v opens the two", "Die Notiz für die geteilte Ansicht markieren: erst rechts, dann links; nochmal hebt auf. v öffnet beide", Lists),
            Fixed::ListMarkSelect => ("ms", "Mark the note for selection, or unmark it", "Die Notiz zur Auswahl markieren oder die Markierung aufheben", Lists),
            Fixed::ListSelectRange => ("Shift+J / Shift+K", "Select the notes below / above too", "Auch die Notizen darunter / darüber auswählen", Lists),
            Fixed::PageOther => ("Shift+J / Shift+K", "Beside another note: page the other note, the keys stay here", "Neben einer anderen Notiz: die andere Notiz blättern, die Tasten bleiben hier", Page),
            Fixed::VimNormal => ("Escape", "Vim's normal mode (with Vim keys while typing); again: stop typing", "Vims Normalmodus (mit Vim-Tasten beim Schreiben); noch einmal: aufhören zu schreiben", Typing),
            Fixed::VimKeys => ("h j k l, w b e, 5jdd, ciw, yy, p, u, v V, i a o", "In vim's normal mode: move, edit, select, write on", "In Vims Normalmodus: bewegen, ändern, auswählen, weiterschreiben", Typing),
            Fixed::Indent => ("Tab / Shift+Tab", "Indent / outdent", "Einrücken / ausrücken", Typing),
            Fixed::LineDelete => ("Ctrl+U / Ctrl+K", "Delete to the line's start / end", "Bis zum Zeilenanfang / -ende löschen", Typing),
        }
    }

    pub fn keys(self) -> &'static str {
        self.row().0
    }

    pub fn label(self, de: bool) -> &'static str {
        if de { self.row().2 } else { self.row().1 }
    }

    pub fn scope(self) -> crate::modes::Scope {
        self.row().3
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
    TouchpadZoom,
    TapDragDraw,
    InkFollowsText,
    SmartOverflow,
    RememberPlace,
    ShowBookmarks,
    BookmarksFolded,
}

impl Toggle {
    pub const ALL: [Toggle; 16] = [
        Toggle::SmartSync,
        Toggle::VimPaging,
        Toggle::GpuStrokes,
        Toggle::TapDragDraw,
        Toggle::FormatWholePart,
        Toggle::VimEditing,
        Toggle::InkFollowsText,
        Toggle::SmartOverflow,
        Toggle::NoteOrder,
        Toggle::Subnotes,
        Toggle::RememberPlace,
        Toggle::ShowBookmarks,
        Toggle::BookmarksFolded,
        Toggle::UsageMetrics,
        Toggle::Debug,
        Toggle::TouchpadZoom,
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
        Toggle::InkFollowsText => &mut s.ink_follows_text,
        Toggle::SmartOverflow => &mut s.smart_overflow,
        Toggle::NoteOrder => &mut s.note_order,
        Toggle::Subnotes => &mut s.subnotes,
        Toggle::RememberPlace => &mut s.remember_place,
        Toggle::ShowBookmarks => &mut s.show_bookmarks,
        Toggle::BookmarksFolded => &mut s.bookmarks_folded,
        Toggle::UsageMetrics => &mut s.usage_metrics,
        Toggle::Debug => &mut s.debug,
        Toggle::TouchpadZoom => &mut s.touchpad_zoom,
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
    /// The pen's speed settings and width (as in xnotes' pen menu).
    SpeedPen,
    /// Draw after a tap: how long a move may wait, how long a rest ends the stroke.
    TapDelays,
    Shortcut(Action),
    /// A key that cannot be changed ([Fixed]).
    Fixed(Fixed),
}

impl Item {
    /// A name for [self] that stays when the wording changes: "shortcut.bold",
    /// "setting.SmartSync". The settings window marks each row with it, so the help can point at it.
    pub fn key(self) -> String {
        match self {
            Item::Shortcut(a) => format!("shortcut.{}", a.id()),
            Item::Fixed(f) => format!("fixed.{f:?}"),
            Item::Toggle(t) => format!("setting.{t:?}"),
            other => format!("setting.{other:?}"),
        }
    }

    /// Every item, topic after topic: in each, the settings, then the shortcuts.
    pub fn all() -> Vec<Item> {
        use Action as A;
        use Fixed as F;
        let sc = |v: &[Action]| v.iter().map(|a| Item::Shortcut(*a)).collect::<Vec<_>>();
        let fx = |v: &[Fixed]| v.iter().map(|f| Item::Fixed(*f)).collect::<Vec<_>>();
        let mut out = vec![];
        for t in Topic::ALL {
            let (settings, shortcuts): (Vec<Item>, Vec<Item>) = match t {
                Topic::Saving => (vec![Item::Toggle(Toggle::SmartSync)], vec![]),
                Topic::Moving => (vec![Item::ScrollSpeed, Item::Toggle(Toggle::TouchpadZoom)], vec![]),
                Topic::Tools => (vec![Item::SpeedPen, Item::Toggle(Toggle::TapDragDraw), Item::TapDelays, Item::Toggle(Toggle::GpuStrokes)], vec![]),
                Topic::Notes => (vec![Item::NewNoteKind, Item::NotesWidth, Item::Toggle(Toggle::NoteOrder), Item::Toggle(Toggle::Subnotes), Item::Toggle(Toggle::RememberPlace), Item::Toggle(Toggle::ShowBookmarks), Item::Toggle(Toggle::BookmarksFolded)], vec![]),
                Topic::App => (vec![Item::Language, Item::Toggle(Toggle::UsageMetrics)], vec![]),
                Topic::Everywhere => (
                    vec![],
                    [
                        sc(&[A::Undo, A::Redo, A::Save, A::Search, A::FindNotes, A::NewNote, A::NewFolder, A::ExportPdf, A::Fullscreen, A::ToggleSidebar, A::Palette, A::Settings, A::Help]),
                        fx(&[F::RedoAlt, F::OpenVault, F::OpenNote, F::Quit, F::AltMenu]),
                    ]
                    .concat(),
                ),
                Topic::Panes => (vec![], fx(&[F::PaneLeft, F::PaneRight, F::BookmarkAdd, F::CommandLine, F::ColonQuit, F::ColonQuitAll])),
                Topic::Paging => (
                    vec![Item::Toggle(Toggle::VimPaging)],
                    [
                        sc(&[A::ScrollDown, A::ScrollUp, A::FirstPage, A::LastPage, A::ScrollLeft, A::ScrollRight, A::SearchSlash]),
                        fx(&[F::Count, F::PageOther]),
                        sc(&[A::Hand, A::Lasso, A::Text, A::Pen, A::Pencil, A::Highlighter, A::Eraser, A::Colors, A::InsertPicture, A::InsertPage, A::DeletePage]),
                        fx(&[F::PageKeys, F::Arrows, F::HomeEnd, F::Zoom, F::DeleteSelection, F::Deselect]),
                    ]
                    .concat(),
                ),
                Topic::Lists => (vec![], fx(&[F::ListMove, F::ListOut, F::ListIn, F::ListRename, F::ListNew, F::ListAll, F::ListDelete, F::ListIndent, F::ListSplit, F::ListMarkSplit, F::ListMarkSelect, F::ListSelectRange])),
                Topic::Typing => (
                    vec![Item::Toggle(Toggle::FormatWholePart), Item::Toggle(Toggle::VimEditing), Item::Toggle(Toggle::InkFollowsText), Item::Toggle(Toggle::SmartOverflow)],
                    [
                        sc(&[A::Bold, A::Italic, A::Underline, A::Heading1, A::Heading2, A::Heading3, A::BulletList, A::NumberedList]),
                        fx(&[F::Indent, F::LineDelete, F::VimNormal, F::VimKeys]),
                    ]
                    .concat(),
                ),
                Topic::Debug => (
                    vec![Item::Toggle(Toggle::Debug)],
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
            Item::ScrollSpeed | Item::Toggle(Toggle::TouchpadZoom) => Topic::Moving,
            Item::Toggle(Toggle::VimPaging) => Topic::Paging,
            Item::Toggle(Toggle::GpuStrokes | Toggle::TapDragDraw) | Item::SpeedPen | Item::TapDelays => Topic::Tools,
            Item::Toggle(Toggle::FormatWholePart | Toggle::VimEditing | Toggle::InkFollowsText | Toggle::SmartOverflow) => Topic::Typing,
            Item::Toggle(Toggle::NoteOrder | Toggle::Subnotes | Toggle::RememberPlace | Toggle::ShowBookmarks | Toggle::BookmarksFolded) | Item::NewNoteKind | Item::NotesWidth => Topic::Notes,
            Item::Language | Item::Toggle(Toggle::UsageMetrics) => Topic::App,
            Item::Toggle(Toggle::Debug) => Topic::Debug,
            Item::Shortcut(a) => Topic::of_scope(a.scope()),
            Item::Fixed(f) => Topic::of_scope(f.scope()),
        }
    }

    /// Shown in the settings window only in debug mode (or when searched for).
    pub fn debug_only(self) -> bool {
        false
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
            Item::Toggle(Toggle::InkFollowsText) => t("Ink follows the typed text", "Tinte folgt dem getippten Text"),
            Item::Toggle(Toggle::SmartOverflow) => t("Enter on a full page uses blank lines first", "Enter auf voller Seite nimmt zuerst leere Zeilen"),
            Item::Toggle(Toggle::NoteOrder) => t("Sort notes by dragging", "Notizen durch Ziehen sortieren"),
            Item::Toggle(Toggle::Subnotes) => t("Subnotes", "Unterseiten"),
            Item::Toggle(Toggle::RememberPlace) => t("Open notes where I left off", "Notizen dort öffnen, wo ich aufgehört habe"),
            Item::Toggle(Toggle::ShowBookmarks) => t("Show bookmarks", "Lesezeichen zeigen"),
            Item::Toggle(Toggle::BookmarksFolded) => t("Fold the bookmarks", "Lesezeichen einklappen"),
            Item::Toggle(Toggle::UsageMetrics) => t("Usage metrics", "Nutzungsstatistik"),
            Item::Toggle(Toggle::Debug) => t("Debug mode", "Debug-Modus"),
            Item::Toggle(Toggle::TouchpadZoom) => t("Zoom with the touchpad", "Mit dem Touchpad zoomen"),
            Item::Language => t("Language", "Sprache"),
            Item::NewNoteKind => t("New notes are", "Neue Notizen sind"),
            Item::NotesWidth => t("Width of the notes list", "Breite der Notizliste"),
            Item::ScrollSpeed => t("Scroll speed", "Scrollgeschwindigkeit"),
            Item::SpeedPen => t("Speed pen: thinning, smoothing, top speed, width", "Geschwindigkeitsfüller: Ausdünnen, Glättung, Höchsttempo, Stärke"),
            Item::TapDelays => t("Draw after a tap: wait for the move, rest that ends the stroke", "Nach einem Tippen zeichnen: Warten auf die Bewegung, Ruhe beendet den Strich"),
            Item::Shortcut(a) => t(a.label(), a.label_de()),
            Item::Fixed(f) => f.label(de).to_string(),
        }
    }

    /// What it does, in a sentence (English; the hover text).
    pub fn help(self) -> &'static str {
        match self {
            Item::Toggle(Toggle::SmartSync) => "On: the note is saved on its own, and changes other devices make to it are merged in. Off: manual saving, the note is written only with the Save shortcut, over whatever the file holds; earlier versions stay in the history.",
            Item::Toggle(Toggle::VimPaging) => "When not typing: h and l scroll sideways, J and K go page by page, gg to the first page and G to the last, / searches; a count goes first (4j, 22k, 5G for page 5). Ctrl+W h and Ctrl+W l move between the folders, the notes and the page; in the folder and notes lists j and k browse, h and l take a level out or in, ciw renames. Off: these keys do nothing (F2 still renames).",
            Item::Toggle(Toggle::TapDragDraw) => "Tap the touchpad, then move a finger on it soon after (half a second unless set otherwise): the pen draws without a click held down (tap-tap-drag). The stroke ends when the finger rests for a moment, at the next tap, or at a click. A tap with no move after it leaves a dot. Taps reach OneCoat only with tap-to-click on in the system's touchpad settings.",
            Item::Toggle(Toggle::GpuStrokes) => "Draw pencil strokes on the graphics card: faster when it works. If the card cannot do it, OneCoat draws them on the processor as before.",
            Item::Toggle(Toggle::FormatWholePart) => "Ctrl+B, Ctrl+I and Ctrl+Shift+U with nothing selected format the text around the caret, up to a tab or a wide space. Off: they only set how the next letters are typed. A selection is always formatted as it is.",
            Item::Toggle(Toggle::SmartOverflow) => "When Enter would push the page's last line on to the next page, blank lines below the caret on that page go first (the lowest first), so the pages after stay as they are. With no blank line below the caret, or the caret on the last line, the text goes on to the next page. Off: Enter always pushes the text on.",
            Item::Toggle(Toggle::InkFollowsText) => "When typing in OneCoat moves a line up or down (Enter, deleting lines), circles, underlines and highlights drawn on that line move with it, in the same undo step. Larger drawings and ink between lines stay. Edits on the phone do not move ink.",
            Item::Toggle(Toggle::VimEditing) => "In the text and in text boxes, Escape goes to normal mode: h j k l move the caret, commands like 5jdd, dw, ciw, yy and p work, v and V select; i, a or o write on, u undoes, Escape again stops typing.",
            Item::Toggle(Toggle::NoteOrder) => "Drag a note up or down the list. Off: the notes are listed as they were made, oldest first. The order is kept in .onecoat/note-display-order.json at the top of the vault, never in the notes.",
            Item::Toggle(Toggle::RememberPlace) => "A note opens on the page you left it on. Kept in the note as the bookmark \"Most Recent View\"; the page you last drew on is kept as \"Most Recent Edit\" (the phone lists both among its bookmarks).",
            Item::Toggle(Toggle::ShowBookmarks) => "The note's bookmarks show as page markers on the top of the page: \"Most Recent View\" (red, an eye) on the right, \"Most Recent Edit\" (blue, a pen), your own ones, and + to make a new one. A click goes to their page.",
            Item::Toggle(Toggle::BookmarksFolded) => "Only the feet of the page markers show, on the page; they still go to their page. The small v on the + marker does the same.",
            Item::Toggle(Toggle::Subnotes) => "Tab (or right-click → Make subnote) puts the picked notes under the note above them, Shift+Tab takes them back out; the triangle before a note folds its subnotes away. Kept in the same file as the order.",
            Item::Toggle(Toggle::UsageMetrics) => "Count how often each OneCoat feature is used (bold, full screen, new note …) and on which day last: no keys, no mouse positions, no names of notes, no text. Kept on this computer only (metrics.json beside settings.json); in debug mode the settings show it as a chart and export it. Helps find features few use. The Rentner's reminders of learnt shortcuts need it.",
            Item::Toggle(Toggle::Debug) => "Show status messages, and log input and frame times on the terminal.",
            Item::Toggle(Toggle::TouchpadZoom) => "Pinch or Ctrl with two fingers zooms. Off: the touchpad only scrolls; zoom with Ctrl+wheel or Ctrl+Plus/Minus.",
            Item::Language => "The language of the date under a note's name and of OneCoat's messages.",
            Item::NotesWidth => "How wide the list of notes is, in inches. Dragging its right edge changes it too; nothing else does.",
            Item::NewNoteKind => "What \"+ Add note\", Ctrl+N and A or % in the notes list make: an A4 page landscape or upright, or an infinite canvas. The others stay in the button's right-click menu.",
            Item::ScrollSpeed => "How far the wheel and the touchpad scroll the page.",
            Item::TapDelays => "For \"Draw on the touchpad after a tap\": how long after a tap a move still starts a stroke, and how long the finger may rest before the stroke ends (a touchpad does not tell when the finger lifts). Kept in settings.json.",
            Item::SpeedPen => "The pen is xnotes' speed pen: it gets thinner the faster you write. Thinning, smoothing and top speed are xnotes' own sliders (0 to 100); the sample line is written slowly at its ends and fast in the middle. Kept in settings.json; the pen's menu (C) has them too.",
            Item::Shortcut(_) => "Click the shortcut, then press the new keys (Esc keeps the old one). A key another action had moves over to it.",
            Item::Fixed(_) => "A fixed key: it cannot be changed here.",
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
        if let Item::Fixed(f) = self {
            h.push_str(" | shortcut tastenkürzel ");
            h.push_str(f.keys());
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
