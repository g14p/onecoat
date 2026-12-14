// SPDX-License-Identifier: GPL-3.0-or-later
//! Two notes side by side in the content pane, and the command line's commands (INTENTIONS 111).
//!
//! The note with the keys lives in the app's usual fields; the other one is [Parked] beside it,
//! and the two are swapped field by field when the keys move (Ctrl+W h / l, a click on the other
//! note). To draw the parked note it is swapped in for a moment with [App::passive] set, so it
//! shows but takes no keys and no edits. Which side has the keys: `crate::split`; what `:q` and
//! `:qa` do: `crate::commands`.

use super::*;
use crate::commands::{close_effect, CloseEffect, Command};
use crate::panes::{Pane, Step};
use crate::split::Side;

/// The fields that belong to one shown note, parked while the other note has the keys.
macro_rules! parked {
    ($ctx:ident; $($f:ident: $t:ty = $init:expr),* $(,)?) => {
        pub(super) struct Parked {
            $(pub(super) $f: $t),*
        }

        impl Parked {
            fn fresh($ctx: &egui::Context) -> Parked {
                Parked { $($f: $init),* }
            }
        }

        impl App {
            fn swap_parked(&mut self, p: &mut Parked) {
                $(std::mem::swap(&mut self.$f, &mut p.$f);)*
            }
        }
    };
}

parked! { ctx;
    open: Option<Shown> = None,
    selected: Option<PathBuf> = None,
    opening: Option<PathBuf> = None,
    opened_at: Option<Instant> = None,
    view: View = View::new(),
    canvas_rect: Rect = Rect::NOTHING,
    title_rect: Option<Rect> = None,
    flow_typing: Option<crate::flowtype::FlowTyping> = None,
    flow_vim: crate::vimkeys::Vim<crate::flowtype::FlowClip> = crate::vimkeys::Vim::new(),
    box_vim: crate::vimkeys::Vim<String> = crate::vimkeys::Vim::new(),
    box_undo: BoxUndo = BoxUndo::default(),
    flow_note: PathBuf = PathBuf::new(),
    flow_version: Option<u64> = None,
    flow_drag: bool = false,
    flow_moving: bool = false,
    flow_drop: Option<(usize, crate::flowlayout::Rect)> = None,
    sel: Option<Selection> = None,
    gesture: Option<Gesture> = None,
    typing: Option<Typing> = None,
    typing_focus: bool = false,
    save_at: Option<Instant> = None,
    hot_conflict: Option<usize> = None,
    search: Option<Search> = None,
    layout: Vec<Rect> = vec![],
    scale: f32 = BASE,
    content_origin: Pos2 = Pos2::ZERO,
    // Each note has its own workers: their results are matched to the note by generation.
    ink_worker: crate::inkwork::InkWorker = {
        let c = ctx.clone();
        crate::inkwork::InkWorker::start(move || c.request_repaint())
    },
    ink_pending: std::collections::VecDeque<crate::inkwork::Done> = Default::default(),
    templates: crate::templatework::TemplateWorker = crate::templatework::TemplateWorker::start(ctx.clone()),
    ahead_px: Option<f32> = None,
    ahead_for: Option<(u64, usize, u32)> = None,
    retry_at: Option<Instant> = None,
    // A desk was loaded: fit this note to the width once it is shown (INTENTIONS 160).
    fit_desk: Option<PathBuf> = None,
}

impl App {
    /// Do [f] with the parked note in the usual fields (and the one with the keys parked).
    pub(super) fn with_parked(&mut self, f: impl FnOnce(&mut App)) {
        let Some((s, mut parked)) = self.split.take() else { return };
        self.swap_parked(&mut parked);
        f(self);
        self.swap_parked(&mut parked);
        self.split = Some((s, parked));
    }

    /// `v` in the notes pane, or right-click a note → Split vertical left: [path] opens on the left
    /// beside the note shown, with the keys; the navigation panes hide. On the note shown (j and k
    /// show each note they reach) it stays on the left and the note shown before it opens right.
    pub(super) fn open_beside(&mut self, ctx: &egui::Context, path: PathBuf) {
        let path = path.canonicalize().unwrap_or(path);
        if self.open.is_none() || self.split.is_some() {
            self.select(ctx, path);
            self.set_pane(Pane::Content);
            return;
        }
        let before = self.last_note.clone().filter(|b| *b != path && b.exists());
        if let Some(before) = before.filter(|_| self.open.as_ref().is_some_and(|s| s.path == path)) {
            self.leave_note();
            self.split = Some((crate::split::Split::new(), Box::new(Parked::fresh(ctx))));
            self.with_parked(|app| app.select(ctx, before));
            self.set_pane(Pane::Content);
            return;
        }
        if self.open.as_ref().is_some_and(|s| s.path == path) {
            self.tell(self.tr("This note is shown already: pick another to open beside it.", "Diese Notiz ist schon offen: eine andere wählen, um sie daneben zu öffnen.").to_string(), None);
            return;
        }
        self.leave_note();
        let mut parked = Box::new(Parked::fresh(ctx));
        self.swap_parked(&mut parked);
        self.split = Some((crate::split::Split::new(), parked));
        self.select(ctx, path);
        self.set_pane(Pane::Content);
    }

