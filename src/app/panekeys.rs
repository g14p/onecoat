//! The keyboard between and in the three panes (INTENTIONS 85): Ctrl+W h / Ctrl+W l move to the
//! pane on the left or right (vim's window keys, with "Vim keys on the page"); in the folder and
//! notes lists j k browse, h l take a level out or in, ciw renames (F2 without vim keys too).
//! The rules for the keys live in `crate::panes`.

use super::*;
use crate::panes::{ListCmd, Pane, Step};

impl App {
    /// The pane that has the keyboard.
    pub(super) fn pane(&self) -> Pane {
        if !self.sidebar || self.find.is_some() || self.split.is_some() {
            Pane::Content
        } else if self.folder_focus {
            Pane::Folders
        } else if self.list_focus {
            Pane::Notes
        } else {
            Pane::Content
        }
    }

    pub(super) fn set_pane(&mut self, p: Pane) {
        if p != Pane::Content {
            self.find = None;
            self.sidebar = true;
        }
        self.folder_focus = p == Pane::Folders;
        self.list_focus = p != Pane::Content;
        if p == Pane::Notes && self.picks.marked.is_empty() {
            if let Some(s) = self.selected.clone() {
                self.picks.only(s);
            }
        }
    }

    /// Before the lists and the page see the keys: the window chord and the folder list's keys;
    /// the notes list's are handed on to [App::list_keys].
    pub(super) fn pane_keys(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_pressed()) {
            // A click decides anew (a folder row sets it again).
            self.folder_focus = false;
        }
        let in_text = ctx.memory(|m| m.focused().is_some()) || self.typing.is_some() || self.renaming.is_some();
        // In the flow the page has the keys, unless vim's normal mode is on there.
        let flow_owns = self.flow_typing.is_some() && !(self.settings.vim_editing && self.flow_vim.block_caret());
        if in_text || self.rebinding.is_some() {
            return;
        }
        let presses: Vec<(egui::Key, egui::Modifiers)> =
            ctx.input(|i| i.events.iter().filter_map(|e| match e { egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)), _ => None }).collect());
        let mut eaten: Vec<(egui::Key, egui::Modifiers)> = vec![];
        let mut steps: Vec<Step> = vec![];
        let mut cmds: Vec<ListCmd> = vec![];
        let mut add_marker = false;
        let mut switch = false;
        let mut desks: Vec<(Action, u8)> = vec![];
        // The shortcuts here (changeable, INTENTIONS 138): Ctrl+B A, Ctrl+W H / L and the lists'.
        use crate::keyseq::Fed;
        for (k, m) in presses {
            let pane = self.pane();
            let live = self.settings.live(&crate::panes::live_actions(pane, self.open.is_some(), flow_owns));
            // The arrows always move in a list.
            if pane != Pane::Content && !(m.shift || m.ctrl || m.command || m.alt) && matches!(k, egui::Key::ArrowDown | egui::Key::ArrowUp) && !self.key_seq.pending() {
                eaten.push((k, m));
                cmds.push(if k == egui::Key::ArrowDown { ListCmd::Down } else { ListCmd::Up });
                continue;
            }
            match self.key_seq.feed(k, m, &live) {
                Fed::Pass => {}
                Fed::Wait | Fed::Swallowed => eaten.push((k, m)),
                Fed::Desk(a, d) => {
                    eaten.push((k, m));
                    desks.push((a, d));
                }
                Fed::Fire(a) => {
                    eaten.push((k, m));
                    match a {
                        Action::BookmarkAdd => add_marker = true,
                        Action::PaneLeft => steps.push(Step::Left),
                        Action::PaneRight => steps.push(Step::Right),
                        Action::PaneSwitch => switch = true,
                        a => cmds.extend(crate::panes::list_cmd(a)),
                    }
                }
            }
        }
        // "%" comes as typed text (Shift and a digit on most keyboards): a new note too.
        let percent = self.pane() == Pane::Notes && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if crate::panes::is_new_note_text(t))));
        if percent {
            cmds.push(ListCmd::New);
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == "%")));
        }
        if eaten.is_empty() && !percent {
            return;
        }
        if add_marker {
            self.ask_new_marker();
        }
        if switch {
            self.switch_sides();
        }
        for (a, d) in desks {
            if a == Action::DeskSave {
                self.desk_save(d);
            } else {
                self.desk_load(ctx, d);
            }
        }
        ctx.input_mut(|i| {
            for (k, m) in &eaten {
                i.consume_key(*m, *k);
            }
            // The letters are not typed anywhere either.
            if eaten.iter().any(|(_, m)| !(m.ctrl || m.command || m.alt)) {
                i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
            }
        });
        for s in steps {
            // Two notes side by side: Ctrl+W h / l move between them (INTENTIONS 111).
            if self.split.is_some() {
                self.split_step(s);
                continue;
            }
            let to = self.pane().step(s);
            self.set_pane(to);
        }
        match self.pane() {
            Pane::Folders => {
                for c in cmds {
                    self.folder_cmd(ctx, c);
                }
            }
            Pane::Notes => self.list_cmds.extend(cmds),
            Pane::Content => {}
        }
    }

    /// The folder list's rows as shown: path, name, colour shown, a subfolder.
    fn shown_folders(&self) -> Vec<(PathBuf, String, Option<[u8; 4]>, bool)> {
        let (display, root) = (&self.display, &self.root);
        let order = |f: &Folder| {
            let names: Vec<String> = f.children.iter().map(|c| c.name.clone()).collect();
            display.arrange_folders(&crate::noteorder::DisplayOrder::key(root, &f.path), &names)
        };
        crate::library::rows_ordered(&self.lib, &order)
            .into_iter()
            .filter(|r| r.depth > 0 || !r.folder.notes.is_empty() || r.folder.children.is_empty() || self.folder == r.folder.path)
            .map(|r| (r.folder.path.clone(), r.folder.name.clone(), r.color, r.sub))
            .collect()
    }

    fn folder_cmd(&mut self, ctx: &egui::Context, c: ListCmd) {
        let rows = self.shown_folders();
        let Some(at) = rows.iter().position(|r| r.0 == self.folder) else { return };
        match c {
            ListCmd::Down | ListCmd::Up => {
                let to = if c == ListCmd::Down { (at + 1).min(rows.len() - 1) } else { at.saturating_sub(1) };
                if to == at {
                    return;
                }
                let path = rows[to].0.clone();
                self.count("show_folder", true);
                self.picks.clear();
                self.folder = path.clone();
                if let Some(n) = self.listed(&path).into_iter().next() {
                    self.select(ctx, n);
                }
                self.folder_focus = true;
            }
            // A subfolder goes to the vault's top; a folder is never put into another.
            ListCmd::Out => {
                let (path, _, col, sub) = rows[at].clone();
                if sub {
                    self.count("folder_to_top", true);
                    self.move_folder_up(&path, col);
                }
            }
            ListCmd::In | ListCmd::New | ListCmd::Split | ListCmd::MarkSelect | ListCmd::MarkSplit | ListCmd::SelectDown | ListCmd::SelectUp => {}
            ListCmd::Rename => {
                let (path, name, _, _) = rows[at].clone();
                if path != self.root {
                    self.count("rename_folder", true);
                    self.start_rename(path, true, &name);
                }
            }
        }
    }
}
