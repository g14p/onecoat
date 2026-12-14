// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings window (Ctrl+,), sorted by topic with a search field, and the Ctrl+P palette that
//! finds any setting (INTENTIONS 69). Both show [crate::settingslist], the one list of them.

use super::*;
use crate::settingslist::{search, toggle_mut, Item, Toggle, Topic};

/// The Ctrl+P palette while open: what is typed, the row picked with the arrows.
#[derive(Default)]
pub(super) struct Palette {
    query: String,
    at: usize,
    focus: bool,
}

impl Palette {
    /// Opened with [query] typed (":" from vim's command key).
    pub(super) fn with(query: &str) -> Palette {
        Palette { query: query.to_string(), focus: true, ..Default::default() }
    }
}

impl App {
    /// Open the settings window; with [query], showing only what it finds.
    pub(super) fn open_settings(&mut self, query: Option<String>) {
        self.settings_open = true;
        self.settings_focus = query.is_none();
        if let Some(q) = query {
            self.settings_query = q;
        }
    }

    /// Ctrl+P: the palette, or away with it.
    pub(super) fn toggle_palette(&mut self) {
        self.palette = match self.palette {
            Some(_) => None,
            None => Some(Palette { focus: true, ..Default::default() }),
        };
    }

    /// Switch [t] on or off, as the window and the palette do.
    fn set_toggle(&mut self, t: Toggle, on: bool) {
        if t == Toggle::SmartSync {
            self.set_smart(on);
            return;
        }
        *toggle_mut(&mut self.settings, t) = on;
        self.count("settings_changed", false);
        self.save_settings();
        self.apply_settings();
    }

    /// What [item] is set to, in a word or two (the palette's right column).
    fn item_value(&self, item: Item) -> String {
        let mut s = self.settings.clone();
        match item {
            Item::Toggle(t) => (if *toggle_mut(&mut s, t) { self.tr("On", "An") } else { self.tr("Off", "Aus") }).to_string(),
            Item::Language => self.settings.language.label().to_string(),
            Item::NewNoteKind => self.settings.new_note.label(self.de()).to_string(),
            Item::NotesWidth => format!("{:.1} in", self.settings.notes_width / 96.0),
            Item::ScrollSpeed => format!("{:.2}×", self.settings.scroll_speed),
            Item::DrawingClearance => format!("{:.1} mm", self.settings.drawing_clearance_mm),
            Item::TapDelays => format!("{:.1} s / {:.1} s", self.settings.tap_arm_ms / 1000.0, self.settings.tap_pause_ms / 1000.0),
            Item::SpeedPen => format!("{:.0} / {:.0} / {:.0}, {}", self.settings.speed_pen.thinning(), self.settings.speed_pen.smoothing_slider(), self.settings.speed_pen.top_speed(), self.settings.pen_width),
            Item::Shortcut(a) => self.settings.binding(a).label(),
            Item::Fixed(f) => f.keys().to_string(),
        }
    }

    /// Enter (or a click) on [item] in the palette: a switch flips, the language goes to the
    /// next; anything else opens in the settings window (a shortcut waiting for its new keys).
    fn palette_pick(&mut self, item: Item) {
        self.count("palette_pick", false);
        match item {
            Item::Toggle(t) => {
                let mut s = self.settings.clone();
                let on = *toggle_mut(&mut s, t);
                self.set_toggle(t, !on);
            }
            Item::Language => {
                let all = crate::when::Language::ALL;
                let k = all.iter().position(|l| *l == self.settings.language).unwrap_or(0);
                self.settings.language = all[(k + 1) % all.len()];
                self.save_settings();
            }
            Item::NewNoteKind => {
                let all = crate::settings::NoteKind::ALL;
                let k = all.iter().position(|l| *l == self.settings.new_note).unwrap_or(0);
                self.settings.new_note = all[(k + 1) % all.len()];
                self.save_settings();
            }
            _ => {
                self.palette = None;
                self.open_settings(Some(item.label(self.de())));
                if let Item::Shortcut(a) = item {
                    self.rebinding = Some(a);
                    self.recorder = Default::default();
                }
            }
        }
    }