    /// v with notes marked (s): [left] and [right] side by side, the keys on the left; a split
    /// already open is replaced (INTENTIONS 118).
    pub(super) fn open_pair(&mut self, ctx: &egui::Context, left: PathBuf, right: PathBuf) {
        let (left, right) = (left.canonicalize().unwrap_or(left), right.canonicalize().unwrap_or(right));
        if self.unsaved_stays() {
            return;
        }
        if self.split.is_some() {
            self.with_parked(|app| app.leave_note());
        }
        self.leave_note();
        self.split = Some((crate::split::Split::new(), Box::new(Parked::fresh(ctx))));
        self.with_parked(|app| app.select(ctx, right));
        self.select(ctx, left);
        self.set_pane(Pane::Content);
    }

    /// Shift+J / Shift+K in the content pane with two notes side by side: the other note pages,
    /// the keys stay here (INTENTIONS 118).
    pub(super) fn other_page_keys(&mut self, ctx: &egui::Context) {
        if self.split.is_none() || self.pane() != Pane::Content || !matches!(self.key_mode(ctx), crate::modes::Mode::Navigation(Pane::Content)) {
            return;
        }
        let (db, ub) = (self.settings.binding(Action::OtherPageDown), self.settings.binding(Action::OtherPageUp));
        let (down, up) = ctx.input_mut(|i| (crate::keyseq::take(&mut i.events, &db), crate::keyseq::take(&mut i.events, &ub)));
        let dir = down as i32 - up as i32;
        if dir != 0 {
            self.count("split_page_other", true);
            self.with_parked(|app| app.page_step(dir));
        }
    }

    /// Ctrl+W h / l with two notes side by side.
    pub(super) fn split_step(&mut self, s: Step) {
        let moved = self.split.as_mut().is_some_and(|(sp, _)| sp.step(s));
        if moved {
            self.swap_sides();
        }
    }

    /// The keys go to the other note (the split already says which side has them).
    fn swap_sides(&mut self) {
        let Some((s, mut parked)) = self.split.take() else { return };
        self.leave_note();
        self.swap_parked(&mut parked);
        self.split = Some((s, parked));
    }

