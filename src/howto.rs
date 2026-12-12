//! The help's answers: "Type your question" finds how-tos without a language model.
//!
//! Two kinds of answers:
//! - **written** here in [WRITTEN]: things done through buttons and menus (import a PDF, new
//!   folder …), each with the clicks that show the way;
//! - **generated** from the settings list ([crate::settingslist]): every setting and every
//!   shortcut, with the way to it in the settings window. They follow the settings list and the
//!   shortcuts by themselves: a new setting is an answer at once, a changed shortcut shows its
//!   new keys (the keys are read when the answer is shown, never written here).
//!
//! A question matches by its words, in English or German: filler words ("how", "wie") are
//! dropped, endings cut ("inserting" → "insert"), words of the same meaning joined ([SAME]),
//! and a typo forgiven.
//!
//! **Adding a how-to**: one more [Written] in [WRITTEN]. Its `steps` name the buttons on the way,
//! `L` for a left click, `R` for a right click, separated by ` > `; the last one is only shown,
//! never pressed. Every name must be in [TARGETS] and marked in the window
//! (`help::mark("name", response)` where the button is drawn); a test checks both. Then add a
//! question people would ask to `tests/howto.rs`.

use crate::settings::Action;
use crate::settingslist::Item;
use std::collections::{HashMap, HashSet};

/// A click of the walkthrough.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
    /// Letters typed into the field in focus (the settings' search field).
    Type { en: String, de: String },
}

/// One step: a click on the button named [target].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub click: Click,
    pub target: String,
}

/// An answer the help can give.
#[derive(Debug, Clone)]
pub struct Answer {
    pub id: String,
    pub en: String,
    pub de: String,
    /// What is not possible, or what is needed first ("" when nothing).
    pub limits_en: String,
    pub limits_de: String,
    /// The shortcut doing it, if one does: its keys are read from the settings when shown.
    pub action: Option<Action>,
    /// Shows the way; empty when there is nothing to click (then the answer is its text).
    pub steps: Vec<Step>,
    words: Vec<(String, f32)>,
    /// Below 1 when a written how-to already says the same (a shortcut's own answer then only
    /// shows where to change it).
    rank: f32,
}

impl Answer {
    pub fn title(&self, de: bool) -> &str {
        if de { &self.de } else { &self.en }
    }

    pub fn limits(&self, de: bool) -> &str {
        if de { &self.limits_de } else { &self.limits_en }
    }
}

/// A how-to written by hand (see the module's doc).
pub struct Written {
    pub id: &'static str,
    pub en: &'static str,
    pub de: &'static str,
    /// More words people may use for it, any language, space separated.
    pub words: &'static str,
    pub limits_en: &'static str,
    pub limits_de: &'static str,
    pub action: Option<Action>,
    /// "L top.file > L file.settings": the clicks, the last one only shown.
    pub steps: &'static str,
}

const fn w(id: &'static str, en: &'static str, de: &'static str, words: &'static str, limits: (&'static str, &'static str), action: Option<Action>, steps: &'static str) -> Written {
    Written { id, en, de, words, limits_en: limits.0, limits_de: limits.1, action, steps }
}

const NONE: (&str, &str) = ("", "");

