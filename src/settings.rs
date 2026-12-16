// SPDX-License-Identifier: GPL-3.0-or-later
//! OneCoat's settings (Ctrl+,): the sync mode, scrolling, debug options and the keyboard
//! shortcuts, kept in `$XDG_CONFIG_HOME/onecoat/settings.json`. Unknown or broken entries fall
//! back to their defaults, so a hand-edited file never stops the app from starting.

use eframe::egui::{Key, Modifiers};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Something a shortcut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    Hand,
    Lasso,
    Text,
    InsertPicture,
    InsertPage,
    ScrollLeft,
    ScrollDown,
    ScrollUp,
    ScrollRight,
    FirstPage,
    LastPage,
    Search,
    SearchSlash,
    Undo,
    Redo,
    Save,
    Settings,
    Fullscreen,
    DeletePage,
    NewNote,
    NewFolder,
    ToggleSidebar,
    FindNotes,
    /// The open note as a PDF, pencil grain and all (INTENTIONS 96).
    ExportPdf,
    Pen,
    Pencil,
    Highlighter,
    Eraser,
    EraserHold,
    /// The pen's colours and widths (the OneNote palette and the note's own colours).
    Colors,
    Help,
    Palette,
    // Formatting while typing into the flow ([Action::in_flow]).
    Heading1,
    Heading2,
    Heading3,
    Bold,
    Italic,
    Underline,
    BulletList,
    NumberedList,
    // Shortcuts that were fixed before (owner: "make all shortcuts of onecoat variable").
    OpenVault,
    OpenNote,
    Quit,
    RedoAlt,
    PaneLeft,
    PaneRight,
    BookmarkAdd,
    PaneSwitch,
    /// Ctrl+W A then a digit: keep the split view in that desk (INTENTIONS 147).
    DeskSave,
    /// Ctrl+W then a digit: bring back that desk.
    DeskLoad,
    CommandLine,
    ScreenDown,
    ScreenUp,
    NoteStart,
    NoteEnd,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    FitWidth,
    DeleteSelection,
    Deselect,
    OtherPageDown,
    OtherPageUp,
    ListDown,
    ListUp,
    ListOut,
    ListIn,
    ListRename,
    ListRenameVim,
    ListNew,
    ListAll,
    ListDelete,
    ListIndent,
    ListOutdent,
    ListSplit,
    ListMarkSplit,
    ListMarkSelect,
    ListSelectDown,
    ListSelectUp,
    Indent,
    Outdent,
    DeleteToLineStart,
    DeleteToLineEnd,
}

impl Action {
    pub const ALL: [Action; 83] = [
        Action::Hand,
        Action::Lasso,
        Action::Text,
        Action::InsertPicture,
        Action::InsertPage,
        Action::ScrollLeft,
        Action::ScrollDown,
        Action::ScrollUp,
        Action::ScrollRight,
        Action::FirstPage,
        Action::LastPage,
        Action::Search,
        Action::SearchSlash,
        Action::Undo,
        Action::Redo,
        Action::Save,
        Action::Settings,
        Action::Fullscreen,
        Action::DeletePage,
        Action::NewNote,
        Action::NewFolder,
        Action::ToggleSidebar,
        Action::FindNotes,
        Action::ExportPdf,
        Action::Pen,
        Action::Pencil,
        Action::Highlighter,
        Action::Eraser,
        Action::EraserHold,
        Action::Colors,
        Action::Help,
        Action::Palette,
        Action::Heading1,
        Action::Heading2,
        Action::Heading3,
        Action::Bold,
        Action::Italic,
        Action::Underline,
        Action::BulletList,
        Action::NumberedList,
        Action::OpenVault,
        Action::OpenNote,
        Action::Quit,
        Action::RedoAlt,
        Action::PaneLeft,
        Action::PaneRight,
        Action::BookmarkAdd,
        Action::PaneSwitch,
        Action::DeskSave,
        Action::DeskLoad,
        Action::CommandLine,
        Action::ScreenDown,
        Action::ScreenUp,
        Action::NoteStart,
        Action::NoteEnd,
        Action::ZoomIn,
        Action::ZoomOut,
        Action::ZoomReset,
        Action::FitWidth,
        Action::DeleteSelection,
        Action::Deselect,
        Action::OtherPageDown,
        Action::OtherPageUp,
        Action::ListDown,
        Action::ListUp,
        Action::ListOut,
        Action::ListIn,
        Action::ListRename,
        Action::ListRenameVim,
        Action::ListNew,
        Action::ListAll,
        Action::ListDelete,
        Action::ListIndent,
        Action::ListOutdent,
        Action::ListSplit,
        Action::ListMarkSplit,
        Action::ListMarkSelect,
        Action::ListSelectDown,
        Action::ListSelectUp,
        Action::Indent,
        Action::Outdent,
        Action::DeleteToLineStart,
        Action::DeleteToLineEnd,
    ];

    /// Formatting the flow: these act only while typing into it (they never type themselves).
    pub fn in_flow(self) -> bool {
        matches!(
            self,
            Action::Heading1 | Action::Heading2 | Action::Heading3 | Action::Bold | Action::Italic | Action::Underline | Action::BulletList | Action::NumberedList
        )
    }

