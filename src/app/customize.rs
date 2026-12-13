// SPDX-License-Identifier: GPL-3.0-or-later
//! The window's side of the customize mode ("Neu hier", INTENTIONS 59): the tab, the wizard's
//! window, learning shortcuts from keys pressed while typing into the practice note, the reminders,
//! printing the shortcuts, and exporting or importing settings.json. What it shows and decides is
//! in [crate::profile]; the log of shortcuts in [crate::usage].

use super::*;
use crate::profile::{Goto, Stage, Step, Wizard, WELCOME};
use crate::settings::{learnable, Binding, Unlearnable};

/// The customize mode while it is open.
pub(super) struct Customize {
    pub wizard: Wizard,
    /// What the last key pressed came to ("Ctrl+1 makes a heading 1 now").
    pub said: String,
}

/// How often at most a reminder comes up.
const REMINDER_EVERY: Duration = Duration::from_secs(15 * 60);

/// Do [a] to the flow being typed into.
pub(super) fn apply_flow_action(t: &mut crate::flowtype::FlowTyping, frame: &crate::flowlayout::FlowFrame, a: Action) {
    use crate::flow::{CharStyle, ListKind};
    match a {
        Action::Heading1 => t.toggle_heading(1),
        Action::Heading2 => t.toggle_heading(2),
        Action::Heading3 => t.toggle_heading(3),
        Action::Bold => t.format_shortcut(frame, |s| s.bold, |s, on| CharStyle { bold: on, ..s.clone() }),
        Action::Italic => t.format_shortcut(frame, |s| s.italic, |s, on| CharStyle { italic: on, ..s.clone() }),
        Action::Underline => t.format_shortcut(frame, |s| s.underline, |s, on| CharStyle { underline: on, ..s.clone() }),
        Action::BulletList => t.toggle_list(ListKind::Bullet),
        Action::NumberedList => t.toggle_list(ListKind::Ordered),
        _ => {}
    }
}

impl App {
    pub(super) fn de(&self) -> bool {
        self.settings.language == crate::when::Language::German
    }

    /// Open the customize mode: from the start (a new practice note) or, [resume], where it was left.
    pub(super) fn start_customize(&mut self, ctx: &egui::Context, resume: bool) {
        self.count("customize", false);
        let wizard = if resume { Wizard::resume(&self.settings) } else { None };
        let resumed = wizard.is_some();
        self.customize = Some(Customize { wizard: wizard.unwrap_or_default(), said: String::new() });
        self.practice_note(ctx, !resumed);
        self.enter_stage();
    }

    /// Make the practice note ([fresh]) or open the one made last, in the folder chosen.
    fn practice_note(&mut self, ctx: &egui::Context, fresh: bool) {
        if self.watch.is_none() {
            self.status = self.tr("Open a vault first: the practice note goes into it", "Öffne zuerst einen Tresor: die Übungsnotiz kommt dort hinein").into();
            return;
        }
        let dir = self.target_folder();
        let existing = dir.join(format!("{}.xnote", crate::profile::PRACTICE_TITLE));
        if !fresh && existing.is_file() {
            self.open_note(ctx, existing);
            return;
        }
        let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        match crate::create::write_note(&dir, crate::profile::PRACTICE_TITLE, &crate::profile::practice_note(&created)) {
            Ok(p) => self.show_new_note(ctx, p, false),
            Err(e) => self.status = format!("Cannot make the practice note: {e}"),
        }
    }

    /// A step to learn on: the Text tool, so a click puts the caret into the note.
    fn enter_stage(&mut self) {
        let Some(c) = self.customize.as_mut() else { return };
        c.said.clear();
        if c.wizard.learning().is_some() && self.tool != Tool::Text {
            self.commit_typing();
            self.tool = Tool::Text;
        }
        self.save_settings();
    }

    /// The flow of the note open now, as typed so far.
    fn flow_now(&self) -> Option<crate::flow::TextFlow> {
        let shown = self.open.as_ref()?;
        match &self.flow_typing {
            Some(t) if self.flow_note == shown.path => Some(t.flow.clone()),
            _ => shown.flow_text.as_deref().cloned(),
        }
    }