/// The how-tos written by hand.
pub const WRITTEN: &[Written] = &[
    w("import_pdf", "Inserting a PDF into a new note", "Ein PDF in eine neue Notiz einfügen", "import pdf document file",
      ("Not into an existing note. The file dialog that opens is your desktop's.", "Nicht in eine vorhandene Notiz. Die Dateiauswahl, die aufgeht, ist die deines Desktops."),
      None, "R notes.add > L add.import_pdf"),
    w("new_note", "Adding a new note (A4 upright)", "Eine neue Notiz anlegen (A4 hochkant)", "add create note page", NONE, Some(Action::NewNote), "L notes.add"),
    w("export_pdf", "Exporting a note as a PDF", "Eine Notiz als PDF exportieren", "export pdf print save selectable text vector", NONE, Some(Action::ExportPdf), "L top.file > L file.export_pdf"),
    w("new_note_upright", "Adding a new note with an upright A4 page", "Eine neue Notiz mit A4 hochkant anlegen", "portrait upright hochformat hochkant note", NONE, None, "R notes.add > L add.upright"),
    w("sort_notes_by", "Sorting the notes alphabetically, by date created or in your own order", "Die Notizen alphabetisch, nach Erstellungsdatum oder in eigener Reihenfolge sortieren", "sort alphabetical alphabetisch abc date datum created erstellt sortieren button", NONE, None, "L notes.sort"),
    w("new_canvas", "Adding a canvas (drawing without typed text)", "Eine Leinwand anlegen (zeichnen ohne getippten Text)", "canvas whiteboard leinwand infinite drawing", NONE, None, "R notes.add > L add.canvas"),
    w("new_folder", "Adding a new folder (OneNote: a section)", "Einen neuen Ordner anlegen (OneNote: ein Abschnitt)", "folder section notebook", ("New folders go to the vault's top.", "Neue Ordner kommen nach oben in den Tresor."), Some(Action::NewFolder), "L folders.add"),
    w("rename_note", "Renaming a note", "Eine Notiz umbenennen", "rename name title note", ("Or double-click its title above the page.", "Oder den Titel über der Seite doppelt anklicken."), None, "R notes.row > L note.rename"),
    w("delete_note", "Deleting a note", "Eine Notiz löschen", "delete remove trash note", ("Undo (Ctrl+Z) brings it back; it goes to the trash.", "Rückgängig (Strg+Z) holt sie zurück; sie kommt in den Papierkorb."), None, "R notes.row > L note.delete"),
    w("copy_note", "Copying a note into another folder", "Eine Notiz in einen anderen Ordner kopieren", "copy duplicate move note folder", ("Ctrl+C in the notes list, then Ctrl+V on the folder.", "Strg+C in der Notizliste, dann Strg+V auf dem Ordner."), None, "R notes.row > L note.copy > R folders.row > L folder.paste"),
    w("move_note", "Moving a note into another folder", "Eine Notiz in einen anderen Ordner verschieben", "move cut note folder", ("Ctrl+X in the notes list, then Ctrl+V on the folder.", "Strg+X in der Notizliste, dann Strg+V auf dem Ordner."), None, "R notes.row > L note.cut > R folders.row > L folder.paste"),
    w("make_subnote", "Making a note a subnote of the one above", "Eine Notiz zur Unterseite der darüber machen", "subnote indent child sub tab",
      ("Needs Settings → \"Sort notes by dragging\" and \"Subnotes\". Tab does it in the notes list.", "Braucht Einstellungen → „Notizen durch Ziehen sortieren“ und „Unterseiten“. Tab macht es in der Notizliste."), None, "R notes.second > L note.subnote"),
    w("sort_notes", "Sorting notes by dragging them", "Notizen durch Ziehen sortieren", "sort order drag arrange reihenfolge",
      ("Needs Settings → \"Sort notes by dragging\". The notes themselves never change.", "Braucht Einstellungen → „Notizen durch Ziehen sortieren“. Die Notizen selbst ändern sich nie."), None, "L top.file > L file.settings > T sort > L setting.NoteOrder"),
    w("rename_folder", "Renaming a folder", "Einen Ordner umbenennen", "rename name folder section", ("Or double-click it.", "Oder doppelt anklicken."), None, "R folders.row > L folder.rename"),
    w("folder_colour", "Giving a folder a colour", "Einem Ordner eine Farbe geben", "colour color folder", ("A subfolder has its parent's colour.", "Ein Unterordner hat die Farbe des Ordners darüber."), None, "R folders.row > L folder.colour"),
    w("delete_folder", "Deleting a folder", "Einen Ordner löschen", "delete remove folder", ("Undo (Ctrl+Z) brings it back; it goes to the trash.", "Rückgängig (Strg+Z) holt ihn zurück; er kommt in den Papierkorb."), None, "R folders.row > L folder.delete"),
    w("insert_picture", "Inserting a picture into the page", "Ein Bild in die Seite einfügen", "picture image photo", ("Needs an open note. You can also paste one (Ctrl+V) or drop a file onto the page.", "Braucht eine offene Notiz. Man kann es auch einfügen (Strg+V) oder eine Datei auf die Seite ziehen."), Some(Action::InsertPicture), "L tab.insert > L insert.picture"),
    w("insert_page", "Adding an empty page after the one in view", "Eine leere Seite nach der sichtbaren einfügen", "page empty blank add", ("Not in a canvas.", "Nicht in einer Leinwand."), Some(Action::InsertPage), "L tab.insert > L insert.page"),
    w("delete_page", "Deleting the page in view", "Die sichtbare Seite löschen", "page delete remove", ("Not in a canvas. Undo brings it back.", "Nicht in einer Leinwand. Rückgängig holt sie zurück."), Some(Action::DeletePage), "L tab.insert > L insert.delete_page"),
    w("pen", "Drawing with the speed fountain pen", "Mit dem Speed-Füller zeichnen", "pen speed fountain füller füllfeder draw ink write", NONE, Some(Action::Pen), "L tab.draw > L draw.pen"),
    w("pencil", "Drawing with the pencil", "Mit dem Bleistift zeichnen", "pencil graphite draw sketch", NONE, Some(Action::Pencil), "L tab.draw > L draw.pencil"),
    w("highlighter", "Highlighting with the highlighter", "Mit dem Textmarker markieren", "highlighter highlight marker", NONE, Some(Action::Highlighter), "L tab.draw > L draw.highlighter"),
    w("eraser", "Erasing strokes", "Striche wegradieren", "eraser erase rubber", ("Removes whole strokes; pictures and text stay.", "Entfernt ganze Striche; Bilder und Text bleiben."), Some(Action::Eraser), "L tab.draw > L draw.eraser"),
    w("lasso", "Selecting items with the lasso", "Dinge mit dem Lasso auswählen", "lasso select move items", NONE, Some(Action::Lasso), "L tab.draw > L draw.lasso"),
    w("text_tool", "Typing text on the page", "Text auf die Seite tippen", "type text write keyboard", ("Click anywhere on the page to type there.", "Irgendwo auf die Seite klicken und dort tippen."), Some(Action::Text), "L tab.draw > L draw.text"),
    w("format_text", "Formatting text (colour, size, font, lists)", "Text formatieren (Farbe, Größe, Schrift, Listen)", "format font size colour color highlight list align",
      ("Right-click into the text while typing with the Text tool: the menu has colours, sizes, fonts and lists.", "Beim Tippen mit dem Text-Werkzeug in den Text rechtsklicken: das Menü hat Farben, Größen, Schriften und Listen."), None, ""),
    w("zoom_in", "Zooming in", "Vergrößern", "zoom bigger larger", ("Also Ctrl+wheel or pinching.", "Auch Strg+Mausrad oder mit zwei Fingern."), None, "L tab.view > L view.zoom_in"),
    w("zoom_out", "Zooming out", "Verkleinern", "zoom smaller", ("Also Ctrl+wheel or pinching.", "Auch Strg+Mausrad oder mit zwei Fingern."), None, "L tab.view > L view.zoom_out"),
    w("zoom_reset", "Going back to 100 %", "Zurück auf 100 %", "zoom reset 100 normal size", ("Ctrl+0.", "Strg+0."), None, "L tab.view > L view.zoom_reset"),
    w("fit_width", "Making the page fill the width", "Seite auf ganze Breite zoomen", "zoom fit width page wide fill breite", ("Ctrl+Shift+Plus.", "Strg+Umschalt+Plus."), None, "L tab.view > L view.fit_width"),
    w("fullscreen", "Full screen", "Vollbild", "fullscreen screen full", NONE, Some(Action::Fullscreen), "L tab.view > L view.fullscreen"),
    w("sidebar", "Hiding or showing the folder and note lists", "Die Ordner- und Notizlisten aus- oder einblenden", "sidebar lists hide show panel", NONE, Some(Action::ToggleSidebar), "L tab.view > L view.sidebar"),
    w("open_vault", "Opening another vault (folder of notes)", "Einen anderen Tresor (Ordner mit Notizen) öffnen", "open vault library nextcloud folder", ("The file dialog that opens is your desktop's.", "Die Dateiauswahl, die aufgeht, ist die deines Desktops."), None, "L top.file > L file.open_vault"),
    w("open_note", "Opening a single note file", "Eine einzelne Notizdatei öffnen", "open note file xnote", NONE, None, "L top.file > L file.open_note"),
    w("about", "Seeing the version, what is new in it and the licences", "Version, Neuerungen und Lizenzen ansehen", "about version release licence license lizenz gpl copyright über neuerungen", NONE, None, "L top.file > L file.settings > L settings.about"),
    w("settings", "Opening the settings", "Die Einstellungen öffnen", "settings options preferences", NONE, Some(Action::Settings), "L top.file > L file.settings"),
    w("palette", "Finding a setting by name", "Eine Einstellung über ihren Namen finden", "search settings palette", NONE, Some(Action::Palette), "L top.file > L file.palette"),
    w("share_vault", "Sharing this vault with someone", "Diesen Tresor mit jemandem teilen", "share vault folder nextcloud someone friend family collaborate together invite", ("Shared through Nextcloud: the window shows how, with screenshots and a video.", "Geteilt wird über Nextcloud: das Fenster zeigt wie, mit Bildern und Video."), None, "L top.share"),
    w("help_pages", "Reading the help pages", "Die Hilfeseiten lesen", "help manual pages read", NONE, None, "L top.file > L file.help_pages"),
    w("print_shortcuts", "Printing the shortcuts", "Die Tastenkürzel ausdrucken", "print shortcuts sheet paper pdf", ("Saved into Downloads and opened in your web browser.", "Wird in Downloads gespeichert und im Webbrowser geöffnet."), None, "L tab.newhere > L newhere.print"),
    w("customize", "Setting OneCoat up for you (tutorial)", "OneCoat für dich einrichten (Tutorial)", "customize setup tutorial profile learn", NONE, None, "L tab.newhere > L newhere.customize"),
    w("export_settings", "Exporting the settings to another computer", "Die Einstellungen auf einen anderen Computer bringen", "export settings backup transfer", ("Saved into Downloads as onecoat-settings.json.", "Wird als onecoat-settings.json in Downloads gespeichert."), None, "L tab.newhere > L newhere.export"),
    w("import_settings", "Importing settings", "Einstellungen importieren", "import settings restore", NONE, None, "L tab.newhere > L newhere.import"),
    w("sync", "Syncing with other devices (smart sync)", "Mit anderen Geräten abgleichen (Smart Sync)", "sync nextcloud cloud devices merge save",
      ("OneCoat saves on its own and merges what other devices change in the same folder (e.g. through Nextcloud).", "OneCoat speichert selbst und führt zusammen, was andere Geräte im selben Ordner ändern (z. B. über Nextcloud)."), None, "R top.live > L live.smart"),
    w("find_notes", "Searching all notes", "Alle Notizen durchsuchen", "search find all notes vault text", NONE, Some(Action::FindNotes), "L rail.find"),
];

