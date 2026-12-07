// SPDX-License-Identifier: GPL-3.0-or-later
//! The developer's Markdown + vim editing (profile.md): with "Markdown and vim" chosen
//! (`markdown_vim`), clicking into the note's text with the Text tool opens an embedded Neovim
//! at the bottom of the window holding the text as Markdown ([crate::markdown]). Every change
//! there goes into the note at once, laid out on its pages as usual; the page's caret follows
//! Neovim's cursor. `:q` closes it.

use super::*;
use crate::nvim::{key_notation, text_notation, CursorShape, Nvim};

/// The open Neovim and what OneCoat keeps about its buffer.
pub(super) struct VimPanel {
    nvim: Nvim,
    /// The paragraph each line of the buffer stands for.
    lines: Vec<Option<usize>>,
    /// The buffer's lines as last read.
    text: Vec<String>,
    /// The cursor last seen (line, byte column).
    cursor: (usize, usize),
    /// A Ctrl+C held back: Neovim takes one that comes alone as "interrupt" and drops a
    /// mapping it starts (Ctrl+C then 1), so it goes with the next key, or alone after [HOLD].
    held: Option<std::time::Instant>,
}

/// How long a Ctrl+C waits for the key after it (Neovim's own 'timeoutlen').
const HOLD: std::time::Duration = std::time::Duration::from_millis(800);

/// The panel's text size.
const FONT_PT: f32 = 14.0;

impl App {
    /// Open Neovim on the flow being typed into, the cursor on the paragraph of the caret. A
    /// Neovim that cannot start says why, and typing goes on as usual.
    pub(super) fn vim_open(&mut self) {
        if self.vim.is_some() || !self.settings.markdown_vim {
            return;
        }
        let Some(t) = self.flow_typing.as_ref() else { return };
        let md = crate::markdown::to_markdown(&t.flow);
        let lines = crate::markdown::line_paragraphs(&t.flow);
        let line = lines.iter().position(|p| *p == Some(t.caret.para)).unwrap_or(0);
        let extra = crate::settings::Settings::default_file().map(|f| f.with_file_name("nvim.lua"));
        match Nvim::start(80, 20, extra.as_deref()) {
            Ok(mut nvim) => match nvim.set_text(&md, line) {
                Ok(()) => {
                    self.vim = Some(VimPanel { nvim, lines, text: md.split('\n').map(str::to_string).collect(), cursor: (line, 0), held: None });
                }
                Err(e) => self.status = format!("Neovim: {e}"),
            },
            Err(e) => {
                self.status = e;
                self.vim_failed = true;
            }
        }
    }

    /// Close Neovim (the note keeps what was typed).
    pub(super) fn vim_close(&mut self) {
        if let Some(mut v) = self.vim.take() {
            v.nvim.quit();
        }
    }

    /// A click into the text while Neovim is open: its cursor goes to the paragraph clicked.
    pub(super) fn vim_follow_caret(&mut self) {
        let (Some(v), Some(t)) = (self.vim.as_mut(), self.flow_typing.as_ref()) else { return };
        if let Some(line) = v.lines.iter().position(|p| *p == Some(t.caret.para)) {
            let _ = v.nvim.set_cursor_line(line);
        }
    }

    /// The flow changed outside Neovim (undo, redo, another device): Neovim gets it anew.
    pub(super) fn vim_reload(&mut self) {
        let (Some(v), Some(t)) = (self.vim.as_mut(), self.flow_typing.as_ref()) else { return };
        let md = crate::markdown::to_markdown(&t.flow);
        if md.split('\n').eq(v.text.iter().map(String::as_str)) {
            return;
        }
        v.lines = crate::markdown::line_paragraphs(&t.flow);
        v.text = md.split('\n').map(str::to_string).collect();
        let line = v.cursor.0;
        if let Err(e) = v.nvim.set_text(&md, line) {
            self.status = format!("Neovim: {e}");
        }
    }