    /// Its name in settings.json.
    pub fn id(self) -> &'static str {
        match self {
            Action::Hand => "hand",
            Action::Lasso => "lasso",
            Action::Text => "text",
            Action::InsertPicture => "insert_picture",
            Action::InsertPage => "insert_page",
            Action::ScrollLeft => "scroll_left",
            Action::ScrollDown => "scroll_down",
            Action::ScrollUp => "scroll_up",
            Action::ScrollRight => "scroll_right",
            Action::FirstPage => "first_page",
            Action::LastPage => "last_page",
            Action::Search => "search",
            Action::SearchSlash => "search_alt",
            Action::Undo => "undo",
            Action::Redo => "redo",
            Action::Save => "save",
            Action::Settings => "settings",
            Action::Fullscreen => "fullscreen",
            Action::DeletePage => "delete_page",
            Action::NewNote => "new_note",
            Action::NewFolder => "new_folder",
            Action::ToggleSidebar => "toggle_sidebar",
            Action::FindNotes => "find_notes",
            Action::ExportPdf => "export_pdf",
            Action::Pen => "pen",
            Action::Pencil => "pencil",
            Action::Highlighter => "highlighter",
            Action::Eraser => "eraser",
            Action::EraserHold => "eraser_hold",
            Action::Colors => "colors",
            Action::Help => "help",
            Action::Palette => "palette",
            Action::Heading1 => "heading_1",
            Action::Heading2 => "heading_2",
            Action::Heading3 => "heading_3",
            Action::Bold => "bold",
            Action::Italic => "italic",
            Action::Underline => "underline",
            Action::BulletList => "bullet_list",
            Action::NumberedList => "numbered_list",
            Action::OpenVault => "open_vault",
            Action::OpenNote => "open_note",
            Action::Quit => "quit",
            Action::RedoAlt => "redo_alt",
            Action::PaneLeft => "pane_left",
            Action::PaneRight => "pane_right",
            Action::BookmarkAdd => "bookmark_add",
            Action::PaneSwitch => "pane_switch",
            Action::DeskSave => "desk_save",
            Action::DeskLoad => "desk_load",
            Action::CommandLine => "command_line",
            Action::ScreenDown => "screen_down",
            Action::ScreenUp => "screen_up",
            Action::NoteStart => "note_start",
            Action::NoteEnd => "note_end",
            Action::ZoomIn => "zoom_in",
            Action::ZoomOut => "zoom_out",
            Action::ZoomReset => "zoom_reset",
            Action::FitWidth => "fit_width",
            Action::DeleteSelection => "delete_selection",
            Action::Deselect => "deselect",
            Action::OtherPageDown => "other_page_down",
            Action::OtherPageUp => "other_page_up",
            Action::ListDown => "list_down",
            Action::ListUp => "list_up",
            Action::ListOut => "list_out",
            Action::ListIn => "list_in",
            Action::ListRename => "list_rename",
            Action::ListRenameVim => "list_rename_vim",
            Action::ListNew => "list_new",
            Action::ListAll => "list_all",
            Action::ListDelete => "list_delete",
            Action::ListIndent => "list_indent",
            Action::ListOutdent => "list_outdent",
            Action::ListSplit => "list_split",
            Action::ListMarkSplit => "list_mark_split",
            Action::ListMarkSelect => "list_mark_select",
            Action::ListSelectDown => "list_select_down",
            Action::ListSelectUp => "list_select_up",
            Action::Indent => "indent",
            Action::Outdent => "outdent",
            Action::DeleteToLineStart => "delete_to_line_start",
            Action::DeleteToLineEnd => "delete_to_line_end",
        }
    }

    /// Its name in the settings window.
    pub fn label(self) -> &'static str {
        match self {
            Action::Hand => "Hand tool",
            Action::Lasso => "Lasso tool",
            Action::Text => "Text tool",
            Action::InsertPicture => "Insert picture",
            Action::InsertPage => "Insert empty page",
            Action::ScrollLeft => "Scroll left",
            Action::ScrollDown => "Fit page, then next page",
            Action::ScrollUp => "Fit page, then previous page",
            Action::ScrollRight => "Scroll right",
            Action::FirstPage => "First page (g twice: gg)",
            Action::LastPage => "Last page",
            Action::Search => "Search",
            Action::SearchSlash => "Search (second key)",
            Action::Undo => "Undo",
            Action::Redo => "Redo",
            Action::Save => "Save (manual saving)",
            Action::Settings => "Settings",
            Action::Fullscreen => "Full screen",
            Action::DeletePage => "Delete the page in view",
            Action::NewNote => "Add note (the kind set under Notes)",
            Action::NewFolder => "New folder",
            Action::ToggleSidebar => "Show or hide the folder and note lists",
            Action::FindNotes => "Find notes in the vault or a folder",
            Action::ExportPdf => "Export the note as a PDF",
            Action::Pen => "Speed fountain pen",
            Action::Pencil => "Pencil",
            Action::Highlighter => "Highlighter",
            Action::Eraser => "Stroke eraser",
            Action::EraserHold => "Stroke eraser while held, then the tool before",
            Action::Colors => "Pen colours and width",
            Action::Help => "Help",
            Action::Palette => "Search settings",
            Action::Heading1 => "Heading 1 (text)",
            Action::Heading2 => "Heading 2 (text)",
            Action::Heading3 => "Heading 3 (text)",
            Action::Bold => "Bold (text)",
            Action::Italic => "Italic (text)",
            Action::Underline => "Underline (text)",
            Action::BulletList => "Bullet list (text)",
            Action::NumberedList => "Numbered list (text)",
            Action::OpenVault => "Open a vault",
            Action::OpenNote => "Open a note file",
            Action::Quit => "Quit",
            Action::RedoAlt => "Redo (also)",
            Action::PaneLeft => "One pane to the left (or to the left note beside)",
            Action::PaneRight => "One pane to the right (or to the right note beside)",
            Action::BookmarkAdd => "New page marker for the page in view (Bookmarks Add)",
            Action::PaneSwitch => "Switch the two notes side by side",
            Action::DeskSave => "Keep the split view in a desk (then a digit 0–9)",
            Action::DeskLoad => "Bring back a desk (then a digit 0–9)",
            Action::CommandLine => "The command line (the palette, with the colon typed)",
            Action::ScreenDown => "Most of a screen down (also PageDown)",
            Action::ScreenUp => "Most of a screen up (also PageUp)",
            Action::NoteStart => "To the note's start",
            Action::NoteEnd => "To the note's end",
            Action::ZoomIn => "Zoom in",
            Action::ZoomOut => "Zoom out",
            Action::ZoomReset => "Zoom to 100 %",
            Action::FitWidth => "The page in view fills the width",
            Action::DeleteSelection => "Delete the selection (also Backspace)",
            Action::Deselect => "Select nothing",
            Action::OtherPageDown => "Beside another note: page the other note down",
            Action::OtherPageUp => "Beside another note: page the other note up",
            Action::ListDown => "Next row (also ↓)",
            Action::ListUp => "Previous row (also ↑)",
            Action::ListOut => "A level out",
            Action::ListIn => "A level in, or open",
            Action::ListRename => "Rename",
            Action::ListRenameVim => "Rename (vim)",
            Action::ListNew => "New note (also %)",
            Action::ListAll => "Pick every note",
            Action::ListDelete => "Delete the picked notes",
            Action::ListIndent => "Make subnotes (with Subnotes on)",
            Action::ListOutdent => "Take subnotes out (with Subnotes on)",
            Action::ListSplit => "Open the note beside the one shown (left); :q closes it",
            Action::ListMarkSplit => "Mark the note for the split view: first right, then left; again unmarks",
            Action::ListMarkSelect => "Mark the note for selection, or unmark it",
            Action::ListSelectDown => "Select the notes below too",
            Action::ListSelectUp => "Select the notes above too",
            Action::Indent => "Indent",
            Action::Outdent => "Outdent",
            Action::DeleteToLineStart => "Delete to the line's start",
            Action::DeleteToLineEnd => "Delete to the line's end",
        }
    }

    /// Its name in German (the tutorial, the printed sheet).
    pub fn label_de(self) -> &'static str {
        match self {
            Action::Hand => "Hand",
            Action::Lasso => "Lasso",
            Action::Text => "Text schreiben",
            Action::InsertPicture => "Bild einfügen",
            Action::InsertPage => "Leere Seite einfügen",
            Action::ScrollLeft => "Nach links",
            Action::ScrollDown => "Seite einpassen, dann nächste Seite",
            Action::ScrollUp => "Seite einpassen, dann vorige Seite",
            Action::ScrollRight => "Nach rechts",
            Action::FirstPage => "Erste Seite (zweimal g: gg)",
            Action::LastPage => "Letzte Seite",
            Action::Search => "Suchen",
            Action::SearchSlash => "Suchen (zweite Taste)",
            Action::Undo => "Rückgängig",
            Action::Redo => "Wiederholen",
            Action::Save => "Speichern (von Hand)",
            Action::Settings => "Einstellungen",
            Action::Fullscreen => "Vollbild",
            Action::DeletePage => "Seite löschen",
            Action::NewNote => "Notiz hinzufügen",
            Action::NewFolder => "Neuer Ordner",
            Action::ToggleSidebar => "Ordner- und Notizliste ein/aus",
            Action::FindNotes => "Notizen finden",
            Action::ExportPdf => "Notiz als PDF exportieren",
            Action::Pen => "Speed-Füller",
            Action::Pencil => "Bleistift",
            Action::Highlighter => "Textmarker",
            Action::Eraser => "Radierer",
            Action::EraserHold => "Radierer, solange gedrückt, dann das Werkzeug davor",
            Action::Colors => "Stiftfarben und Stärke",
            Action::Help => "Hilfe",
            Action::Palette => "Einstellungen suchen",
            Action::Heading1 => "Überschrift 1",
            Action::Heading2 => "Überschrift 2",
            Action::Heading3 => "Überschrift 3",
            Action::Bold => "Fett",
            Action::Italic => "Kursiv",
            Action::Underline => "Unterstrichen",
            Action::BulletList => "Aufzählung (Punkte)",
            Action::NumberedList => "Nummerierte Liste",
            Action::OpenVault => "Tresor öffnen",
            Action::OpenNote => "Notizdatei öffnen",
            Action::Quit => "Beenden",
            Action::RedoAlt => "Wiederholen (auch)",
            Action::PaneLeft => "Ein Bereich nach links (oder zur linken Notiz daneben)",
            Action::PaneRight => "Ein Bereich nach rechts (oder zur rechten Notiz daneben)",
            Action::BookmarkAdd => "Neues Seitenlesezeichen für die gezeigte Seite",
            Action::PaneSwitch => "Die beiden Notizen nebeneinander tauschen",
            Action::DeskSave => "Die geteilte Ansicht in einem Schreibtisch ablegen (dann eine Ziffer 0–9)",
            Action::DeskLoad => "Einen Schreibtisch zurückholen (dann eine Ziffer 0–9)",
            Action::CommandLine => "Die Befehlszeile (die Palette, mit dem Doppelpunkt)",
            Action::ScreenDown => "Fast eine Bildschirmhöhe hinunter (auch Bild ab)",
            Action::ScreenUp => "Fast eine Bildschirmhöhe hinauf (auch Bild auf)",
            Action::NoteStart => "Zum Anfang der Notiz",
            Action::NoteEnd => "Zum Ende der Notiz",
            Action::ZoomIn => "Vergrößern",
            Action::ZoomOut => "Verkleinern",
            Action::ZoomReset => "Auf 100 % zoomen",
            Action::FitWidth => "Die Seite im Blick füllt die Breite",
            Action::DeleteSelection => "Die Auswahl löschen (auch Rücktaste)",
            Action::Deselect => "Nichts auswählen",
            Action::OtherPageDown => "Neben einer anderen Notiz: die andere Notiz weiterblättern",
            Action::OtherPageUp => "Neben einer anderen Notiz: die andere Notiz zurückblättern",
            Action::ListDown => "Nächste Zeile (auch ↓)",
            Action::ListUp => "Vorige Zeile (auch ↑)",
            Action::ListOut => "Eine Ebene hinaus",
            Action::ListIn => "Eine Ebene hinein oder öffnen",
            Action::ListRename => "Umbenennen",
            Action::ListRenameVim => "Umbenennen (vim)",
            Action::ListNew => "Neue Notiz (auch %)",
            Action::ListAll => "Alle Notizen wählen",
            Action::ListDelete => "Die gewählten Notizen löschen",
            Action::ListIndent => "Zu Unterseiten machen (mit Unterseiten an)",
            Action::ListOutdent => "Unterseiten herausnehmen (mit Unterseiten an)",
            Action::ListSplit => "Die Notiz neben der gezeigten öffnen (links); :q schließt sie",
            Action::ListMarkSplit => "Die Notiz für die geteilte Ansicht markieren: erst rechts, dann links; nochmal hebt auf",
            Action::ListMarkSelect => "Die Notiz zur Auswahl markieren oder die Markierung aufheben",
            Action::ListSelectDown => "Auch die Notizen darunter auswählen",
            Action::ListSelectUp => "Auch die Notizen darüber auswählen",
            Action::Indent => "Einrücken",
            Action::Outdent => "Ausrücken",
            Action::DeleteToLineStart => "Bis zum Zeilenanfang löschen",
            Action::DeleteToLineEnd => "Bis zum Zeilenende löschen",
        }
    }

    pub fn default_binding(self) -> Binding {
        let k = |key| Binding { key, ctrl: false, shift: false, alt: false, pre: [None, None] };
        let ctrl = |key| Binding { key, ctrl: true, shift: false, alt: false, pre: [None, None] };
        match self {
            Action::Hand => k(Key::V),
            Action::Lasso => k(Key::S),
            Action::Text => k(Key::T),
            Action::InsertPicture => k(Key::I),
            Action::InsertPage => Binding { key: Key::I, ctrl: false, shift: true, alt: false, pre: [None, None] },
            Action::ScrollLeft => k(Key::H),
            Action::ScrollDown => k(Key::J),
            Action::ScrollUp => k(Key::K),
            Action::ScrollRight => k(Key::L),
            Action::FirstPage => k(Key::G),
            Action::LastPage => Binding { key: Key::G, ctrl: false, shift: true, alt: false, pre: [None, None] },
            Action::Search => ctrl(Key::F),
            Action::SearchSlash => k(Key::Slash),
            Action::Undo => ctrl(Key::Z),
            Action::Redo => ctrl(Key::Y),
            Action::Save => ctrl(Key::S),
            Action::Settings => ctrl(Key::Comma),
            Action::Fullscreen => k(Key::F11),
            Action::DeletePage => Binding { key: Key::D, ctrl: false, shift: true, alt: false, pre: [None, None] },
            Action::NewNote => ctrl(Key::N),
            Action::NewFolder => Binding { key: Key::N, ctrl: true, shift: true, alt: false, pre: [None, None] },
            Action::ToggleSidebar => Binding { key: Key::B, ctrl: true, shift: true, alt: false, pre: [None, None] },
            Action::FindNotes => Binding { key: Key::F, ctrl: true, shift: true, alt: false, pre: [None, None] },
            Action::ExportPdf => ctrl(Key::E),
            Action::Pen => k(Key::P),
            Action::Pencil => Binding { key: Key::P, ctrl: false, shift: true, alt: false, pre: [None, None] },
            Action::Highlighter => Binding { key: Key::H, ctrl: false, shift: true, alt: false, pre: [None, None] },
            Action::Eraser => k(Key::E),
            Action::EraserHold => Binding::parse("Shift+E").expect("Shift+E"),
            Action::Colors => k(Key::C),
            Action::Help => k(Key::F1),
            Action::Palette => ctrl(Key::P),
            Action::Heading1 => ctrl(Key::Num1),
            Action::Heading2 => ctrl(Key::Num2),
            Action::Heading3 => ctrl(Key::Num3),
            Action::Bold => ctrl(Key::B),
            Action::Italic => ctrl(Key::I),
            Action::Underline => Binding { key: Key::U, ctrl: true, shift: true, alt: false, pre: [None, None] },
            Action::BulletList => ctrl(Key::Period),
            Action::NumberedList => ctrl(Key::Slash),
            Action::OpenVault => Binding::parse("Ctrl+O").expect("Ctrl+O"),
            Action::OpenNote => Binding::parse("Ctrl+Shift+O").expect("Ctrl+Shift+O"),
            Action::Quit => Binding::parse("Ctrl+Q").expect("Ctrl+Q"),
            Action::RedoAlt => Binding::parse("Ctrl+Shift+Z").expect("Ctrl+Shift+Z"),
            Action::PaneLeft => Binding::parse("Ctrl+W H").expect("Ctrl+W H"),
            Action::PaneRight => Binding::parse("Ctrl+W L").expect("Ctrl+W L"),
            Action::BookmarkAdd => Binding::parse("Ctrl+B A").expect("Ctrl+B A"),
            Action::PaneSwitch => Binding::parse("Ctrl+W S").expect("Ctrl+W S"),
            Action::DeskSave => Binding::parse("Ctrl+W A").expect("Ctrl+W A"),
            Action::DeskLoad => Binding::parse("Ctrl+W").expect("Ctrl+W"),
            Action::CommandLine => Binding::parse(":").expect(":"),
            Action::ScreenDown => Binding::parse("Space").expect("Space"),
            Action::ScreenUp => Binding::parse("Shift+Space").expect("Shift+Space"),
            Action::NoteStart => Binding::parse("Home").expect("Home"),
            Action::NoteEnd => Binding::parse("End").expect("End"),
            Action::ZoomIn => Binding::parse("Ctrl++").expect("Ctrl++"),
            Action::ZoomOut => Binding::parse("Ctrl+-").expect("Ctrl+-"),
            Action::ZoomReset => Binding::parse("Ctrl+0").expect("Ctrl+0"),
            Action::FitWidth => Binding::parse("Ctrl+Shift++").expect("Ctrl+Shift++"),
            Action::DeleteSelection => Binding::parse("Delete").expect("Delete"),
            Action::Deselect => Binding::parse("Escape").expect("Escape"),
            Action::OtherPageDown => Binding::parse("Shift+J").expect("Shift+J"),
            Action::OtherPageUp => Binding::parse("Shift+K").expect("Shift+K"),
            Action::ListDown => Binding::parse("J").expect("J"),
            Action::ListUp => Binding::parse("K").expect("K"),
            Action::ListOut => Binding::parse("H").expect("H"),
            Action::ListIn => Binding::parse("L").expect("L"),
            Action::ListRename => Binding::parse("F2").expect("F2"),
            Action::ListRenameVim => Binding::parse("C I W").expect("C I W"),
            Action::ListNew => Binding::parse("A").expect("A"),
            Action::ListAll => Binding::parse("Ctrl+A").expect("Ctrl+A"),
            Action::ListDelete => Binding::parse("Delete").expect("Delete"),
            Action::ListIndent => Binding::parse("Tab").expect("Tab"),
            Action::ListOutdent => Binding::parse("Shift+Tab").expect("Shift+Tab"),
            Action::ListSplit => Binding::parse("V").expect("V"),
            Action::ListMarkSplit => Binding::parse("S").expect("S"),
            Action::ListMarkSelect => Binding::parse("M S").expect("M S"),
            Action::ListSelectDown => Binding::parse("Shift+J").expect("Shift+J"),
            Action::ListSelectUp => Binding::parse("Shift+K").expect("Shift+K"),
            Action::Indent => Binding::parse("Tab").expect("Tab"),
            Action::Outdent => Binding::parse("Shift+Tab").expect("Shift+Tab"),
            Action::DeleteToLineStart => Binding::parse("Ctrl+U").expect("Ctrl+U"),
            Action::DeleteToLineEnd => Binding::parse("Ctrl+K").expect("Ctrl+K"),
        }
    }

    /// Vim's keys on the page (h j k l, /), switched off together with "vim_paging".
    pub fn is_vim(self) -> bool {
        matches!(self, Action::ScrollLeft | Action::ScrollDown | Action::ScrollUp | Action::ScrollRight | Action::FirstPage | Action::LastPage | Action::SearchSlash)
            || matches!(self, Action::PaneLeft | Action::PaneRight | Action::PaneSwitch | Action::CommandLine | Action::ListDown | Action::ListUp | Action::ListOut | Action::ListIn | Action::ListRenameVim | Action::ListSplit | Action::ListMarkSplit | Action::ListMarkSelect | Action::ListSelectDown | Action::ListSelectUp)
    }

    /// The modes it works in (INTENTIONS 110): on the page only in paging mode, the text's
    /// formatting only while typing, the rest everywhere.
    pub fn scope(self) -> crate::modes::Scope {
        use crate::modes::Scope;
        match self {
            Action::Hand | Action::Lasso | Action::Text | Action::Pen | Action::Pencil | Action::Highlighter | Action::Eraser | Action::EraserHold | Action::Colors => Scope::Page,
            Action::InsertPicture | Action::InsertPage | Action::DeletePage => Scope::Page,
            Action::ScrollLeft | Action::ScrollDown | Action::ScrollUp | Action::ScrollRight | Action::FirstPage | Action::LastPage | Action::SearchSlash => Scope::Page,
            Action::OpenVault | Action::OpenNote | Action::Quit | Action::RedoAlt => Scope::Everywhere,
            Action::PaneLeft | Action::PaneRight | Action::PaneSwitch | Action::BookmarkAdd | Action::CommandLine | Action::DeskSave | Action::DeskLoad => Scope::Panes,
            Action::ScreenDown | Action::ScreenUp | Action::NoteStart | Action::NoteEnd | Action::ZoomIn | Action::ZoomOut | Action::ZoomReset | Action::FitWidth | Action::DeleteSelection | Action::Deselect | Action::OtherPageDown | Action::OtherPageUp => Scope::Page,
            Action::ListDown | Action::ListUp | Action::ListOut | Action::ListIn | Action::ListRename | Action::ListRenameVim | Action::ListNew | Action::ListAll | Action::ListDelete | Action::ListIndent | Action::ListOutdent | Action::ListSplit | Action::ListMarkSplit | Action::ListMarkSelect | Action::ListSelectDown | Action::ListSelectUp => Scope::Lists,
            Action::Indent | Action::Outdent | Action::DeleteToLineStart | Action::DeleteToLineEnd => Scope::Typing,
            a if a.in_flow() => Scope::Typing,
            _ => Scope::Everywhere,
        }
    }

    /// Whether the window's shortcut dispatcher runs it; the others are read where they act
    /// (the lists, the page view, the chords, the text) with [crate::keyseq].
    pub fn dispatched(self) -> bool {
        !matches!(self, Action::OpenVault | Action::OpenNote | Action::Quit | Action::RedoAlt | Action::PaneLeft | Action::PaneRight | Action::PaneSwitch | Action::DeskSave | Action::DeskLoad | Action::BookmarkAdd | Action::CommandLine | Action::ScreenDown | Action::ScreenUp | Action::NoteStart | Action::NoteEnd | Action::ZoomIn | Action::ZoomOut | Action::ZoomReset | Action::FitWidth | Action::DeleteSelection | Action::Deselect | Action::OtherPageDown | Action::OtherPageUp | Action::ListDown | Action::ListUp | Action::ListOut | Action::ListIn | Action::ListRename | Action::ListRenameVim | Action::ListNew | Action::ListAll | Action::ListDelete | Action::ListIndent | Action::ListOutdent | Action::ListSplit | Action::ListMarkSplit | Action::ListMarkSelect | Action::ListSelectDown | Action::ListSelectUp | Action::Indent | Action::Outdent | Action::DeleteToLineStart | Action::DeleteToLineEnd)
    }

    /// A shortcut that a digit 0–9 finishes (the desks): its binding is the presses before it.
    pub fn takes_digit(self) -> bool {
        matches!(self, Action::DeskSave | Action::DeskLoad)
    }

    /// Whether [self] and [other] can work at the same moment, so they must not share a key.
    pub fn meets(self, other: Action) -> bool {
        crate::modes::meet(self.scope(), other.scope())
    }

    pub fn from_id(s: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|a| a.id() == s)
    }
}

