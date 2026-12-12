// SPDX-License-Identifier: GPL-3.0-or-later
//! Usage metrics (Settings → "Usage metrics", on by default since 0.31.2; the Rentner's
//! reminders need it). Whenever a OneCoat event is used ("Bold", "Full screen", "New note" …),
//! its counter goes up: how often, how often by its shortcut, and the date (no time of day) it
//! was last used. Nothing else: no keys, no pointer positions, no names of notes or folders, no
//! text. Kept in `metrics.json` beside settings.json, on this computer only; it is sent nowhere.
//! In debug mode the settings show it as a chart (INTENTIONS 70).

use crate::settings::Action;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A calendar day: days since 1970-01-01.
pub type Day = i64;

/// Today, by the computer's clock and time zone.
pub fn today() -> Day {
    use chrono::{Datelike, Local};
    let d = Local::now().date_naive();
    d.num_days_from_ce() as i64 - 719_163
}

/// [d] as an ISO date, `2026-12-03`.
pub fn day_string(d: Day) -> String {
    chrono::NaiveDate::from_num_days_from_ce_opt((d + 719_163) as i32).map_or_else(String::new, |n| n.format("%Y-%m-%d").to_string())
}

/// An ISO date back to a day.
pub fn parse_day(s: &str) -> Option<Day> {
    use chrono::Datelike;
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().map(|n| n.num_days_from_ce() as i64 - 719_163)
}

/// One event's counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Count {
    pub uses: u32,
    pub by_shortcut: u32,
    pub last: Day,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Metrics {
    /// The day counting started.
    pub since: Option<Day>,
    events: BTreeMap<String, Count>,
}

impl Metrics {
    pub fn default_file() -> Option<PathBuf> {
        crate::settings::Settings::default_file().map(|f| f.with_file_name("metrics.json"))
    }

    /// Event [id] used on [day]; [shortcut]: by its keyboard shortcut.
    pub fn record(&mut self, id: &str, shortcut: bool, day: Day) {
        self.since.get_or_insert(day);
        let c = self.events.entry(id.to_string()).or_default();
        c.uses = c.uses.saturating_add(1);
        if shortcut {
            c.by_shortcut = c.by_shortcut.saturating_add(1);
        }
        c.last = c.last.max(day);
    }