    /// A key pressed while typing into the flow, during a step that learns a shortcut. Returns the
    /// action to run when the key became its shortcut.
    pub(super) fn learn_key(&mut self, key: egui::Key, m: egui::Modifiers) -> Option<Action> {
        let a = self.customize.as_ref()?.wizard.learning()?;
        let de = self.de();
        match learnable(key, m) {
            Ok(b) => {
                let swapped = self.settings.set_binding(a, b);
                self.usage.learned(a, crate::metrics::today());
                self.save_usage();
                self.save_settings();
                let mut said = if de { format!("{} macht jetzt: {}", german_keys(&b), a.label_de()) } else { format!("{} now does: {}", b.label(), a.label()) };
                if let Some(o) = swapped {
                    let ob = self.settings.binding(o);
                    said += &if de { format!("\n({} hat dafür {} bekommen.)", o.label_de(), german_keys(&ob)) } else { format!("\n({} got {} instead.)", o.label(), ob.label()) };
                }
                if let Some(c) = self.customize.as_mut() {
                    c.said = said;
                }
                Some(a)
            }
            Err(Unlearnable::Reserved) if m.ctrl || m.command || m.alt => {
                if let Some(c) = self.customize.as_mut() {
                    c.said = Unlearnable::Reserved.explain(de).into();
                }
                None
            }
            Err(_) => None,
        }
    }

    /// A shortcut was pressed: counted for the usage metrics.
    pub(super) fn record_use(&mut self, a: Action) {
        self.count(a.id(), true);
    }

    /// The OneCoat event [id] was used (by its shortcut or else by a button or menu): counted
    /// while the usage metrics are on. Never keys, positions or text, only the event's name.
    pub(super) fn count(&mut self, id: &str, shortcut: bool) {
        if !self.settings.usage_metrics {
            return;
        }
        self.metrics.record(id, shortcut, crate::metrics::today());
        self.save_metrics();
    }

    pub(super) fn save_metrics(&mut self) {
        if let Some(f) = crate::metrics::Metrics::default_file() {
            let _ = self.metrics.save(&f);
        }
    }

    /// The counts of usage.json from before 0.30 go into the metrics, once, and usage.json is
    /// rewritten to hold only the learnt and reminded dates.
    pub(super) fn carry_over_usage(&mut self) {
        let Some(f) = crate::usage::Usage::default_file() else { return };
        let old = crate::usage::Usage::read(&f);
        let had_counts = old.as_object().is_some_and(|o| o.values().any(|e| e.get("count").is_some()));
        if !had_counts {
            return;
        }
        if self.settings.usage_metrics {
            crate::usage::Usage::carry_over(&old, &mut self.metrics);
            self.save_metrics();
        }
        self.save_usage();
    }

    fn save_usage(&mut self) {
        if let Some(f) = crate::usage::Usage::default_file() {
            let _ = self.usage.save(&f);
        }
    }

    /// The "Neu hier" tab's buttons.
    pub(super) fn new_here_ribbon(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let big = |s: &str| egui::Button::new(egui::RichText::new(s).size(13.5)).min_size(Vec2::new(0.0, 30.0));
        let open = self.customize.is_some();
        if super::helpui::mark("newhere.customize", ui.add_enabled(!open, big(self.tr("Customize…", "Einrichten…")))).on_hover_text(self.tr("Tell OneCoat who you are; it sets the shortcuts with you on a practice note", "Sag OneCoat, wer du bist; es legt mit dir auf einer Übungsnotiz die Tastenkürzel fest")).clicked() {
            self.start_customize(ctx, false);
        }
        if self.settings.tutorial.is_some() && ui.add_enabled(!open, big(self.tr("Continue the tutorial", "Tutorial fortsetzen"))).clicked() {
            self.start_customize(ctx, true);
        }
        ui.add_space(8.0);
        if super::helpui::mark("newhere.print", ui.add(big(self.tr("Print shortcuts", "Shortcuts ausdrucken")))).on_hover_text(self.tr("All shortcuts as a PDF, opened to print", "Alle Tastenkürzel als PDF, zum Ausdrucken geöffnet")).clicked() {
            self.print_shortcuts(ctx);
        }
        ui.add_space(8.0);
        if super::helpui::mark("newhere.export", ui.add(big(self.tr("Export settings…", "Einstellungen exportieren…")))).on_hover_text("settings.json").clicked() {
            self.export_settings();
        }
        if super::helpui::mark("newhere.import", ui.add(big(self.tr("Import settings…", "Einstellungen importieren…")))).on_hover_text("settings.json").clicked() {
            self.ask_import_settings();
        }
    }