/// A key that acts when pressed twice in a row, as vim's `gg` (INTENTIONS 104): any other key
/// between starts over; no time limit, as in vim.
#[derive(Debug, Clone, Copy, Default)]
pub struct PressedTwice {
    armed: bool,
}

impl PressedTwice {
    /// A key press: [this] whether it is the key. True on its second press in a row.
    pub fn press(&mut self, this: bool) -> bool {
        let fire = this && self.armed;
        self.armed = this && !fire;
        fire
    }
}

/// Digits typed before a vim page key: its count, as 4j or 22G (INTENTIONS 106).
#[derive(Debug, Clone, Copy, Default)]
pub struct Count {
    n: Option<u32>,
}

impl Count {
    /// A digit typed; false when it makes no count (a 0 first).
    pub fn digit(&mut self, d: u32) -> bool {
        if d == 0 && self.n.is_none() {
            return false;
        }
        self.n = Some((self.n.unwrap_or(0) * 10 + d).min(9999));
        true
    }

    /// The count, used up.
    pub fn take(&mut self) -> Option<u32> {
        self.n.take()
    }

    pub fn peek(&self) -> Option<u32> {
        self.n
    }

    pub fn clear(&mut self) {
        self.n = None;
    }
}

/// How wide the notes list can be, in points (96 to an inch): 1.5 to 8 inches.
pub const NOTES_WIDTH_RANGE: std::ops::RangeInclusive<f32> = 144.0..=768.0;