/// Every button a written how-to may name; each is marked where it is drawn (`help::mark`).
pub const TARGETS: &[&str] = &[
    "top.file", "top.share", "file.open_vault", "file.open_note", "file.export_pdf", "file.settings", "file.palette", "file.help_pages",
    "tab.draw", "tab.insert", "tab.view", "tab.newhere",
    "draw.hand", "draw.lasso", "draw.text", "draw.pen", "draw.pencil", "draw.highlighter", "draw.eraser",
    "insert.picture", "insert.page", "insert.delete_page",
    "view.zoom_out", "view.zoom_in", "view.zoom_reset", "view.fit_width", "view.fullscreen", "view.sidebar",
    "newhere.customize", "newhere.print", "newhere.export", "newhere.import",
    "folders.add", "folders.row", "folder.rename", "folder.colour", "folder.paste", "folder.delete",
    "notes.add", "notes.sort", "add.upright", "add.canvas", "add.import_pdf",
    "notes.row", "notes.second", "note.rename", "note.export_pdf", "note.copy", "note.cut", "note.subnote", "note.delete",
    "top.live", "live.smart", "rail.find", "settings.search", "settings.about",
];

/// How fast a demo goes, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    /// A click, moving there included.
    pub click: f32,
    /// Moving to the button, before it is clicked.
    pub moving: f32,
    /// The last button stays lit.
    pub last: f32,
}