    /// The palette: a search field over every setting, the best matches under it.
    pub(super) fn palette_ui(&mut self, ctx: &egui::Context) {
        let Some(p) = self.palette.as_mut() else { return };
        use egui::{Key, Modifiers as M};
        let (up, down, enter, esc) = ctx.input_mut(|i| (i.consume_key(M::NONE, Key::ArrowUp), i.consume_key(M::NONE, Key::ArrowDown), i.consume_key(M::NONE, Key::Enter), i.consume_key(M::NONE, Key::Escape)));
        // The command line (INTENTIONS 111): commands first; after a colon only commands.
        let cmds = crate::commands::matching(&p.query);
        let typed = crate::commands::parse(&p.query);
        let colon = p.query.trim_start().starts_with(':');
        let hits = if colon { vec![] } else { search(&p.query) };
        let shown = (cmds.len() + hits.len()).min(12);
        if down && shown > 0 {
            p.at = (p.at + 1) % shown;
        }
        if up && shown > 0 {
            p.at = (p.at + shown - 1) % shown;
        }
        p.at = p.at.min(shown.saturating_sub(1));
        if esc {
            self.palette = None;
            return;
        }
        if enter {
            let at = p.at;
            let query = p.query.trim().to_string();
            if let Some(c) = typed.or_else(|| cmds.get(at).copied()) {
                self.palette = None;
                self.run_command(ctx, c);
            } else if let Some(&item) = at.checked_sub(cmds.len()).and_then(|k| hits.get(k)) {
                self.palette_pick(item);
            } else if colon && query.len() > 1 {
                self.tell(format!("{} {query}", self.tr("Not a command:", "Kein Befehl:")), None);
                self.palette = None;
            }
            return;
        }
        let de = self.de();
        let command = self.tr("Command", "Befehl");
        let rows: Vec<(Result<Item, crate::commands::Command>, String, String, &'static str)> = cmds
            .iter()
            .map(|&c| (Err(c), c.label(de).to_string(), format!(":{}", c.ex()), command))
            .chain(hits.iter().map(|&i| (Ok(i), i.label(de), self.item_value(i), i.topic().title(de))))
            .take(shown)
            .collect();
        let hint = format!("{}  ({})", self.tr("Search settings and shortcuts, or a command (:q)…", "Einstellungen und Tastenkürzel suchen, oder ein Befehl (:q)…"), self.settings.binding(Action::Palette).label());
        let none = self.tr("Nothing found", "Nichts gefunden");
        let Some(p) = self.palette.as_mut() else { return };
        let mut picked = None;
        let area = egui::Area::new(egui::Id::unique("onecoat-palette")).anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 90.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                ui.set_width(560.0);
                let before = p.query.clone();
                let r = ui.add(egui::TextEdit::singleline(&mut p.query).hint_text(hint).font(FontId::proportional(16.0)).desired_width(f32::INFINITY));
                if std::mem::take(&mut p.focus) {
                    r.request_focus();
                }
                if p.query != before {
                    p.at = 0;
                }
                ui.add_space(6.0);
                if rows.is_empty() {
                    ui.label(egui::RichText::new(none).color(Color32::from_gray(110)));
                }
                for (k, (item, label, value, topic)) in rows.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                    if k == p.at || resp.hovered() {
                        ui.painter().rect_filled(rect, 4.0, if k == p.at { Color32::from_rgb(0xe8, 0xe0, 0xf2) } else { Color32::from_black_alpha(10) });
                    }
                    ui.painter().text(rect.left_center() + Vec2::new(10.0, 0.0), egui::Align2::LEFT_CENTER, label, FontId::proportional(14.5), Color32::from_gray(25));
                    let right = ui.painter().text(rect.right_center() - Vec2::new(10.0, 0.0), egui::Align2::RIGHT_CENTER, value, FontId::proportional(14.0), ACCENT);
                    ui.painter().text(Pos2::new(right.left() - 14.0, rect.center().y), egui::Align2::RIGHT_CENTER, *topic, FontId::proportional(11.5), Color32::from_gray(140));
                    if resp.clicked() {
                        picked = Some(*item);
                    }
                }
            });
        });
        // A click elsewhere closes it.
        if ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|q| !area.response.rect.contains(q)) {
            self.palette = None;
            return;
        }
        if let Some(Err(c)) = picked {
            self.palette = None;
            self.run_command(ctx, c);
            return;
        }
        if let Some(Ok(item)) = picked {
            self.palette_pick(item);
            if let Some(p) = self.palette.as_mut() {
                p.focus = true;
            }
        }
    }

    /// One setting's row in the settings window; whether it changed (to be saved).
    fn settings_row(&mut self, ui: &mut egui::Ui, item: Item, de: bool) -> bool {
        let mut changed = false;
        let label = item.label(de);
        match item {
            Item::Toggle(t) => {
                let mut s = self.settings.clone();
                let mut on = *toggle_mut(&mut s, t);
                if super::helpui::mark(item.key(), ui.checkbox(&mut on, &label)).on_hover_text(item.help()).changed() {
                    self.set_toggle(t, on);
                }
                let note = match t {
                    Toggle::SmartSync if self.settings.smart_sync => Some(self.tr("The note is saved on its own; changes other devices make to it are merged in.", "Die Notiz speichert sich selbst; was andere Geräte ändern, wird eingearbeitet.").to_string()),
                    Toggle::SmartSync => Some(self.tr("Manual saving: the note is written only with the Save shortcut, over whatever the file holds. Earlier versions stay in the history.", "Von Hand speichern: die Notiz wird nur mit dem Speichern-Kürzel geschrieben, über das, was in der Datei steht. Frühere Fassungen bleiben im Verlauf.").to_string()),
                    Toggle::UsageMetrics if !self.settings.usage_metrics && self.settings.profile.as_deref().and_then(crate::profile::profile).is_some_and(|p| p.reminders) => Some(self.tr("Off: the reminders of learnt shortcuts are paused, since they read these counts.", "Aus: die Erinnerungen an gelernte Kürzel ruhen, denn sie lesen diese Zählung.").to_string()),
                    Toggle::GpuStrokes => self.gpu.failed().map(|why| format!("The graphics card could not draw strokes, so they are drawn on the processor until OneCoat restarts ({why}).")),
                    _ => None,
                };
                if let Some(n) = note {
                    ui.label(egui::RichText::new(n).color(Color32::from_gray(90)));
                }
                if t == Toggle::UsageMetrics && self.settings.debug && ui.button(self.tr("Show as a chart…", "Als Diagramm zeigen…")).on_hover_text(self.tr("Debug mode: the counts as bars, to export or reset", "Debug-Modus: die Zählung als Balken, zum Exportieren oder Zurücksetzen")).clicked() {
                    self.open_metrics_chart();
                }
            }
            Item::Language => {
                let row = ui.horizontal(|ui| {
                    ui.label(&label).on_hover_text(item.help());
                    for l in crate::when::Language::ALL {
                        changed |= ui.radio_value(&mut self.settings.language, l, l.label()).changed();
                    }
                });
                super::helpui::mark(item.key(), row.response);
            }
            Item::NewNoteKind => {
                let de = self.de();
                let row = ui.horizontal(|ui| {
                    ui.label(&label).on_hover_text(item.help());
                    for k in crate::settings::NoteKind::ALL {
                        changed |= ui.radio_value(&mut self.settings.new_note, k, k.label(de)).changed();
                    }
                });
                super::helpui::mark(item.key(), row.response);
            }
            Item::NotesWidth => {
                let r = crate::settings::NOTES_WIDTH_RANGE;
                let mut inches = self.settings.notes_width / 96.0;
                let resp = super::helpui::mark(item.key(), ui.add(egui::Slider::new(&mut inches, r.start() / 96.0..=r.end() / 96.0).text(label).suffix(" in").fixed_decimals(1).step_by(0.1))).on_hover_text(item.help());
                if resp.changed() {
                    self.settings.notes_width = inches * 96.0;
                    changed = true;
                }
            }
            Item::DrawingClearance => changed |= super::helpui::mark(item.key(), ui.add(egui::Slider::new(&mut self.settings.drawing_clearance_mm, crate::settings::CLEARANCE_RANGE).text(label).suffix(" mm").step_by(0.5).fixed_decimals(1))).on_hover_text(item.help()).changed(),
            Item::ScrollSpeed => changed |= super::helpui::mark(item.key(), ui.add(egui::Slider::new(&mut self.settings.scroll_speed, crate::settings::SPEED_RANGE).text(label).suffix("×").fixed_decimals(2))).on_hover_text(item.help()).changed(),
            Item::SpeedPen => {
                let de = self.de();
                let rgba = self.brushes[crate::draw::Kind::Pen as usize].rgba;
                let row = ui.vertical(|ui| {
                    ui.label(&label).on_hover_text(item.help());
                    let (mut sp, mut w) = (self.settings.speed_pen, self.settings.pen_width);
                    let (c, _) = super::speed_pen_ui(ui, &mut sp, &mut w, de, rgba);
                    if c {
                        self.settings.speed_pen = sp;
                        self.settings.pen_width = w;
                        changed = true;
                    }
                });
                super::helpui::mark(item.key(), row.response);
            }
            Item::TapDelays => {
                let r = crate::settings::TAP_DELAY_RANGE;
                let secs = r.start() / 1000.0..=r.end() / 1000.0;
                let (wait, rest) = if self.de() { ("Warten auf die Bewegung", "Ruhe beendet den Strich") } else { ("Wait for the move", "Rest ends the stroke") };
                let row = ui.vertical(|ui| {
                    ui.label(&label).on_hover_text(item.help());
                    let (mut a, mut p) = (self.settings.tap_arm_ms / 1000.0, self.settings.tap_pause_ms / 1000.0);
                    let ca = ui.add(egui::Slider::new(&mut a, secs.clone()).text(wait).suffix(" s").fixed_decimals(2).step_by(0.05)).changed();
                    let cp = ui.add(egui::Slider::new(&mut p, secs).text(rest).suffix(" s").fixed_decimals(2).step_by(0.05)).changed();
                    if ca || cp {
                        self.settings.tap_arm_ms = (a * 1000.0).round();
                        self.settings.tap_pause_ms = (p * 1000.0).round();
                        changed = true;
                    }
                });
                super::helpui::mark(item.key(), row.response);
            }
            Item::Shortcut(_) | Item::Fixed(_) => {}
        }
        changed
    }

    /// The About tab (INTENTIONS 103): the version, what changed in it, the licences.
    fn about_ui(&mut self, ui: &mut egui::Ui, de: bool, h: f32) {
        let v = env!("CARGO_PKG_VERSION");
        let grey = Color32::from_gray(90);
        egui::ScrollArea::vertical().id_salt("about").max_height(h * 0.75).auto_shrink([false, false]).show(ui, |ui| {
            ui.label(egui::RichText::new(format!("OneCoat {v}")).size(22.0).strong().color(ACCENT)).on_hover_text("The version of this OneCoat build");
            ui.label(egui::RichText::new(self.tr("An editor for xnotes notes that keeps in step with the folder as it changes.", "Ein Editor für xnotes-Notizen, der mit dem Ordner Schritt hält, wenn er sich ändert.")).color(grey));
            ui.add_space(10.0);
            ui.heading(format!("{} {v}", self.tr("New in", "Neu in")));
            let changes = crate::about::changes(v, de);
            if changes.is_empty() {
                ui.label(egui::RichText::new(self.tr("No list for this version.", "Für diese Version gibt es keine Liste.")).color(grey));
            }
            for c in changes {
                ui.horizontal_wrapped(|ui| {
                    ui.label("•");
                    ui.label(c);
                });
            }
            ui.add_space(10.0);
            ui.heading(self.tr("Licence", "Lizenz"));
            ui.label(self.tr(
                "OneCoat is free software: you may use, study, share and change it under the GNU General Public License, version 3 or (at your choice) any later version (GPL-3.0-or-later). It comes with ABSOLUTELY NO WARRANTY.",
                "OneCoat ist freie Software: Sie dürfen sie unter der GNU General Public License, Version 3 oder (nach Ihrer Wahl) jeder späteren Version (GPL-3.0-or-later), nutzen, untersuchen, weitergeben und ändern. Sie kommt OHNE JEDE GEWÄHRLEISTUNG.",
            ));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(self.tr("It contains works by others, under their own licences:", "Sie enthält Werke anderer unter deren eigenen Lizenzen:")).strong());
            egui::Grid::new("about-third-party").striped(true).num_columns(2).show(ui, |ui| {
                for (what, lic) in crate::about::third_party(de) {
                    ui.label(what);
                    ui.label(egui::RichText::new(lic).color(grey));
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            for (title, text, id) in [
                (self.tr("The GNU General Public License, full text", "Die GNU General Public License, voller Text"), crate::about::LICENSE_TEXT, "about-gpl"),
                (self.tr("Notices and licence texts of the works above", "Hinweise und Lizenztexte der Werke oben"), crate::about::NOTICES, "about-notices"),
            ] {
                egui::CollapsingHeader::new(title).id_salt(id).show(ui, |ui| {
                    let lines: Vec<&str> = text.lines().collect();
                    let row = ui.text_style_height(&egui::TextStyle::Monospace);
                    egui::ScrollArea::vertical().id_salt((id, "text")).max_height(h * 0.4).show_rows(ui, row, lines.len(), |ui, range| {
                        for l in &lines[range] {
                            ui.label(egui::RichText::new(*l).monospace().size(11.0));
                        }
                    });
                });
            }
        });
    }

    /// The settings window: a search field, then every setting and shortcut under its topic.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let de = self.de();
        let mut open = true;
        let mut changed = false;
        let file = Settings::default_file();
        let title = self.tr("Settings", "Einstellungen");
        let h = ctx.content_rect().height();
        egui::Window::new(title).id(egui::Id::unique("onecoat-settings")).open(&mut open).collapsible(false).default_width(600.0).default_height(h * 0.8).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let settings = self.tr("Settings", "Einstellungen").to_string();
                let about = self.tr("About", "Über").to_string();
                if super::helpui::mark("settings.tab", ui.selectable_label(!self.settings_about, settings)).clicked() {
                    self.settings_about = false;
                }
                if super::helpui::mark("settings.about", ui.selectable_label(self.settings_about, about)).clicked() {
                    self.settings_about = true;
                }
            });
            ui.separator();
            if self.settings_about {
                self.about_ui(ui, de, h);
                return;
            }
            let hint = format!("{}  ({})", self.tr("Search settings and shortcuts…", "Einstellungen und Tastenkürzel suchen…"), self.settings.binding(Action::Palette).label());
            let r = super::helpui::mark("settings.search", ui.add(egui::TextEdit::singleline(&mut self.settings_query).hint_text(hint).font(FontId::proportional(15.0)).desired_width(f32::INFINITY)));
            if std::mem::take(&mut self.settings_focus) {
                r.request_focus();
            }
            ui.separator();
            let query = self.settings_query.trim().to_string();
            let hits = search(&query);
            // In the window's order; the smoothing only in debug mode, unless searched for.
            let shown: Vec<Item> = Item::all().into_iter().filter(|i| hits.contains(i) && (!query.is_empty() || !i.debug_only() || self.settings.debug)).collect();
            egui::ScrollArea::vertical().max_height(h * 0.7).auto_shrink([false, false]).show(ui, |ui| {
                if shown.is_empty() {
                    ui.label(egui::RichText::new(self.tr("Nothing found", "Nichts gefunden")).color(Color32::from_gray(110)));
                }
                for topic in Topic::ALL {
                    let items: Vec<Item> = shown.iter().copied().filter(|i| i.topic() == topic).collect();
                    if items.is_empty() {
                        continue;
                    }
                    ui.add_space(6.0);
                    ui.heading(topic.title(de));
                    if topic.is_mode() {
                        ui.label(egui::RichText::new(topic.when(de)).color(Color32::from_gray(90)));
                    }
                    for &i in items.iter().filter(|i| !matches!(i, Item::Shortcut(_) | Item::Fixed(_))) {
                        changed |= self.settings_row(ui, i, de);
                    }
                    let keys: Vec<Item> = items.iter().copied().filter(|i| matches!(i, Item::Shortcut(_) | Item::Fixed(_))).collect();
                    if !keys.is_empty() {
                        egui::Grid::new(("shortcuts", topic.title(false))).striped(true).num_columns(2).min_col_width(260.0).show(ui, |ui| {
                            for item in keys {
                                let a = match item {
                                    Item::Fixed(f) => {
                                        super::helpui::mark(item.key(), ui.label(f.label(de))).on_hover_text(item.help());
                                        ui.label(egui::RichText::new(f.keys()).color(Color32::from_gray(70))).on_hover_text(self.tr("Fixed: cannot be changed", "Fest: nicht änderbar"));
                                        ui.end_row();
                                        continue;
                                    }
                                    Item::Shortcut(a) => a,
                                    _ => continue,
                                };
                                super::helpui::mark(Item::Shortcut(a).key(), ui.label(if de { a.label_de() } else { a.label() })).on_hover_text(Item::Shortcut(a).help());
                                let text = if self.rebinding == Some(a) { format!("{} {}", self.tr("Press the keys…", "Tasten drücken…"), self.recorder.so_far()) } else { self.settings.binding(a).label() };
                                if ui.selectable_label(self.rebinding == Some(a), text).clicked() {
                                    self.rebinding = if self.rebinding == Some(a) { None } else { Some(a) };
                                    self.recorder = Default::default();
                                }
                                ui.end_row();
                            }
                        });
                    }
                    if topic == Topic::Debug && self.settings.debug && (query.is_empty() || "input log eingabe protokoll".contains(&query.to_lowercase())) {
                        self.input_log_ui(ui, ctx);
                    }

                }
                ui.add_space(8.0);
                if query.is_empty() {
                    ui.label(egui::RichText::new(self.tr("Click a shortcut, then press the new keys: one to three presses one after the other (Ctrl+W H); a short pause ends them (Esc: keep the old one). A key another action in the same mode had moves over to it.", "Ein Kürzel anklicken, dann die neuen Tasten drücken: ein bis drei Tasten nacheinander (Strg+W H); eine kurze Pause beendet sie (Esc: das alte behalten). Hatte eine andere Aktion im selben Modus die Tasten, bekommt sie das alte Kürzel.")).color(Color32::from_gray(90)));
                    if ui.button(self.tr("Reset shortcuts", "Tastenkürzel zurücksetzen")).clicked() {
                        self.settings.reset_keys();
                        self.rebinding = None;
                        changed = true;
                    }
                }
                if let Some(f) = &file {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("{} {}", self.tr("Kept in", "Gespeichert in"), crate::platform::shown_path(f, crate::platform::home().as_deref()))).size(11.0).color(Color32::from_gray(120)));
                }
            });
        });
        if changed {
            self.save_settings();
            self.apply_settings();
        }
        if !open {
            self.settings_open = false;
            self.rebinding = None;
        }
    }

    /// Debug: recording what the touchpad, wheel and pointer send.
    fn input_log_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Input log").strong());
        ui.label(egui::RichText::new("Records what the touchpad, wheel and pointer send (moves, clicks and taps, touches) and how the page moves and reads them. Start it, do the gesture that feels wrong, stop it, and copy the log.").color(Color32::from_gray(90)));
        let now = ctx.input(|i| i.time);
        ui.horizontal(|ui| {
            let rec = self.input_log.recording();
            if ui.button(if rec { "Stop recording" } else { "Start recording" }).clicked() {
                self.input_log.set_recording(!rec, now);
            }
            ui.label(format!("{} events", self.input_log.len()));
            if rec {
                ui.label(egui::RichText::new("● recording").color(Color32::from_rgb(200, 30, 30)));
            }
        });
        ui.horizontal(|ui| {
            let has = !self.input_log.is_empty();
            if ui.add_enabled(has, egui::Button::new("Copy log")).clicked() {
                ctx.copy_text(self.input_log.text(&self.log_header(ctx)));
                self.status = format!("Input log copied ({} events)", self.input_log.len());
            }
            if ui.add_enabled(has, egui::Button::new("Save log to a file")).clicked() {
                let dir = crate::platform::home().unwrap_or_else(std::env::temp_dir);
                let f = dir.join(format!("onecoat-input-log-{}.txt", crate::sync::history::now_ms()));
                self.status = match std::fs::write(&f, self.input_log.text(&self.log_header(ctx))) {
                    Ok(()) => format!("Input log saved to {}", f.display()),
                    Err(e) => format!("Cannot save the log to {}: {e}", f.display()),
                };
            }
            if ui.add_enabled(has, egui::Button::new("Clear")).clicked() {
                self.input_log.clear();
            }
        });
    }
}