/// What a new note is: "+ Add note", Ctrl+N, and A or % in the notes list make this kind
/// (INTENTIONS 93). The others stay in the button's right-click menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// One A4 page, landscape.
    Landscape,
    /// One A4 page, upright.
    Upright,
    /// An infinite canvas (no typed text).
    Canvas,
}

impl NoteKind {
    pub const ALL: [NoteKind; 3] = [NoteKind::Landscape, NoteKind::Upright, NoteKind::Canvas];

    pub fn id(self) -> &'static str {
        match self {
            NoteKind::Landscape => "a4_landscape",
            NoteKind::Upright => "a4_upright",
            NoteKind::Canvas => "canvas",
        }
    }

    pub fn from_id(s: &str) -> Option<NoteKind> {
        NoteKind::ALL.into_iter().find(|k| k.id() == s)
    }

    pub fn label(self, german: bool) -> &'static str {
        match (self, german) {
            (NoteKind::Landscape, false) => "A4 landscape",
            (NoteKind::Landscape, true) => "A4 quer",
            (NoteKind::Upright, false) => "A4 upright",
            (NoteKind::Upright, true) => "A4 hochkant",
            (NoteKind::Canvas, false) => "Canvas",
            (NoteKind::Canvas, true) => "Leinwand",
        }
    }
}