    /// Both notes in the content pane: the parked one drawn first, only to be seen; the one with
    /// the keys framed.
    pub(super) fn canvas_split(&mut self, ui: &mut egui::Ui) {
        let full = ui.available_rect_before_wrap();
        let mid = full.center().x.round();
        let left = Rect::from_min_max(full.min, Pos2::new(mid - 2.0, full.max.y));
        let right = Rect::from_min_max(Pos2::new(mid + 2.0, full.min.y), full.max);
        let active = self.split.as_ref().map_or(Side::Left, |(s, _)| s.active());
        let (mine, theirs) = if active == Side::Left { (left, right) } else { (right, left) };
        self.passive = true;
        self.with_parked(|app| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(theirs), |ui| app.canvas_body(ui));
        });
        self.passive = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(mine), |ui| self.canvas_body(ui));
        let p = ui.painter();
        p.rect_filled(Rect::from_min_max(Pos2::new(mid - 2.0, full.min.y), Pos2::new(mid + 2.0, full.max.y)), 0.0, Color32::from_gray(190));
        p.rect_stroke(mine.shrink(1.0), 0.0, Stroke::new(2.0, ACCENT), egui::StrokeKind::Inside);
        if std::mem::take(&mut self.want_swap) {
            let to = if active == Side::Left { Step::Right } else { Step::Left };
            self.split_step(to);
            ui.ctx().request_repaint();
            return;
        }
        // Moving the mouse onto the other note gives it the keys (owner), unless a menu or a
        // dialog is open or the pointer is over something else drawn on top.
        let (pos, moved, held) = ui.input(|i| (i.pointer.hover_pos(), i.pointer.is_moving(), i.pointer.any_down()));
        let over_notes = pos.is_some_and(|p| full.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id())) && !egui::Popup::is_any_open(ui.ctx());
        let step = self.split.as_ref().and_then(|(s, _)| crate::split::hover_switch(s, pos.filter(|_| over_notes).map(|p| p.x), moved, held, [left.min.x, left.max.x], [right.min.x, right.max.x]));
        if let Some(to) = step {
            self.split_step(to);
            self.count("split_hover_focus", true);
            ui.ctx().request_repaint();
        }
    }

    /// With vim keys, `:` opens the command line (the palette) with the colon typed, wherever
    /// navigation is and in vim's normal mode in the text (INTENTIONS 111).
    pub(super) fn colon_key(&mut self, ctx: &egui::Context) {
        if !self.settings.vim_paging || self.palette.is_some() {
            return;
        }
        let ok = matches!(self.key_mode(ctx), crate::modes::Mode::Navigation(_) | crate::modes::Mode::Typing(crate::modes::Typing::VimNormal));
        if !ok {
            return;
        }
        // The default ":" comes as typed text (Shift and a key on most keyboards); a changed
        // shortcut as its key press.
        let b = self.settings.binding(Action::CommandLine);
        if b == Action::CommandLine.default_binding() {
            if !ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if t == ":"))) {
                return;
            }
            ctx.input_mut(|i| {
                i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == ":"));
                i.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Colon | egui::Key::Semicolon, .. }));
            });
        } else if !ctx.input_mut(|i| crate::keyseq::take(&mut i.events, &b)) {
            return;
        }
        self.count("command_line", true);
        self.palette = Some(settingsui::Palette::with(":"));
    }

    /// A command from the command line.
    pub(super) fn run_command(&mut self, ctx: &egui::Context, c: Command) {
        self.count(
            match c {
                Command::Close => "command_close",
                Command::QuitAll => "command_quit_all",
                Command::Write => "command_write",
                Command::ForceClose => "command_force_close",
                Command::WriteClose => "command_write_close",
                Command::Switch => "command_switch",
            },
            false,
        );
        match c {
            Command::QuitAll => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Command::Close => self.close_pane(),
            Command::Write => self.write_command(),
            Command::ForceClose => {
                // Manual saving: the edits not saved go, the note shows the file again.
                let manual_dirty = self.open.as_ref().is_some_and(|s| s.session.mode() == SyncMode::Manual && s.session.dirty());
                if manual_dirty && self.pane() == Pane::Content {
                    self.typing = None;
                    self.flow_typing = None;
                    if let Some(shown) = self.open.as_mut() {
                        let outcome = shown.session.reload();
                        self.after_sync(outcome);
                    }
                }
                self.close_pane();
            }
            Command::WriteClose => {
                self.write_command();
                self.close_pane();
            }
            Command::Switch => self.switch_sides(),
        }
    }

    /// `:switch` / Ctrl+W S: the two notes side by side trade places (the keys stay with theirs).
    pub(super) fn switch_sides(&mut self) {
        match self.split.as_mut() {
            Some((s, _)) => s.exchange(),
            None => {
                let msg = self.tr("Only with two notes side by side.", "Nur bei zwei Notizen nebeneinander.").to_string();
                self.tell(msg, None);
            }
        }
    }

    /// `:w`: with smart sync a small green message (it saves by itself); manual saving saves.
    fn write_command(&mut self) {
        use crate::commands::{write_effect, WriteEffect};
        match write_effect(self.settings.smart_sync) {
            WriteEffect::AlreadySaving => {
                let msg = self.tr("Don't worry: with smart sync on, saving happens by itself.", "Keine Sorge: mit Smart Sync wird von selbst gespeichert.").to_string();
                self.tell_ok(msg);
            }
            WriteEffect::Save => {
                if self.open.is_none() {
                    return;
                }
                self.save_key();
                if !self.open.as_ref().is_some_and(|s| s.session.dirty()) {
                    let msg = self.tr("Saved.", "Gespeichert.").to_string();
                    self.tell_ok(msg);
                }
            }
        }
    }

    /// `:q`: close the pane the keys are in.
    fn close_pane(&mut self) {
        match close_effect(self.pane(), self.split.is_some()) {
            CloseEffect::CloseSide => self.close_side(),
            CloseEffect::CloseNote => self.close_note(),
            CloseEffect::HideLists => {
                self.find = None;
                self.sidebar = false;
                self.set_pane(Pane::Content);
            }
        }
    }

    /// Manual saving with edits not saved: the note stays (saying why).
    pub(super) fn unsaved_stays(&mut self) -> bool {
        let unsaved = self.open.as_ref().is_some_and(|s| s.session.mode() == SyncMode::Manual && s.session.dirty());
        if unsaved {
            self.tell(self.tr("This note has edits not saved yet: save them (Ctrl+S) first.", "Diese Notiz hat noch nicht gespeicherte Änderungen: erst speichern (Strg+S).").to_string(), None);
        }
        unsaved
    }

    /// `:q` on one of two notes side by side: it closes, the other fills the content pane, and the
    /// navigation panes come back.
    pub(super) fn close_side(&mut self) {
        if self.unsaved_stays() {
            return;
        }
        self.leave_note();
        let Some((_, mut parked)) = self.split.take() else { return };
        self.keep_open();
        self.swap_parked(&mut parked);
        if let Some(s) = self.selected.clone() {
            self.picks.only(s);
        }
        self.sidebar = true;
        self.set_pane(Pane::Content);
    }

    /// `:q` on the only note: it closes, and the keys go to the notes pane.
    fn close_note(&mut self) {
        if self.unsaved_stays() {
            return;
        }
        self.leave_note();
        self.keep_open();
        self.selected = None;
        self.opening = None;
        self.view.reset();
        self.sidebar = true;
        self.set_pane(Pane::Notes);
    }
}