    pub fn get(&self, id: &str) -> Option<Count> {
        self.events.get(id).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn to_json(&self) -> Value {
        let events: Map<String, Value> = self
            .events
            .iter()
            .map(|(id, c)| (id.clone(), json!({"usages since start": c.uses, "by shortcut": c.by_shortcut, "last usage": day_string(c.last)})))
            .collect();
        json!({"counting since": self.since.map(day_string), "events": events})
    }

    /// From JSON; broken entries are left out.
    pub fn from_json(v: &Value) -> Metrics {
        let mut m = Metrics { since: v.get("counting since").and_then(Value::as_str).and_then(parse_day), ..Default::default() };
        for (id, e) in v.get("events").and_then(Value::as_object).into_iter().flatten() {
            let Some(o) = e.as_object() else { continue };
            let Some(uses) = o.get("usages since start").and_then(Value::as_u64) else { continue };
            let n = |x: u64| x.min(u32::MAX as u64) as u32;
            let last = o.get("last usage").and_then(Value::as_str).and_then(parse_day).unwrap_or(0);
            m.events.insert(id.clone(), Count { uses: n(uses), by_shortcut: n(o.get("by shortcut").and_then(Value::as_u64).unwrap_or(0)), last });
        }
        m
    }

    pub fn load(path: &Path) -> Metrics {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| Metrics::from_json(&v)).unwrap_or_default()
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

/// Events that are not shortcuts: (id, English, German).
const OTHER_EVENTS: &[(&str, &str, &str)] = &[
    ("new_note_upright", "New note (A4 upright)", "Neue Notiz (A4 hochkant)"),
    ("new_canvas", "New canvas", "Neue Leinwand"),
    ("import_pdf", "Import PDF", "PDF importieren"),
    ("share", "Share window (button)", "Teilen-Fenster (Knopf)"),
    ("share_guide", "Nextcloud's sharing guide opened", "Nextclouds Anleitung zum Teilen geöffnet"),
    ("share_video", "Sharing video opened", "Video zum Teilen geöffnet"),
    ("twins_merged", "Note in two places merged", "Notiz an zwei Orten zusammengeführt"),
    ("pdf_link_web", "Follow a web link in a PDF", "Weblink in einem PDF folgen"),
    ("recent_bookmark", "Go to a page marker", "Zu einem Lesezeichen gehen"),
    ("new_bookmark", "Make a new page marker", "Ein neues Lesezeichen anlegen"),
    ("pdf_link_page", "Follow a link to a page in a PDF", "Link zu einer Seite im PDF folgen"),
    ("copy_picture", "Copy a picture", "Bild kopieren"),
    ("cut_picture", "Cut a picture", "Bild ausschneiden"),
    ("copy_items", "Copy strokes, pictures or text boxes", "Striche, Bilder oder Textfelder kopieren"),
    ("cut_items", "Cut strokes, pictures or text boxes", "Striche, Bilder oder Textfelder ausschneiden"),
    ("paste_items", "Paste copied strokes, pictures or text boxes", "Kopierte Striche, Bilder oder Textfelder einfügen"),
    ("drag_move_page", "Drag a selection onto another page", "Auswahl auf eine andere Seite ziehen"),
    ("drag_copy_page", "Ctrl+drag a copy onto a page", "Kopie mit Strg auf eine Seite ziehen"),
    ("drag_move_note", "Drag a selection into the note beside", "Auswahl in die Notiz daneben ziehen"),
    ("drag_copy_note", "Ctrl+drag a copy into the note beside", "Kopie mit Strg in die Notiz daneben ziehen"),
    ("help_answer", "Show the way to a help answer", "Den Weg zu einer Hilfe-Antwort zeigen"),
    ("help_pages", "Read the help pages", "Hilfeseiten lesen"),
    ("open_recent", "Open a recent vault", "Zuletzt geöffneten Tresor öffnen"),
    ("show_note", "Show a note", "Notiz anzeigen"),
    ("show_folder", "Show a folder", "Ordner anzeigen"),
    ("rename_note", "Rename a note", "Notiz umbenennen"),
    ("rename_folder", "Rename a folder", "Ordner umbenennen"),
    ("rename_heading", "Rename by the title above the note", "Über den Titel umbenennen"),
    ("notes_width", "Drag the notes list wider or narrower", "Notizliste breiter oder schmaler gezogen"),
    ("color_keys", "Pick a colour or width with keys in the colour menu", "Farbe oder Stärke mit Tasten im Farbmenü gewählt"),
    ("sort_notes", "Pick how the notes are sorted (sort button)", "Sortierung der Notizen gewählt (Sortierknopf)"),
    ("delete_notes", "Delete notes", "Notizen löschen"),
    ("delete_folder", "Delete a folder", "Ordner löschen"),
    ("copy_notes", "Copy notes", "Notizen kopieren"),
    ("cut_notes", "Cut notes", "Notizen ausschneiden"),
    ("paste_notes", "Paste notes", "Notizen einfügen"),
    ("folder_colour", "Folder colour", "Ordnerfarbe"),
    ("drag_note", "Drag a note to another place", "Notiz verschieben (ziehen)"),
    ("drag_folder", "Drag a folder to another place", "Ordner verschieben (ziehen)"),
    ("folder_to_top", "Move a subfolder to the vault's top level", "Unterordner auf die oberste Ebene"),
    ("make_subnote", "Make subnote", "Zur Unterseite machen"),
    ("split_open", "Open a note beside (v)", "Notiz daneben öffnen (v)"),
    ("split_mark", "Mark a note for the split view (s)", "Notiz für die geteilte Ansicht markieren (s)"),
    ("split_page_other", "Page the other note (Shift+J/K)", "In der anderen Notiz blättern (Umschalt+J/K)"),
    ("split_hover_focus", "Give the other note the keys by moving the mouse onto it", "Der anderen Notiz die Tasten geben, indem die Maus auf sie fährt"),
    ("command_close", "Close a pane (:q)", "Bereich schließen (:q)"),
    ("command_quit_all", "Quit (:qa)", "Beenden (:qa)"),
    ("command_write", "Save (:w)", "Speichern (:w)"),
    ("command_force_close", "Discard and close (:q!)", "Verwerfen und schließen (:q!)"),
    ("command_write_close", "Save and close (:wq)", "Speichern und schließen (:wq)"),
    ("command_switch", "Switch the notes side by side (:switch)", "Notizen nebeneinander tauschen (:switch)"),
    ("less_subnote", "Make it less of a subnote", "Eine Ebene höher"),
    ("fold_subnotes", "Fold or unfold subnotes", "Unterseiten ein-/ausklappen"),
    ("paste_picture", "Paste a picture", "Bild einfügen (Zwischenablage)"),
    ("paste_text", "Paste text as a text box", "Text als Textfeld einfügen"),
    ("drag_text", "Drag selected text", "Markierten Text ziehen"),
    ("format_menu", "Format by right-click", "Formatieren per Rechtsklick"),
    ("print_shortcuts", "Print shortcuts", "Shortcuts ausdrucken"),
    ("export_settings", "Export settings", "Einstellungen exportieren"),
    ("import_settings", "Import settings", "Einstellungen importieren"),
    ("customize", "Customize (Neu hier)", "Einrichten (Neu hier)"),
    ("palette_pick", "Pick in the settings palette", "In der Einstellungssuche wählen"),
    ("settings_changed", "Change a setting", "Eine Einstellung ändern"),
    ("export_metrics", "Export usage metrics", "Nutzungsstatistik exportieren"),
];

/// Every event OneCoat counts: the shortcuts' actions, then the others. (id, English, German).
pub fn known() -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Action::ALL.iter().map(|a| (a.id().to_string(), a.label().to_string(), a.label_de().to_string())).collect();
    out.extend(OTHER_EVENTS.iter().map(|(i, e, d)| (i.to_string(), e.to_string(), d.to_string())));
    out
}

/// The name of event [id] to show; an id OneCoat no longer knows shows as it is.
pub fn label(id: &str, de: bool) -> String {
    known().into_iter().find(|k| k.0 == id).map_or_else(|| id.to_string(), |k| if de { k.2 } else { k.1 })
}

/// One bar of the chart: the events used as often as each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    pub uses: u32,
    /// Ids, sorted.
    pub events: Vec<String>,
    /// The events never used (only with [bars]' `show_unused`).
    pub unused: bool,
}

/// The chart: a bar per number of uses, the most used first; with [show_unused], a last bar of
/// the known events never used.
pub fn bars(m: &Metrics, show_unused: bool) -> Vec<Bar> {
    let mut by: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (id, c) in &m.events {
        if c.uses > 0 {
            by.entry(c.uses).or_default().push(id.clone());
        }
    }
    let mut out: Vec<Bar> = by.into_iter().rev().map(|(uses, events)| Bar { uses, events, unused: false }).collect();
    if show_unused {
        let mut never: Vec<String> = known().into_iter().map(|k| k.0).filter(|id| m.get(id).is_none_or(|c| c.uses == 0)).collect();
        never.sort();
        if !never.is_empty() {
            out.push(Bar { uses: 0, events: never, unused: true });
        }
    }
    out
}

impl Bar {
    /// The chart's filter: the bar holds an event whose name (in [de]'s language or English) or
    /// id contains [query], ignoring case. An empty query matches no bar.
    pub fn holds(&self, query: &str, de: bool) -> bool {
        let q = query.trim().to_lowercase();
        !q.is_empty() && self.events.iter().any(|id| id.to_lowercase().contains(&q) || label(id, de).to_lowercase().contains(&q) || label(id, false).to_lowercase().contains(&q))
    }
}