/// One key press with the modifiers held for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Press {
    pub fn label(&self) -> String {
        Binding { key: self.key, ctrl: self.ctrl, shift: self.shift, alt: self.alt, pre: [None, None] }.label()
    }

    /// Whether [key] pressed with [m] is this press (modifiers exactly, but see [symbol]).
    pub fn matches(&self, key: Key, m: Modifiers) -> bool {
        let ctrl = m.ctrl || m.command || m.mac_cmd;
        key == self.key && ctrl == self.ctrl && m.alt == self.alt && (m.shift == self.shift || (!self.shift && symbol(key)))
    }

    pub fn from_press(key: Key, m: Modifiers) -> Press {
        Press { key, ctrl: m.ctrl || m.command || m.mac_cmd, shift: m.shift, alt: m.alt }
    }
}

/// A key with the modifiers that must be held with it (Ctrl stands for Cmd on a Mac), after up
/// to two earlier presses [pre] (a sequence: "Ctrl+W H", "C I W"). [key], [ctrl], [shift] and
/// [alt] are the last press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub pre: [Option<Press>; 2],
}

/// Keys typed with Shift on some keyboards ("/" is Shift+7 on a German one): Shift does not
/// count for them unless the binding asks for it.
fn symbol(key: Key) -> bool {
    let s = key.symbol_or_name();
    let mut c = s.chars();
    matches!((c.next(), c.next()), (Some(ch), None) if !ch.is_alphanumeric()) && !matches!(key, Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight)
}

impl Binding {
    /// "Ctrl+Shift+I", "J", "/", "Ctrl+,"; a sequence of up to three presses with spaces
    /// between them: "Ctrl+W H", "C I W".
    pub fn parse(s: &str) -> Option<Binding> {
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.len() > 1 {
            let presses = parts.iter().map(|p| Binding::parse_one(p).map(|b| b.last())).collect::<Option<Vec<Press>>>()?;
            return Binding::from_presses(&presses);
        }
        Binding::parse_one(s)
    }

    /// A sequence of 1 to 3 presses.
    pub fn from_presses(p: &[Press]) -> Option<Binding> {
        let (last, pre) = p.split_last()?;
        if pre.len() > 2 {
            return None;
        }
        let mut b = Binding { key: last.key, ctrl: last.ctrl, shift: last.shift, alt: last.alt, pre: [None, None] };
        for (k, x) in pre.iter().enumerate() {
            b.pre[k] = Some(*x);
        }
        Some(b)
    }

    /// Its presses in order (the last is [Self::key] with its modifiers).
    pub fn presses(&self) -> Vec<Press> {
        self.pre.iter().flatten().copied().chain(std::iter::once(self.last())).collect()
    }

    /// The last press.
    pub fn last(&self) -> Press {
        Press { key: self.key, ctrl: self.ctrl, shift: self.shift, alt: self.alt }
    }

    /// Whether it takes more than one press.
    pub fn is_sequence(&self) -> bool {
        self.pre[0].is_some()
    }

