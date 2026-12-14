// SPDX-License-Identifier: GPL-3.0-or-later
//! Desks (INTENTIONS 147): Ctrl+W A <digit> keeps the split view in a slot, Ctrl+W <digit>
//! brings it back; View → Desks does both with the mouse. The file is `crate::desks`.

use super::*;
use crate::desks::Desks;
use crate::split::Side;

impl App {
    /// The notes shown now: left and right (right is none with one note).
    fn desk_now(&mut self) -> Option<(PathBuf, Option<PathBuf>)> {
        let here = self.selected.clone()?;
        let Some((s, _)) = self.split.as_ref() else { return Some((here, None)) };
        let side = s.active();
        let mut other = None;
        self.with_parked(|app| other = app.selected.clone());
        Some(match (side, other) {
            (Side::Left, o) => (here, o),
            (Side::Right, Some(o)) => (o, Some(here)),
            (Side::Right, None) => (here, None),
        })
    }

    /// Ctrl+W A <digit>: keep what is shown in desk [slot].
    pub(super) fn desk_save(&mut self, slot: u8) {
        self.count("desk_save", true);
        let Some((left, right)) = self.desk_now() else {
            let msg = self.tr("No note is open to keep in a desk.", "Keine Notiz offen, die in einen Schreibtisch käme.").to_string();
            self.tell(msg, None);
            return;
        };
        let mut desks = Desks::load(&self.root);
        desks.put(slot, &self.root, &left, right.as_deref());
        if let Err(e) = desks.save(&self.root) {
            self.tell(format!("{} {slot}: {e}", self.tr("Could not keep desk", "Schreibtisch nicht abgelegt")), None);
            return;
        }
        if right.is_none() {
            // The owner: saved, but desks are meant for split views.
            let msg = self.tr("Kept in desk {n}. Tip: desks are meant for two notes side by side.", "In Schreibtisch {n} abgelegt. Tipp: Schreibtische sind für zwei Notizen nebeneinander gedacht.");
            self.tell(msg.replace("{n}", &slot.to_string()), None);
        } else {
            let msg = self.tr("Kept in desk {n}.", "In Schreibtisch {n} abgelegt.");
            self.tell_ok(msg.replace("{n}", &slot.to_string()));
        }
    }

    /// Ctrl+W <digit>: bring back desk [slot]; an empty one only warns.
    pub(super) fn desk_load(&mut self, ctx: &egui::Context, slot: u8) {
        self.count("desk_load", true);
        let Some((left, right)) = Desks::load(&self.root).paths(slot, &self.root) else {
            let msg = self.tr("Desk {n} is empty.", "Schreibtisch {n} ist leer.");
            self.tell(msg.replace("{n}", &slot.to_string()), None);
            return;
        };
        let gone: Vec<String> = [Some(&left), right.as_ref()].into_iter().flatten().filter(|p| !p.exists()).map(|p| p.file_stem().unwrap_or_default().to_string_lossy().into_owned()).collect();
        let (left, right) = match (left.exists(), right.filter(|r| r.exists())) {
            (true, r) => (left, r),
            (false, Some(r)) => (r, None),
            (false, None) => {
                let msg = self.tr("The notes of desk {n} are gone:", "Die Notizen von Schreibtisch {n} gibt es nicht mehr:");
                self.tell(format!("{} {}", msg.replace("{n}", &slot.to_string()), gone.join(", ")), None);
                return;
            }
        };
        // Both notes fill the width once shown, as with Ctrl+Shift+Plus (INTENTIONS 160).
        let canon = |p: &PathBuf| p.canonicalize().unwrap_or_else(|_| p.clone());
        match right {
            Some(r) => {
                let (lc, rc) = (canon(&left), canon(&r));
                self.open_pair(ctx, left, r);
                if self.split.is_some() {
                    self.fit_desk = Some(lc);
                    self.with_parked(|app| app.fit_desk = Some(rc));
                }
            }
            None => {
                if self.split.is_some() {
                    if self.unsaved_stays() {
                        return;
                    }
                    self.close_side();
                }
                let lc = canon(&left);
                self.select(ctx, left);
                self.set_pane(crate::panes::Pane::Content);
                self.fit_desk = Some(lc);
            }
        }
        if !gone.is_empty() {
            let msg = self.tr("Not found any more:", "Nicht mehr gefunden:");
            self.tell(format!("{msg} {}", gone.join(", ")), None);
        }
    }

    /// View → Desks: the ten desks to bring back, and keeping the view shown in one.
    pub(super) fn desks_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let title = self.tr("Desks", "Schreibtische");
        let tip = format!("{} ({} 0–9, {} 0–9)", self.tr("Split views kept for later", "Geteilte Ansichten für später"), self.settings.binding(Action::DeskLoad).label(), self.settings.binding(Action::DeskSave).label());
        let resp = ui.menu_button(title, |ui| {
            let desks = Desks::load(&self.root);
            let name = |s: &str| Path::new(s).file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let mut load = None;
            for n in 0..10u8 {
                let label = match desks.get(n) {
                    Some(d) => format!("{n}   {} | {}", name(&d.left), d.right.as_deref().map(name).unwrap_or_else(|| "—".into())),
                    None => format!("{n}   {}", self.tr("(empty)", "(leer)")),
                };
                if ui.add_enabled(desks.get(n).is_some(), egui::Button::new(label)).clicked() {
                    load = Some(n);
                    ui.close();
                }
            }
            ui.separator();
            let mut save = None;
            ui.menu_button(self.tr("Keep the view in …", "Ansicht ablegen in …"), |ui| {
                for n in 0..10u8 {
                    if ui.button(format!("{n}")).clicked() {
                        save = Some(n);
                        ui.close();
                    }
                }
            });
            if let Some(n) = save {
                self.desk_save(n);
            }
            if let Some(n) = load {
                self.desk_load(ctx, n);
            }
        });
        helpui::mark("view.desks", resp.response.on_hover_text(tip));
    }
}