impl Pace {
    /// One second a click, the last button lit two seconds; twice as slow for the Rentner.
    pub fn for_profile(profile: Option<&str>) -> Pace {
        let k = if profile == Some("rentner") { 2.0 } else { 1.0 };
        Pace { click: 1.0 * k, moving: 0.6 * k, last: 2.0 * k }
    }
}

/// Steps written as "L a > R b > T word".
pub fn parse_steps(s: &str) -> Vec<Step> {
    s.split(" > ")
        .filter_map(|part| {
            let (kind, rest) = part.trim().split_once(' ')?;
            let click = match kind {
                "L" => Click::Left,
                "R" => Click::Right,
                "T" => return Some(Step { click: Click::Type { en: rest.into(), de: rest.into() }, target: "settings.search".into() }),
                _ => return None,
            };
            Some(Step { click, target: rest.trim().into() })
        })
        .collect()
}

/// Every answer: the written ones, then one per setting and per shortcut.
pub fn catalogue() -> Vec<Answer> {
    let mut out: Vec<Answer> = WRITTEN
        .iter()
        .map(|h| {
            let mut words = vec![];
            add_words(&mut words, h.en, 2.0);
            add_words(&mut words, h.de, 2.0);
            add_words(&mut words, h.words, 1.5);
            if let Some(a) = h.action {
                add_words(&mut words, a.label(), 1.0);
                add_words(&mut words, a.label_de(), 1.0);
            }
            Answer { id: h.id.into(), en: h.en.into(), de: h.de.into(), limits_en: h.limits_en.into(), limits_de: h.limits_de.into(), action: h.action, steps: parse_steps(h.steps), words, rank: 1.0 }
        })
        .collect();
    for item in Item::all() {
        let (en, de) = (item.label(false), item.label(true));
        let mut words = vec![];
        add_words(&mut words, &en, 2.0);
        add_words(&mut words, &de, 2.0);
        add_words(&mut words, item.topic().title(false), 0.6);
        add_words(&mut words, item.topic().title(true), 0.6);
        let action = if let Item::Shortcut(a) = item {
            add_words(&mut words, "shortcut key", 1.0);
            Some(a)
        } else if let Item::Fixed(f) = item {
            add_words(&mut words, "shortcut key", 1.0);
            add_words(&mut words, f.keys(), 1.0);
            None
        } else {
            add_words(&mut words, "setting", 1.0);
            None
        };
        let (limits_en, limits_de) = match item {
            Item::Shortcut(_) => ("Shown where to change it.".to_string(), "Gezeigt, wo man es ändert.".to_string()),
            Item::Fixed(f) => (format!("{} (fixed, under \"{}\").", f.keys(), item.topic().title(false)), format!("{} (fest, unter „{}“).", f.keys(), item.topic().title(true))),
            _ => (format!("A setting under \"{}\".", item.topic().title(false)), format!("Eine Einstellung unter „{}“.", item.topic().title(true))),
        };
        let steps = vec![
            Step { click: Click::Left, target: "top.file".into() },
            Step { click: Click::Left, target: "file.settings".into() },
            Step { click: Click::Type { en: en.clone(), de: de.clone() }, target: "settings.search".into() },
            Step { click: Click::Left, target: item.key() },
        ];
        let rank = if action.is_some_and(|a| WRITTEN.iter().any(|h| h.action == Some(a))) { 0.6 } else { 1.0 };
        out.push(Answer { id: item.key(), en, de, limits_en, limits_de, action, steps, words, rank });
    }
    out
}