    fn parse_one(s: &str) -> Option<Binding> {
        let s = s.trim();
        // The key is after the last "+", unless the key itself is "+".
        let (mods, key) = match s.strip_suffix("++") {
            Some(m) => (m, "+"),
            None => match s.rfind('+') {
                Some(i) if i + 1 < s.len() => (&s[..i], &s[i + 1..]),
                _ => ("", s),
            },
        };
        let key = Key::from_name(key.trim())?;
        let mut b = Binding { key, ctrl: false, shift: false, alt: false, pre: [None, None] };
        for m in mods.split('+').map(str::trim).filter(|m| !m.is_empty()) {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmd" | "command" => b.ctrl = true,
                "shift" => b.shift = true,
                "alt" | "option" => b.alt = true,
                _ => return None,
            }
        }
        Some(b)
    }

    pub fn label(&self) -> String {
        let mut s: String = self.pre.iter().flatten().map(|p| p.label() + " ").collect();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        // The window's font has no arrow glyphs: arrows by name.
        let arrow = matches!(self.key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown);
        s.push_str(if arrow { self.key.name().trim_start_matches("Arrow") } else { self.key.symbol_or_name() });
        s
    }

    /// Whether [key] pressed with [m] is this binding (modifiers exactly, but see [symbol]).
    /// A sequence never matches one press (see [crate::keyseq]).
    pub fn matches(&self, key: Key, m: Modifiers) -> bool {
        let ctrl = m.ctrl || m.command || m.mac_cmd;
        !self.is_sequence() && key == self.key && ctrl == self.ctrl && m.alt == self.alt && (m.shift == self.shift || (!self.shift && symbol(key)))
    }

    /// From a key press, for "press the new shortcut". Plain modifier keys give None.
    pub fn from_press(key: Key, m: Modifiers) -> Binding {
        Binding { key, ctrl: m.ctrl || m.command || m.mac_cmd, shift: m.shift, alt: m.alt, pre: [None, None] }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Smart sync (merging changes from other devices, saving on its own) or manual saving.
    pub smart_sync: bool,
    /// This device's name for the lineage file in the vault (md/sync_concept.md §5.4): random
    /// hex, made once by [Settings::name_device]; never the user's name or address.
    pub device: String,
    /// The user's own names for other OneCoats of the tribe ("Tom" for Wandering Wombat), by
    /// device id (INTENTIONS 178). Kept only here, never written to the vault.
    pub aliases: BTreeMap<String, String>,
    /// Wheel, touchpad and keys scroll this many times as far.
    pub scroll_speed: f32,
    /// The pen (xnotes' Speed pen): its thinning, smoothing and top speed, as in xnotes' pen menu.
    pub speed_pen: crate::draw::SpeedPen,
    /// The pen's width, kept between runs.
    pub pen_width: f64,
    /// Debug mode: status messages, hover help on buttons and notes, and the input is logged on
    /// the terminal.
    pub debug: bool,
    /// Zooming with the touchpad (pinch, Ctrl+two fingers). Off by default (INTENTIONS 112).
    pub touchpad_zoom: bool,
    /// Strokes on a line of typed text move with it when an edit here moves it (INTENTIONS 122).
    pub ink_follows_text: bool,
    /// The stroke-text overlap handler's clearance: how far drawings keep from the text, in mm
    /// (negative: they may come that far into it). md/stroke-text-overlap.md.
    pub drawing_clearance_mm: f32,
    /// Debug mode only: frame the detected drawings and their keep-out zones on the page.
    pub show_drawings: bool,
    /// Debug mode only: link each text mark to the character it follows, and frame the ink the
    /// text may come back into (INTENTIONS 174).
    pub show_parents: bool,
    /// Enter on a full page eats blank lines below the caret before text overflows (INTENTIONS 123).
    pub smart_overflow: bool,
    /// On a touchpad, a tap then a move draws, no button held (INTENTIONS 102). Off by default.
    pub tap_drag_draw: bool,
    /// How long after a tap a move still draws, in ms (owner: "make both tap-draw delays adjustable").
    pub tap_arm_ms: f64,
    /// How long the pointer may rest before the tap-drawn stroke ends, in ms.
    pub tap_pause_ms: f64,
    /// Draw strokes on the graphics card where it can (pencil first). Off by default: the card's
    /// driver may not support it. Anything that fails on the card falls back to the processor.
    pub gpu_strokes: bool,
    /// Ctrl+B, Ctrl+I and Ctrl+Shift+U with nothing selected format the part of the line around
    /// the caret (up to a tab or wide space), not only what is typed next (INTENTIONS 47).
    pub format_whole_part: bool,
    /// The language dates are written in; the system's until chosen.
    pub language: crate::when::Language,
    /// What a new note is (INTENTIONS 93).
    pub new_note: NoteKind,
    /// The notes list's width in points; dragged or set with the slider (INTENTIONS 94).
    pub notes_width: f32,
    /// The profile chosen in the customize mode ("Neu hier"): an id of [crate::profile::PROFILES].
    pub profile: Option<String>,
    /// A tutorial left before its end: the profile's id and the step to go on at.
    pub tutorial: Option<(String, usize)>,
    /// Vim keys while typing in the flow and in text boxes (INTENTIONS 64): Escape to normal
    /// mode, then hjkl, 5jdd and the like. The Developer's preset turns it on.
    pub vim_editing: bool,
    /// Vim keys on the page, not typing: h j k l (J and K page by page) and / ([Action::is_vim]).
    pub vim_paging: bool,
    /// The notes list in the order notes were dragged into (else: as made), and with subnotes
    /// (INTENTIONS 66). Off by default; the Winlover's preset turns both on.
    pub note_order: bool,
    pub subnotes: bool,
    /// A note opens on the page it was left on (its "Most Recent View" bookmark), and the page
    /// last drawn on is kept as "Most Recent Edit" (INTENTIONS 128).
    pub remember_place: bool,
    /// The two bookmarks show as page markers at the top of the note, clickable.
    pub show_bookmarks: bool,
    /// The page markers are folded down to their feet on the page (INTENTIONS 128).
    pub bookmarks_folded: bool,
    /// Count how often each OneCoat event is used ([crate::metrics]). On by default (only
    /// counts, see INTENTIONS 77); the Rentner's reminders need it.
    pub usage_metrics: bool,
    keys: BTreeMap<Action, Binding>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            smart_sync: true,
            device: String::new(),
            aliases: BTreeMap::new(),
            scroll_speed: 1.0,
            speed_pen: crate::draw::SpeedPen::default(),
            pen_width: 3.0,
            debug: false,
            touchpad_zoom: false,
            ink_follows_text: true,
            drawing_clearance_mm: 2.0,
            show_drawings: false,
            show_parents: false,
            smart_overflow: true,
            tap_drag_draw: false,
            tap_arm_ms: crate::tapdraw::ARM_MS,
            tap_pause_ms: crate::tapdraw::PAUSE_MS,
            gpu_strokes: false,
            format_whole_part: true,
            language: crate::when::Language::system(),
            new_note: NoteKind::Upright,
            notes_width: 2.8 * 96.0,
            profile: None,
            tutorial: None,
            // As the developer's profile, the default one (INTENTIONS 85).
            vim_editing: true,
            vim_paging: true,
            note_order: false,
            subnotes: false,
            remember_place: true,
            show_bookmarks: false,
            bookmarks_folded: false,
            usage_metrics: true,
            keys: Action::ALL.iter().map(|a| (*a, a.default_binding())).collect(),
        }
    }
}

/// The scroll speed's range (owner: "currently maximum is 4x please make it 10").
/// The range of [Settings::drawing_clearance_mm].
pub const CLEARANCE_RANGE: std::ops::RangeInclusive<f32> = -2.0..=10.0;
pub const SPEED_RANGE: std::ops::RangeInclusive<f32> = 0.25..=10.0;
/// The range of both tap-draw delays (ms).
pub const TAP_DELAY_RANGE: std::ops::RangeInclusive<f64> = 100.0..=3000.0;