    /// The keyboard while Neovim is open: everything goes to it, but full screen (F11) and the
    /// settings (Ctrl+,). Ctrl+C, Ctrl+X and Ctrl+V are Neovim's own keys there;
    /// Ctrl+Shift+V pastes the clipboard.
    pub(super) fn vim_keys(&mut self, ctx: &egui::Context) {
        let Some(v) = self.vim.as_mut() else { return };
        let events = ctx.input(|i| i.events.clone());
        let mut used = vec![false; events.len()];
        let key_with = |k: egui::Key, shift: bool| events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k && modifiers.command && modifiers.shift == shift));
        let mut keys = String::new();
        let mut paste: Option<String> = None;
        for (n, e) in events.iter().enumerate() {
            match e {
                egui::Event::Text(s) => {
                    keys.push_str(&text_notation(s));
                    used[n] = true;
                }
                egui::Event::Key { key, pressed, modifiers, .. } => {
                    if *key == egui::Key::F11 || (*key == egui::Key::Comma && modifiers.command) {
                        continue;
                    }
                    used[n] = true;
                    if !*pressed {
                        continue;
                    }
                    if *key == egui::Key::V && modifiers.command && modifiers.shift {
                        continue; // the Paste event that comes with it
                    }
                    if let Some(k) = key_notation(*key, *modifiers) {
                        keys.push_str(&k);
                    }
                }
                // egui turns Ctrl+C/X/V into these; the key itself is sent above when it came too.
                egui::Event::Copy => {
                    if !key_with(egui::Key::C, false) {
                        keys.push_str("<C-c>");
                    }
                    used[n] = true;
                }
                egui::Event::Cut => {
                    if !key_with(egui::Key::X, false) {
                        keys.push_str("<C-x>");
                    }
                    used[n] = true;
                }
                egui::Event::Paste(s) => {
                    if key_with(egui::Key::V, false) {
                        // Ctrl+V is Neovim's block selection, sent with its key.
                    } else {
                        if !keys.is_empty() {
                            let _ = v.nvim.input(&std::mem::take(&mut keys));
                        }
                        paste = Some(s.replace("\r\n", "\n"));
                    }
                    used[n] = true;
                }
                _ => {}
            }
            if let Some(p) = paste.take() {
                let _ = v.nvim.paste(&p);
            }
        }
        if debug() && !events.is_empty() {
            eprintln!("vim events {events:?} -> {keys:?}");
        }
        if !keys.is_empty() && v.held.take().is_some() {
            keys.insert_str(0, "<C-c>");
        }
        if let Some(rest) = keys.strip_suffix("<C-c>") {
            keys = rest.to_string();
            v.held = Some(std::time::Instant::now());
        }
        if !keys.is_empty() {
            if let Err(e) = v.nvim.input(&keys) {
                self.status = format!("Neovim: {e}");
            }
        }
        if used.iter().any(|u| *u) {
            ctx.input_mut(|i| {
                let mut k = 0;
                i.events.retain(|_| {
                    let keep = !used.get(k).copied().unwrap_or(false);
                    k += 1;
                    keep
                });
            });
        }
    }

    /// Take in what Neovim did: a changed buffer goes into the note, the caret follows its
    /// cursor; once it quits, the panel closes.
    pub(super) fn vim_sync(&mut self, ctx: &egui::Context) {
        if self.vim.is_some() && self.flow_typing.is_none() {
            self.vim_close();
            return;
        }
        let Some(v) = self.vim.as_mut() else { return };
        if v.held.is_some_and(|t| t.elapsed() >= HOLD) {
            v.held = None;
            let _ = v.nvim.input("<C-c>");
        }
        v.nvim.pump(std::time::Duration::ZERO);
        if v.nvim.gone {
            self.vim = None;
            self.flow_typing = None;
            ctx.request_repaint();
            return;
        }
        v.nvim.events.clear();
        // Neovim answers a little after a key: look again shortly.
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
        let changed = match v.nvim.buffer_if_changed() {
            Ok(c) => c,
            Err(e) => {
                self.status = format!("Neovim: {e}");
                None
            }
        };
        let Some(t) = self.flow_typing.as_mut() else { return };
        let text_changed = changed.is_some();
        if let Some(md) = changed {
            let read = crate::markdown::from_markdown(&md, &t.flow);
            v.lines = read.line_paragraphs;
            v.text = md.split('\n').map(str::to_string).collect();
            if read.flow != t.flow {
                t.replace(read.flow);
            }
        }
        if !v.nvim.blocked() {
            if let Ok(c) = v.nvim.cursor() {
                if c != v.cursor || text_changed {
                    v.cursor = c;
                    if let Some(para) = v.lines.get(c.0).copied().flatten() {
                        let line = v.text.get(c.0).map(String::as_str).unwrap_or("");
                        let offset = crate::markdown::offset_in_line(line, c.1);
                        t.set_caret(crate::flowedit::FlowPos::new(para, offset));
                    }
                }
            }
        }
        self.flow_changed();
    }

    /// The panel: Neovim's screen, drawn cell by cell in its colours.
    pub(super) fn vim_panel(&mut self, root: &mut egui::Ui) {
        if self.vim.is_none() {
            return;
        }
        let h = (root.available_height() * 0.38).clamp(140.0, 600.0);
        egui::Panel::bottom("vim").default_size(h).resizable(true).frame(egui::Frame::new().fill(Color32::from_rgb(0x1e, 0x1e, 0x1e))).show(root, |ui| {
            let Some(v) = self.vim.as_mut() else { return };
            let font = egui::FontId::monospace(FONT_PT);
            let (cw, ch) = ui.fonts_mut(|f| {
                let g = f.layout_no_wrap("M".repeat(20), font.clone(), Color32::WHITE);
                (g.size().x / 20.0, g.size().y)
            });
            let area = ui.available_rect_before_wrap();
            let cols = (area.width() / cw).floor().max(10.0) as usize;
            let rows = (area.height() / ch).floor().max(3.0) as usize;
            let _ = v.nvim.resize(cols, rows);
            let painter = ui.painter_at(area);
            let g = &v.nvim.grid;
            let rgb = |c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
            painter.rect_filled(area, 0.0, rgb(g.bg));
            for (r, row) in g.cells.iter().enumerate() {
                let y = area.top() + r as f32 * ch;
                let mut c = 0;
                while c < row.len() {
                    // A run of cells in one highlight.
                    let hl = row[c].hl;
                    let mut e = c;
                    let mut text = String::new();
                    while e < row.len() && row[e].hl == hl {
                        text.push_str(&row[e].text);
                        e += 1;
                    }
                    let (fg, bg, attr) = g.colors(hl);
                    let x = area.left() + c as f32 * cw;
                    if bg != g.bg {
                        painter.rect_filled(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2((e - c) as f32 * cw, ch)), 0.0, rgb(bg));
                    }
                    if !text.trim().is_empty() {
                        // Cell by cell, so a wide or missing glyph never shifts the rest.
                        for (k, cell) in row[c..e].iter().enumerate() {
                            if cell.text.trim().is_empty() {
                                continue;
                            }
                            let pos = egui::pos2(area.left() + (c + k) as f32 * cw, y);
                            let mut job = egui::text::LayoutJob::single_section(cell.text.clone(), egui::TextFormat { font_id: font.clone(), color: rgb(fg), italics: attr.italic, underline: if attr.underline { egui::Stroke::new(1.0, rgb(fg)) } else { egui::Stroke::NONE }, strikethrough: if attr.strike { egui::Stroke::new(1.0, rgb(fg)) } else { egui::Stroke::NONE }, ..Default::default() });
                            job.wrap.max_rows = 1;
                            let galley = ui.fonts_mut(|f| f.layout_job(job));
                            painter.galley(pos, galley.clone(), rgb(fg));
                            if attr.bold {
                                painter.galley(pos + egui::vec2(0.6, 0.0), galley, rgb(fg));
                            }
                        }
                    }
                    c = e;
                }
            }
            // The cursor, shaped for the mode.
            let (cr, cc) = g.cursor;
            let at = egui::pos2(area.left() + cc as f32 * cw, area.top() + cr as f32 * ch);
            let (fg, _, _) = g.colors(g.cells.get(cr).and_then(|r| r.get(cc)).map_or(0, |c| c.hl));
            let cursor = match g.shape {
                CursorShape::Block => egui::Rect::from_min_size(at, egui::vec2(cw, ch)),
                CursorShape::Vertical(p) => egui::Rect::from_min_size(at, egui::vec2((cw * p as f32 / 100.0).max(2.0), ch)),
                CursorShape::Horizontal(p) => egui::Rect::from_min_size(at + egui::vec2(0.0, ch * (1.0 - p as f32 / 100.0)), egui::vec2(cw, (ch * p as f32 / 100.0).max(2.0))),
            };
            if g.shape == CursorShape::Block {
                painter.rect_filled(cursor, 0.0, rgb(fg).gamma_multiply(0.75));
                if let Some(cell) = g.cells.get(cr).and_then(|r| r.get(cc)).filter(|c| !c.text.trim().is_empty()) {
                    painter.text(at, egui::Align2::LEFT_TOP, &cell.text, font.clone(), rgb(g.bg));
                }
            } else {
                painter.rect_filled(cursor, 0.0, rgb(fg));
            }
            ui.allocate_rect(area, egui::Sense::hover());
        });
    }
}