fn add_words(into: &mut Vec<(String, f32)>, text: &str, weight: f32) {
    for t in tokens(text) {
        match into.iter_mut().find(|(w, _)| *w == t) {
            Some(e) => e.1 = e.1.max(weight),
            None => into.push((t, weight)),
        }
    }
}

/// Words that say nothing about what is asked.
const FILLER: &[&str] = &[
    "how", "to", "do", "does", "i", "can", "could", "a", "an", "the", "is", "it", "my", "in", "into", "on", "of", "for", "what", "where", "with", "you", "me", "please", "want", "there", "this", "that", "one", "some", "get", "way",
    "wie", "kann", "ich", "man", "ein", "eine", "einen", "einem", "der", "die", "das", "den", "dem", "des", "im", "auf", "zu", "mit", "was", "wo", "geht", "bitte", "will", "mochte", "und", "oder", "mein", "meine", "es", "da",
];

/// Words of the same meaning, the first standing for all (English and German).
const SAME: &[&[&str]] = &[
    &["insert", "import", "add", "put", "einfugen", "fuge", "einfug", "hinzufugen", "importieren", "einsetzen", "anlegen", "create", "erstellen", "new", "neu", "neue", "neuer", "neues"],
    &["note", "notiz", "notizen"],
    &["page", "seite", "blatt"],
    &["folder", "ordner", "section", "abschnitt", "notebook", "notizbuch"],
    &["delete", "remove", "trash", "loschen", "losche", "entfernen", "papierkorb", "wegmachen"],
    &["rename", "umbenennen", "name", "title", "titel", "benennen"],
    &["colour", "color", "farbe", "farbig"],
    &["shortcut", "key", "keys", "taste", "tasten", "tastenkurzel", "kurzel", "hotkey", "binding", "kombination"],
    &["picture", "image", "photo", "bild", "bilder", "foto", "grafik", "img"],
    &["pdf", "document", "dokument"],
    &["zoom", "vergrossern", "verkleinern", "grosser", "kleiner", "bigger", "smaller", "larger"],
    &["fullscreen", "vollbild"],
    &["search", "find", "suche", "suchen", "finden", "look"],
    &["setting", "einstellung", "einstellungen", "option", "preference", "config", "configure"],
    &["print", "drucken", "ausdrucken", "druck"],
    &["sync", "synchronize", "synchronisieren", "abgleichen", "nextcloud", "cloud"],
    &["bold", "fett"],
    &["italic", "kursiv"],
    &["underline", "unterstreichen", "unterstrichen"],
    &["heading", "uberschrift", "headline"],
    &["pen", "stift", "kugelschreiber", "fountain", "füller", "fuller", "füllfeder", "speed"],
    &["pencil", "bleistift"],
    &["highlighter", "textmarker", "marker", "highlight", "markieren"],
    &["eraser", "radiergummi", "radieren", "erase", "rubber"],
    &["lasso", "select", "auswahl", "auswahlen"],
    &["sidebar", "list", "lists", "liste", "listen", "seitenleiste", "panel"],
    &["subnote", "unterseite", "indent", "einrucken", "child", "unternotiz"],
    &["copy", "kopieren", "duplicate", "duplizieren"],
    &["cut", "ausschneiden"],
    &["move", "verschieben", "drag", "ziehen"],
    &["undo", "ruckgangig", "zuruck"],
    &["redo", "wiederholen"],
    &["help", "hilfe", "manual", "anleitung"],
    &["language", "sprache", "german", "deutsch", "english", "englisch"],
    &["vault", "tresor", "library", "bibliothek"],
    &["open", "offnen", "load", "laden"],
    &["metric", "metrics", "statistik", "nutzungsstatistik", "usage", "nutzung"],
    &["customize", "einrichten", "tutorial", "setup", "profile", "profil"],
    &["canvas", "leinwand", "whiteboard"],
    &["upright", "portrait", "hochkant", "hochformat"],
    &["sort", "order", "sortieren", "reihenfolge", "arrange"],
    &["export", "exportieren", "backup", "sichern"],
    &["type", "tippen", "schreiben", "write", "text"],
    &["format", "formatieren", "font", "schrift", "schriftart"],
];