impl Settings {
    /// How long the pointer must rest on a button or note before its hover help opens, in
    /// seconds. Only debug mode shows hover help (INTENTIONS 177); otherwise the delay is so long
    /// that it never opens.
    pub fn tooltip_delay(&self) -> f32 {
        if self.debug { 0.5 } else { 1.0e9 }
    }

    pub fn default_file() -> Option<PathBuf> {
        crate::recent::Recent::default_file().map(|f| f.with_file_name("settings.json"))
    }

    pub fn binding(&self, a: Action) -> Binding {
        self.keys.get(&a).copied().unwrap_or_else(|| a.default_binding())
    }

    /// Give [a] the shortcut [b]. An action that had [b] before gets [a]'s old shortcut instead
    /// (they swap), and is returned.
    pub fn set_binding(&mut self, a: Action, b: Binding) -> Option<Action> {
        let old = self.binding(a);
        let other = Action::ALL.into_iter().find(|x| *x != a && x.meets(a) && self.binding(*x) == b);
        if let Some(o) = other {
            self.keys.insert(o, old);
        }
        self.keys.insert(a, b);
        other
    }

    /// [actions] with their shortcuts, for [crate::keyseq::Sequencer::feed].
    pub fn live(&self, actions: &[Action]) -> Vec<(Action, Binding)> {
        actions.iter().filter(|a| self.vim_paging || !a.is_vim()).map(|a| (*a, self.binding(*a))).collect()
    }

    /// Whether the one-press shortcut of [a] is [key] with [m] (vim's keys only when on).
    pub fn pressed(&self, a: Action, key: Key, m: Modifiers) -> bool {
        (self.vim_paging || !a.is_vim()) && self.binding(a).matches(key, m)
    }

    pub fn reset_keys(&mut self) {
        self.keys = Action::ALL.iter().map(|a| (*a, a.default_binding())).collect();
    }

    /// The action [key] with [m] triggers, if any (flow formatting included; the window runs
    /// those only while typing into the flow).
    pub fn action_for(&self, key: Key, m: Modifiers) -> Option<Action> {
        // A binding with more modifiers wins ("Shift+I" over "I"). Vim's page keys only when on.
        let mut hits: Vec<(Action, Binding)> = Action::ALL.into_iter().filter(|a| a.dispatched() && (self.vim_paging || !a.is_vim())).map(|a| (a, self.binding(a))).filter(|(_, b)| b.matches(key, m)).collect();
        hits.sort_by_key(|(_, b)| std::cmp::Reverse(b.ctrl as u8 + b.shift as u8 + b.alt as u8));
        hits.first().map(|(a, _)| *a)
    }

    /// The flow formatting [key] with [m] asks for, if any ([Action::in_flow]).
    pub fn flow_action_for(&self, key: Key, m: Modifiers) -> Option<Action> {
        let mut hits: Vec<(Action, Binding)> = Action::ALL.into_iter().filter(|a| a.in_flow()).map(|a| (a, self.binding(a))).filter(|(_, b)| b.matches(key, m)).collect();
        hits.sort_by_key(|(_, b)| std::cmp::Reverse(b.ctrl as u8 + b.shift as u8 + b.alt as u8));
        hits.first().map(|(a, _)| *a)
    }

    pub fn to_json(&self) -> Value {
        let keys: Map<String, Value> = self.keys.iter().map(|(a, b)| (a.id().to_string(), json!(b.label()))).collect();
        json!({
            "version": 1,
            "smart_sync": self.smart_sync,
            "device": self.device,
            "aliases": self.aliases,
            "scroll_speed": self.scroll_speed,
            // xnotes' names for a tool's settings (Settings.toolConfigJson).
            "speed_pen": {
                "base_width": self.pen_width,
                "speed_strength": self.speed_pen.strength,
                "speed_smoothing": self.speed_pen.smoothing,
                "speed_top": self.speed_pen.top,
            },
            "debug": self.debug,
            "language": self.language.id(),
            "new_note_kind": self.new_note.id(),
            "notes_width": self.notes_width,
            "touchpad_zoom": self.touchpad_zoom,
            "ink_follows_text": self.ink_follows_text,
            "drawing_clearance_mm": self.drawing_clearance_mm,
            "show_drawings": self.show_drawings,
            "show_parents": self.show_parents,
            "smart_overflow": self.smart_overflow,
            "tap_drag_draw": self.tap_drag_draw,
            "tap_arm_ms": self.tap_arm_ms,
            "tap_pause_ms": self.tap_pause_ms,
            "gpu_strokes": self.gpu_strokes,
            "format_whole_part": self.format_whole_part,
            "profile": self.profile,
            "tutorial": self.tutorial.as_ref().map(|(p, n)| json!({"profile": p, "step": n})),
            "vim_editing": self.vim_editing,
            "vim_paging": self.vim_paging,
            "note_order": self.note_order,
            "subnotes": self.subnotes,
            "remember_place": self.remember_place,
            "show_bookmarks": self.show_bookmarks,
            "bookmarks_folded": self.bookmarks_folded,
            "usage_metrics": self.usage_metrics,
            "shortcuts": keys,
        })
    }