    /// The customize mode's window: the question or step, its mascot, and back / next / cancel.
    pub(super) fn customize_window(&mut self, ctx: &egui::Context) {
        let Some(c) = self.customize.as_ref() else { return };
        let de = self.de();
        let offers_print = self.settings.profile.as_deref().and_then(crate::profile::profile).is_some_and(|p| p.offers_print);
        let stage = c.wizard.stage;
        let said = c.said.clone();
        let can_back = c.wizard.can_back();
        let flow = self.flow_now();
        enum Do {
            Pick(usize),
            Answer(bool),
            Next,
            Back,
            Cancel,
            Close,
            Import,
            Export,
            Print,
            Video(String),
        }
        let mut todo = None;
        let title = if de { "Neu hier" } else { "New here" };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                let mascot = |ui: &mut egui::Ui, m: crate::profile::Mascot, size: f32| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                    crate::mascot::paint(ui.painter(), r, m);
                };
                match stage {
                    Stage::Choice(choice) => {
                        ui.add(egui::Label::new(egui::RichText::new(choice.question.get(de)).size(16.0).strong()).wrap());
                        ui.add_space(8.0);
                        for (i, o) in choice.options.iter().enumerate() {
                            ui.horizontal(|ui| {
                                match o.to {
                                    Goto::Profile(id) => match crate::profile::profile(id) {
                                        Some(p) => mascot(ui, p.mascot, 72.0),
                                        None => ui.add_space(72.0),
                                    },
                                    // A further question: its profiles' mascots, small.
                                    Goto::Choice(next) => {
                                        ui.vertical(|ui| {
                                            ui.set_width(72.0);
                                            ui.horizontal(|ui| {
                                                for n in next.options {
                                                    if let Goto::Profile(id) = n.to {
                                                        if let Some(p) = crate::profile::profile(id) {
                                                            mascot(ui, p.mascot, 34.0);
                                                        }
                                                    }
                                                }
                                            });
                                        });
                                    }
                                }
                                let b = egui::Button::new(egui::RichText::new(o.label.get(de)).size(14.5)).wrap().min_size(Vec2::new(360.0, 40.0));
                                if ui.add(b).clicked() {
                                    todo = Some(Do::Pick(i));
                                }
                            });
                            ui.add_space(4.0);
                        }
                        if std::ptr::eq(choice, &WELCOME) {
                            ui.add_space(4.0);
                            if ui.link(if de { "Ich habe schon eine settings.json: importieren…" } else { "I have a settings.json already: import…" }).clicked() {
                                todo = Some(Do::Import);
                            }
                        }
                    }
                    Stage::Step(p, i) => {
                        let prof = &crate::profile::PROFILES[p];
                        let step = &prof.steps[i];
                        ui.horizontal_top(|ui| {
                            mascot(ui, prof.mascot, 76.0);
                            ui.vertical(|ui| {
                                ui.set_width(370.0);
                                // The profile's short name stays in the docs; the window counts the steps.
                ui.label(egui::RichText::new(if de { format!("Schritt {} von {}", i + 1, prof.steps.len()) } else { format!("Step {} of {}", i + 1, prof.steps.len()) }).size(11.5).color(Color32::from_gray(120)));
                                let text = match step {
                                    Step::Say(t) => t,
                                    Step::Learn { text, .. } | Step::Ask { text, .. } | Step::Video { text, .. } => text,
                                };
                                ui.add(egui::Label::new(egui::RichText::new(text.get(de)).size(14.0)).wrap());
                            });
                        });
                        ui.add_space(6.0);
                        match step {
                            Step::Learn { action, check, .. } => {
                                let b = self.settings.binding(*action);
                                ui.label(if de { format!("Jetzt: {} = {}", action.label_de(), german_keys(&b)) } else { format!("Now: {} = {}", action.label(), b.label()) });
                                if !said.is_empty() {
                                    ui.label(egui::RichText::new(&said).color(Color32::from_rgb(16, 110, 16)));
                                }
                                match &flow {
                                    Some(f) if check.met(f) => {
                                        ui.label(egui::RichText::new(if de { "Geschafft! Weiter geht's." } else { "Done! On to the next." }).strong().color(Color32::from_rgb(16, 124, 16)));
                                    }
                                    Some(f) if !check.found(f) => {
                                        ui.label(egui::RichText::new(if de { "Diese Zeile ist nicht in der offenen Notiz. Öffne die Notiz „OneCoat Übung“." } else { "That line is not in the open note. Open the note \"OneCoat Übung\"." }).color(Color32::from_rgb(180, 90, 0)));
                                    }
                                    None => {
                                        ui.label(egui::RichText::new(if de { "Öffne die Notiz „OneCoat Übung“." } else { "Open the note \"OneCoat Übung\"." }).color(Color32::from_rgb(180, 90, 0)));
                                    }
                                    _ => {}
                                }
                            }
                            Step::Ask { yes, no, .. } => {
                                ui.horizontal(|ui| {
                                    if ui.add(egui::Button::new(egui::RichText::new(yes.get(de)).size(14.0)).min_size(Vec2::new(0.0, 34.0))).clicked() {
                                        todo = Some(Do::Answer(true));
                                    }
                                    if ui.add(egui::Button::new(egui::RichText::new(no.get(de)).size(14.0)).min_size(Vec2::new(0.0, 34.0))).clicked() {
                                        todo = Some(Do::Answer(false));
                                    }
                                });
                            }
                            Step::Video { video, .. } => {
                                if let Some(url) = crate::profile::video_url(video) {
                                    if ui.button(if de { "Video öffnen" } else { "Open the video" }).clicked() {
                                        todo = Some(Do::Video(url));
                                    }
                                } else {
                                    ui.label(egui::RichText::new(if de { "Das Video folgt bald." } else { "The video follows soon." }).italics());
                                }
                            }
                            Step::Say(_) => {}
                        }
                    }
                    Stage::Done => {
                        // Printing is offered only where the profile asks for it (the Rentner).
                        let print = offers_print;
                        ui.add(egui::Label::new(egui::RichText::new(if de { "Fertig! Deine Einstellungen sind gespeichert (settings.json)." } else { "Done! Your settings are saved (settings.json)." }).size(15.0).strong()).wrap());
                        let more = match (de, print) {
                            (true, true) => "Du kannst sie exportieren, um sie auf einem anderen Computer zu importieren, und deine Tastenkürzel ausdrucken. Alles findest du später im Reiter „Neu hier“.",
                            (true, false) => "Du kannst sie exportieren, um sie auf einem anderen Computer zu importieren. Das findest du später auch im Reiter „Neu hier“.",
                            (false, true) => "You can export them to import them on another computer, and print your shortcuts. All of it is in the \"New here\" tab later.",
                            (false, false) => "You can export them to import them on another computer. That is in the \"New here\" tab later too.",
                        };
                        ui.add(egui::Label::new(more).wrap());
                        ui.horizontal(|ui| {
                            if ui.button(if de { "Einstellungen exportieren…" } else { "Export settings…" }).clicked() {
                                todo = Some(Do::Export);
                            }
                            if print && ui.button(if de { "Shortcuts ausdrucken" } else { "Print shortcuts" }).clicked() {
                                todo = Some(Do::Print);
                            }
                        });
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add_enabled(can_back, egui::Button::new(if de { "< Zurück" } else { "< Back" })).clicked() {
                        todo = Some(Do::Back);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match stage {
                            Stage::Done => {
                                if ui.button(if de { "Schließen" } else { "Close" }).clicked() {
                                    todo = Some(Do::Close);
                                }
                            }
                            Stage::Step(p, i) => {
                                let step = &crate::profile::PROFILES[p].steps[i];
                                let done = match step {
                                    Step::Learn { check, .. } => flow.as_ref().is_some_and(|f| check.met(f)),
                                    _ => true,
                                };
                                if !matches!(step, Step::Ask { .. }) {
                                    let label = match (done, de) {
                                        (true, true) => "Weiter >",
                                        (true, false) => "Next >",
                                        (false, true) => "Überspringen >",
                                        (false, false) => "Skip >",
                                    };
                                    if ui.add(egui::Button::new(egui::RichText::new(label).strong())).clicked() {
                                        todo = Some(Do::Next);
                                    }
                                }
                                if ui.button(if de { "Abbrechen" } else { "Cancel" }).on_hover_text(if de { "Später im Reiter „Neu hier“ weitermachen" } else { "Carry on later in the \"New here\" tab" }).clicked() {
                                    todo = Some(Do::Cancel);
                                }
                            }
                            Stage::Choice(_) => {
                                if ui.button(if de { "Abbrechen" } else { "Cancel" }).clicked() {
                                    todo = Some(Do::Close);
                                }
                            }
                        }
                    });
                });
            });
        let Some(todo) = todo else { return };
        let settings = &mut self.settings;
        let Some(c) = self.customize.as_mut() else { return };
        match todo {
            Do::Pick(i) => c.wizard.pick(i, settings),
            Do::Answer(yes) => c.wizard.answer(yes, settings),
            Do::Next => c.wizard.next(settings),
            Do::Back => c.wizard.back(settings),
            Do::Cancel => {
                c.wizard.cancel(settings);
                self.customize = None;
                self.status = self.tr("Tutorial stopped: carry on in the \"New here\" tab", "Tutorial angehalten: im Reiter „Neu hier“ geht es weiter").into();
                self.save_settings();
                return;
            }
            Do::Close => {
                self.customize = None;
                self.save_settings();
                return;
            }
            Do::Import => {
                self.ask_import_settings();
                return;
            }
            Do::Export => {
                self.export_settings();
                return;
            }
            Do::Print => {
                self.print_shortcuts(ctx);
                return;
            }
            Do::Video(url) => {
                ctx.open_url(egui::OpenUrl::new_tab(url));
                return;
            }
        }
        self.enter_stage();
    }

    /// Now and then, for a profile that wants it, a learnt shortcut not used for a while.
    pub(super) fn reminder(&mut self, ctx: &egui::Context) {
        let wants = self.settings.profile.as_deref().and_then(crate::profile::profile).is_some_and(|p| p.reminders);
        // The reminders read the usage metrics: with those off, they stop.
        if !wants || !self.settings.usage_metrics || self.customize.is_some() {
            return;
        }
        let busy = ctx.input(|i| !i.events.is_empty() || i.pointer.any_down() || i.any_touches());
        if busy {
            self.last_input = Instant::now();
        }
        if self.reminder_shown.is_none() && self.reminder_checked.is_none_or(|t| t.elapsed() >= REMINDER_EVERY) {
            // Due, but the user is busy: wait, unmarked, until 5 s pass without input.
            if let Some(rest) = crate::usage::idle_wait(self.last_input.elapsed()) {
                ctx.request_repaint_after(rest);
                return;
            }
            self.reminder_checked = Some(Instant::now());
            let today = crate::metrics::today();
            if let Some(a) = self.usage.reminder(today, &self.metrics) {
                self.usage.reminded(a, today);
                self.save_usage();
                self.reminder_shown = Some(a);
            }
        }
        let Some(a) = self.reminder_shown else { return };
        let de = self.de();
        let b = self.settings.binding(a);
        let mut close = false;
        egui::Window::new(if de { "Erinnerung" } else { "Reminder" })
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(if de { format!("Weißt du noch? {} = {}", a.label_de(), german_keys(&b)) } else { format!("Remember? {} = {}", a.label(), b.label()) }).size(15.0));
                if ui.button("OK").clicked() {
                    close = true;
                }
            });
        if close {
            self.reminder_shown = None;
        }
    }

    /// Every shortcut, in the settings' order, as a PDF opened to print.
    pub(super) fn print_shortcuts(&mut self, ctx: &egui::Context) {
        self.count("print_shortcuts", false);
        let de = self.de();
        let rows: Vec<(String, String)> = Action::ALL
            .iter()
            .map(|a| {
                let b = self.settings.binding(*a);
                if de { (a.label_de().to_string(), german_keys(&b)) } else { (a.label().to_string(), b.label()) }
            })
            .collect();
        let title = if de { "Meine Tastenkürzel in OneCoat" } else { "My OneCoat shortcuts" };
        let pdf = crate::shortcutpdf::cheat_sheet(title, &rows);
        // Into Downloads, where people look for what they saved; an older sheet is not
        // written over ("… 2.pdf").
        let Some(dir) = crate::platform::downloads().or_else(|| Settings::default_file().and_then(|f| f.parent().map(Path::to_path_buf))) else { return };
        let path = dir.join(crate::create::free_name(&dir, if de { "OneCoat Tastenkürzel" } else { "OneCoat shortcuts" }, ".pdf"));
        let written = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, pdf));
        match written {
            Ok(()) => {
                // In the default browser, which opens the print dialog (the sheet asks for it);
                // without one found, whatever opens PDFs here.
                let shown_in = match crate::platform::open_in_browser(&path) {
                    Ok(name) => name,
                    Err(e) => {
                        if debug() {
                            eprintln!("onecoat: shortcut sheet: {e}; opening it the usual way");
                        }
                        ctx.open_url(egui::OpenUrl::new_tab(crate::platform::file_url(&path)));
                        self.tr("the PDF viewer", "dem PDF-Programm").to_string()
                    }
                };
                // Firefox opens the print dialog by itself; Chrome and its kin do not for a file.
                let text = if de {
                    format!("Tastenkürzel gespeichert unter {}, geöffnet in {shown_in}. Geht der Druckdialog nicht von selbst auf: Strg + P drücken.", crate::platform::shown_path(&path, crate::platform::home().as_deref()))
                } else {
                    format!("Shortcuts saved to {}, opened in {shown_in}. If the print dialog does not open by itself, press Ctrl+P.", crate::platform::shown_path(&path, crate::platform::home().as_deref()))
                };
                self.tell(text, Some(dir));
            }
            Err(e) => self.tell(format!("{} {}: {e}", self.tr("Cannot write", "Konnte nicht speichern:"), crate::platform::shown_path(&path, crate::platform::home().as_deref())), None),
        }
    }

    /// settings.json into Downloads ("onecoat-settings.json", "… 2.json" beside an older one),
    /// and a notice says where.
    pub(super) fn export_settings(&mut self) {
        self.count("export_settings", false);
        let json = serde_json::to_vec_pretty(&self.settings.to_json()).unwrap_or_default();
        let Some(dir) = crate::platform::downloads() else {
            self.tell(self.tr("Cannot export the settings: no home folder", "Einstellungen nicht exportiert: kein Home-Ordner").into(), None);
            return;
        };
        let path = dir.join(crate::create::free_name(&dir, "onecoat-settings", ".json"));
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, &json)) {
            Ok(()) => self.tell(format!("{} {}", self.tr("Settings exported to", "Einstellungen exportiert nach"), crate::platform::shown_path(&path, crate::platform::home().as_deref())), Some(dir)),
            Err(e) => self.tell(format!("{} {}: {e}", self.tr("Cannot write", "Konnte nicht speichern:"), crate::platform::shown_path(&path, crate::platform::home().as_deref())), None),
        }
    }

    pub(super) fn ask_import_settings(&mut self) {
        let start = crate::platform::home().unwrap_or_else(|| self.root.clone());
        let title = self.tr("Import settings", "Einstellungen importieren");
        self.settings_dialog = self.file_dialog(start, title, "JSON", Pick::Settings);
    }

    /// The settings from [path] become OneCoat's (anything broken in it keeps its default).
    pub(super) fn import_settings(&mut self, path: &Path) {
        self.count("import_settings", false);
        let read = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).map_err(|e| e.to_string()));
        match read {
            Ok(v) => {
                self.settings = Settings::from_json(&v);
                self.save_settings();
                self.apply_settings();
                self.tell(format!("{} {}", self.tr("Settings imported from", "Einstellungen importiert aus"), crate::platform::shown_path(path, crate::platform::home().as_deref())), None);
                if let Some(c) = self.customize.as_mut() {
                    c.wizard = Wizard::new();
                    c.wizard.stage = Stage::Done;
                }
            }
            Err(e) => self.tell(format!("{} {}: {e}", self.tr("Cannot import", "Kann nicht importieren:"), crate::platform::shown_path(path, crate::platform::home().as_deref())), None),
        }
    }

    /// The answers of the export and import dialogs.
    pub(super) fn settings_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(rx) = self.settings_dialog.take() {
            match self.dialog_answer(ctx, &rx, Pick::Settings) {
                None => self.settings_dialog = Some(rx),
                Some(Some(p)) => self.import_settings(&p),
                Some(None) => {}
            }
        }
    }
}

/// A shortcut as German keyboards label it: "Strg" for Ctrl.
pub(super) fn german_keys(b: &Binding) -> String {
    b.label().replace("Ctrl+", "Strg + ").replace("Alt+", "Alt + ").replace("Shift+", "Umschalt + ")
}