/// [text] as the words a question is matched by: lower case, umlauts plain, filler dropped,
/// endings cut, the same meaning one word.
pub fn tokens(text: &str) -> Vec<String> {
    let plain: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ä' => 'a',
            'ö' => 'o',
            'ü' => 'u',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .replace('ß', "ss");
    let same = same_map();
    plain.split_whitespace().filter(|w| !FILLER.contains(w)).map(|w| canon(w, &same)).collect()
}

fn canon(w: &str, same: &HashMap<String, String>) -> String {
    if let Some(c) = same.get(w) {
        return c.clone();
    }
    let s = stem(w);
    same.get(&s).cloned().unwrap_or(s)
}

fn same_map() -> HashMap<String, String> {
    let mut m = HashMap::new();
    for group in SAME {
        let head = stem(group[0]);
        for w in *group {
            m.insert(w.to_string(), head.clone());
            m.insert(stem(w), head.clone());
        }
    }
    m
}

/// Cuts plural and verb endings, the same way for the question and the answers.
fn stem(w: &str) -> String {
    let mut s = w.to_string();
    for _ in 0..2 {
        let n = s.chars().count();
        let cut = if n > 5 && s.ends_with("ing") {
            3
        } else if n > 5 && (s.ends_with("en") || s.ends_with("ed")) {
            2
        } else if (n > 3 && s.ends_with('s') && !s.ends_with("ss")) || (n > 4 && s.ends_with('e')) {
            1
        } else {
            0
        };
        if cut == 0 {
            break;
        }
        s.truncate(s.len() - cut);
    }
    s
}