    /// Settings from JSON; anything missing or broken keeps its default.
    pub fn from_json(v: &Value) -> Settings {
        let mut s = Settings::default();
        let f = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
        if let Some(b) = v.get("smart_sync").and_then(Value::as_bool) {
            s.smart_sync = b;
        }
        if let Some(d) = v.get("device").and_then(Value::as_str) {
            s.device = d.to_string();
        }
        if let Some(m) = v.get("aliases").and_then(Value::as_object) {
            s.aliases = m
                .iter()
                .filter_map(|(id, a)| Some((id.clone(), a.as_str()?.trim().to_string())))
                .filter(|(_, a)| !a.is_empty())
                .collect();
        }
        if let Some(b) = v.get("debug").and_then(Value::as_bool) {
            s.debug = b;
        }
        if let Some(b) = v.get("touchpad_zoom").and_then(Value::as_bool) {
            s.touchpad_zoom = b;
        }
        if let Some(b) = v.get("ink_follows_text").and_then(Value::as_bool) {
            s.ink_follows_text = b;
        }
        if let Some(b) = v.get("show_drawings").and_then(Value::as_bool) {
            s.show_drawings = b;
        }
        if let Some(b) = v.get("show_parents").and_then(Value::as_bool) {
            s.show_parents = b;
        }
        if let Some(b) = v.get("smart_overflow").and_then(Value::as_bool) {
            s.smart_overflow = b;
        }
        if let Some(b) = v.get("tap_drag_draw").and_then(Value::as_bool) {
            s.tap_drag_draw = b;
        }
        if let Some(b) = v.get("gpu_strokes").and_then(Value::as_bool) {
            s.gpu_strokes = b;
        }
        if let Some(b) = v.get("format_whole_part").and_then(Value::as_bool) {
            s.format_whole_part = b;
        }
        if let Some(b) = v.get("vim_editing").and_then(Value::as_bool) {
            s.vim_editing = b;
        }
        if let Some(b) = v.get("vim_paging").and_then(Value::as_bool) {
            s.vim_paging = b;
        }
        if let Some(b) = v.get("note_order").and_then(Value::as_bool) {
            s.note_order = b;
        }
        if let Some(b) = v.get("subnotes").and_then(Value::as_bool) {
            s.subnotes = b;
        }
        if let Some(b) = v.get("remember_place").and_then(Value::as_bool) {
            s.remember_place = b;
        }
        if let Some(b) = v.get("bookmarks_folded").and_then(Value::as_bool) {
            s.bookmarks_folded = b;
        }
        if let Some(b) = v.get("show_bookmarks").and_then(Value::as_bool) {
            s.show_bookmarks = b;
        }
        if let Some(b) = v.get("usage_metrics").and_then(Value::as_bool) {
            s.usage_metrics = b;
        }
        s.profile = v.get("profile").and_then(Value::as_str).map(str::to_string);
        s.tutorial = v.get("tutorial").and_then(|t| Some((t.get("profile")?.as_str()?.to_string(), t.get("step")?.as_u64()? as usize)));
        if let Some(p) = v.get("speed_pen") {
            let g = |k: &str| p.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
            let d = crate::draw::SpeedPen::default();
            s.speed_pen = crate::draw::SpeedPen { strength: g("speed_strength").unwrap_or(d.strength), smoothing: g("speed_smoothing").unwrap_or(d.smoothing), top: g("speed_top").unwrap_or(d.top) }.clamped();
            if let Some(w) = g("base_width") {
                s.pen_width = w.clamp(*crate::draw::PEN_WIDTH_RANGE.start(), *crate::draw::PEN_WIDTH_RANGE.end());
            }
        }
        if let Some(x) = f("tap_arm_ms") {
            s.tap_arm_ms = x.clamp(*TAP_DELAY_RANGE.start(), *TAP_DELAY_RANGE.end());
        }
        if let Some(x) = f("tap_pause_ms") {
            s.tap_pause_ms = x.clamp(*TAP_DELAY_RANGE.start(), *TAP_DELAY_RANGE.end());
        }
        if let Some(x) = f("drawing_clearance_mm") {
            s.drawing_clearance_mm = (x as f32).clamp(*CLEARANCE_RANGE.start(), *CLEARANCE_RANGE.end());
        }
        if let Some(x) = f("scroll_speed") {
            s.scroll_speed = (x as f32).clamp(*SPEED_RANGE.start(), *SPEED_RANGE.end());
        }
        if let Some(l) = v.get("language").and_then(Value::as_str).and_then(crate::when::Language::from_id) {
            s.language = l;
        }
        // "new_note" is from before 0.38, when A4 landscape was the default: that one becomes
        // upright, the new default (INTENTIONS 120). Since then the kind is "new_note_kind".
        let old = v.get("new_note").and_then(Value::as_str).and_then(NoteKind::from_id).map(|k| if k == NoteKind::Landscape { NoteKind::Upright } else { k });
        if let Some(k) = v.get("new_note_kind").and_then(Value::as_str).and_then(NoteKind::from_id).or(old) {
            s.new_note = k;
        }
        if let Some(w) = v.get("notes_width").and_then(Value::as_f64).filter(|w| w.is_finite()) {
            s.notes_width = (w as f32).clamp(*NOTES_WIDTH_RANGE.start(), *NOTES_WIDTH_RANGE.end());
        }
        if let Some(keys) = v.get("shortcuts").and_then(Value::as_object) {
            for (id, b) in keys {
                if let (Some(a), Some(b)) = (Action::from_id(id), b.as_str().and_then(Binding::parse)) {
                    s.set_binding(a, b);
                }
            }
        }
        s
    }

    /// Give this device a random name unless it has a good one. True when it got one (save then).
    pub fn name_device(&mut self) -> bool {
        if self.device.len() == 16 && self.device.chars().all(|c| c.is_ascii_hexdigit()) {
            return false;
        }
        self.device = format!("{:016x}", crate::doc::random());
        true
    }

    pub fn load(path: &Path) -> Settings {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| Settings::from_json(&v)).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("json.part");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.to_json()).unwrap_or_default())?;
        std::fs::rename(tmp, path)
    }
}

/// Why a key pressed in the tutorial cannot become a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlearnable {
    /// It types a letter (no Ctrl or Alt held).
    Types,
    /// It edits or moves the caret (Backspace, Enter, the arrows, ...).
    Editing,
    /// Taken by something everyone expects: copy, paste, undo, save, find, quit, help, full screen.
    Reserved,
    /// Ctrl, Alt, Shift or Super pressed on its own (on the way to a combination).
    Modifier,
}

impl Unlearnable {
    /// What the tutorial says about it.
    pub fn explain(self, de: bool) -> &'static str {
        match (self, de) {
            (Unlearnable::Types, true) => "Diese Taste schreibt Text. Halte Strg (Ctrl) oder Alt dazu.",
            (Unlearnable::Types, false) => "This key types text. Hold Ctrl or Alt with it.",
            (Unlearnable::Editing, true) => "Diese Taste braucht man beim Schreiben. Nimm bitte eine andere.",
            (Unlearnable::Editing, false) => "This key is needed for writing. Please take another one.",
            (Unlearnable::Reserved, true) => "Diese Kombination ist schon vergeben (z. B. Kopieren oder Rückgängig). Nimm bitte eine andere.",
            (Unlearnable::Reserved, false) => "This combination is taken (e.g. copy or undo). Please take another one.",
            (Unlearnable::Modifier, true) => "Halte die Taste und tippe noch eine dazu.",
            (Unlearnable::Modifier, false) => "Hold that key and press another one with it.",
        }
    }
}

/// The shortcut a key pressed in the tutorial would become: a key with Ctrl or Alt held, or a
/// function key; not one that types, edits, or that everyone expects to do something else.
pub fn learnable(key: Key, m: Modifiers) -> Result<Binding, Unlearnable> {
    if is_modifier(key) {
        return Err(Unlearnable::Modifier);
    }
    let b = Binding::from_press(key, m);
    let function = matches!(
        key,
        Key::F1 | Key::F2 | Key::F3 | Key::F4 | Key::F5 | Key::F6 | Key::F7 | Key::F8 | Key::F9 | Key::F10 | Key::F11 | Key::F12
    );
    let editing = matches!(
        key,
        Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Backspace | Key::Delete | Key::Enter | Key::Tab | Key::Escape | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Space | Key::Insert
    );
    if editing {
        return Err(Unlearnable::Editing);
    }
    if matches!(key, Key::F1 | Key::F11) || (b.ctrl && !b.alt && matches!(key, Key::C | Key::X | Key::V | Key::A | Key::Z | Key::Y | Key::S | Key::F | Key::Q | Key::O)) {
        return Err(Unlearnable::Reserved);
    }
    if !(b.ctrl || b.alt || function) {
        return Err(Unlearnable::Types);
    }
    Ok(b)
}

/// Ctrl, Alt, Shift or Super: egui sends them as keys of their own when pressed. They are never a
/// shortcut's key, only held with one.
pub fn is_modifier(key: Key) -> bool {
    matches!(key, Key::AltLeft | Key::AltRight | Key::ShiftLeft | Key::ShiftRight | Key::ControlLeft | Key::ControlRight | Key::SuperLeft | Key::SuperRight)
}