/// How alike a word of the question and a word of an answer are, 0 to 1.
fn alike(q: &str, t: &str) -> f32 {
    if q == t {
        return 1.0;
    }
    let (qn, tn) = (q.chars().count(), t.chars().count());
    if qn >= 3 && t.starts_with(q) {
        return 0.8;
    }
    if qn >= 4 && tn >= 4 {
        let d = distance(q, t);
        if d == 1 {
            return 0.7;
        }
        if d == 2 && qn >= 7 {
            return 0.5;
        }
    }
    0.0
}

/// Edits (a letter changed, added, dropped, or two swapped) from [a] to [b].
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// The answers to [question], best first (at most [max]); none for an empty question.
pub fn ask(all: &[Answer], question: &str, max: usize) -> Vec<usize> {
    let mut q = tokens(question);
    let mut seen = HashSet::new();
    q.retain(|t| seen.insert(t.clone()));
    if q.is_empty() {
        return vec![];
    }
    // A word few answers have tells more than one many have.
    let n = all.len() as f32;
    let mut df: HashMap<&str, f32> = HashMap::new();
    for a in all {
        for (t, _) in &a.words {
            *df.entry(t.as_str()).or_default() += 1.0;
        }
    }
    let mut scored: Vec<(usize, f32)> = all
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let mut sum = 0.0;
            let mut found = 0;
            for qt in &q {
                let best = a.words.iter().map(|(t, w)| alike(qt, t) * w * (1.0 + n / df[t.as_str()]).ln()).fold(0.0, f32::max);
                if best > 0.0 {
                    found += 1;
                }
                sum += best;
            }
            let cover = found as f32 / q.len() as f32;
            (i, sum * (0.4 + 0.6 * cover) * a.rank)
        })
        .filter(|(_, s)| *s > 0.0)
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.into_iter().take(max).map(|(i, _)| i).collect()
}
