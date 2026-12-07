// SPDX-License-Identifier: GPL-3.0-or-later
//! An embedded Neovim (`nvim --embed`) for the developer's Markdown + vim editing (profile.md).
//!
//! OneCoat starts Neovim with its own config ([config_lua]) and talks to it over MessagePack-RPC
//! on stdin/stdout. It attaches as a UI with the line grid (`ext_linegrid`): Neovim sends what its
//! screen shows (text, colours, the cursor, the mode), [Nvim::pump] keeps that in a [Grid], and the
//! app draws it. Keys go in with [Nvim::input] in Neovim's key notation ([key_notation]).
//!
//! Neovim is the one Nix puts beside OneCoat (`ONECOAT_NVIM`), else `nvim` on the PATH.

use crate::markdown::{hex, ONENOTE_HIGHLIGHT_COLORS, ONENOTE_TEXT_COLORS};
use eframe::egui;
use rmpv::Value;
use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long a request may take before Neovim is given up on.
const TIMEOUT: Duration = Duration::from_secs(2);

/// The Neovim program: `ONECOAT_NVIM`, else `nvim`.
pub fn program() -> String {
    std::env::var("ONECOAT_NVIM").ok().filter(|p| !p.trim().is_empty()).unwrap_or_else(|| "nvim".into())
}

/// One cell of Neovim's screen: its text (empty after a double-width one) and highlight.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub hl: u64,
}

impl Default for Cell {
    fn default() -> Self {
        Cell { text: " ".into(), hl: 0 }
    }
}

/// How a highlight looks. Unset colours are the defaults.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Attr {
    pub fg: Option<u32>,
    pub bg: Option<u32>,
    pub reverse: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

/// The cursor's shape in a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorShape {
    #[default]
    Block,
    /// A bar before the character (insert), [percent] of a cell wide.
    Vertical(u8),
    /// A line under it (replace), [percent] of a cell high.
    Horizontal(u8),
}

/// Neovim's screen as last flushed.
#[derive(Debug, Clone, Default)]
pub struct Grid {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<Vec<Cell>>,
    pub cursor: (usize, usize),
    pub attrs: HashMap<u64, Attr>,
    pub fg: u32,
    pub bg: u32,
    /// The mode's name ("normal", "insert", "visual", "cmdline_normal", …).
    pub mode: String,
    pub shape: CursorShape,
    shapes: Vec<CursorShape>,
}

impl Grid {
    fn resize(&mut self, cols: usize, rows: usize) {
        self.cols = cols;
        self.rows = rows;
        self.cells = vec![vec![Cell::default(); cols]; rows];
        self.cursor = (self.cursor.0.min(rows.saturating_sub(1)), self.cursor.1.min(cols.saturating_sub(1)));
    }

    /// One row as text (for tests and the status).
    pub fn row_text(&self, row: usize) -> String {
        self.cells.get(row).map(|r| r.iter().map(|c| c.text.as_str()).collect::<String>()).unwrap_or_default()
    }

    /// The whole screen as text, rows joined by '\n', trailing spaces off.
    pub fn text(&self) -> String {
        (0..self.rows).map(|r| self.row_text(r).trim_end().to_string()).collect::<Vec<_>>().join("\n")
    }

    /// The highlight [id] looks like, with reverse applied: (fg, bg, attr).
    pub fn colors(&self, id: u64) -> (u32, u32, Attr) {
        let a = self.attrs.get(&id).copied().unwrap_or_default();
        let (fg, bg) = (a.fg.unwrap_or(self.fg), a.bg.unwrap_or(self.bg));
        if a.reverse { (bg, fg, a) } else { (fg, bg, a) }
    }
}

/// What came from Neovim.
enum Msg {
    Response(u64, Result<Value, String>),
    Notification(String, Vec<Value>),
}

/// A running, embedded Neovim.
pub struct Nvim {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Msg>,
    next_id: u64,
    pub grid: Grid,
    /// Something changed on the screen since asked ([Nvim::take_redrawn]).
    redrawn: bool,
    /// Neovim has quit (`:q`) or broke.
    pub gone: bool,
    /// What OneCoat's config notified ("onecoat_write" for `:w`), oldest first.
    pub events: Vec<String>,
    /// Lines of the last [Nvim::buffer_if_changed], and the change it was read at.
    tick: i64,
    /// Where its config was written; removed when it closes.
    dir: std::path::PathBuf,
}

impl Drop for Nvim {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(self.dir.join("init.lua"));
        let _ = std::fs::remove_file(self.dir.join("README"));
        let _ = std::fs::remove_dir(&self.dir);
    }
}

impl Nvim {
    /// Start Neovim with OneCoat's config and a screen of [cols]×[rows]. [extra] is a Lua file of
    /// the user's own, read after OneCoat's (`~/.config/onecoat/nvim.lua`), if it exists.
    pub fn start(cols: usize, rows: usize, extra: Option<&std::path::Path>) -> Result<Nvim, String> {
        // Each Neovim its own config file, so two starting together never read a half-written one.
        static STARTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let k = STARTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("onecoat-nvim-{}-{k}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let init = dir.join("init.lua");
        std::fs::write(&init, config_lua(extra)).map_err(|e| e.to_string())?;
        let _ = std::fs::write(dir.join("README"), "OneCoat's Neovim config, written at every start.\n");
        let prog = program();
        let mut child = Command::new(&prog)
            .args(["--embed", "-n", "-i", "NONE", "-u"])
            .arg(&init)
            .env_remove("NVIM_LISTEN_ADDRESS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Neovim ({prog}) could not be started: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("onecoat-nvim".into())
            .spawn(move || {
                let mut r = BufReader::new(stdout);
                while let Ok(v) = rmpv::decode::read_value(&mut r) {
                    let Some(msg) = parse_message(v) else { continue };
                    if tx.send(msg).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let mut n = Nvim { child, stdin, rx, next_id: 1, grid: Grid::default(), redrawn: false, gone: false, events: Vec::new(), tick: -1, dir };
        let opts = vec![(Value::from("ext_linegrid"), Value::from(true)), (Value::from("rgb"), Value::from(true))];
        n.request("nvim_ui_attach", vec![Value::from(cols.max(10) as u64), Value::from(rows.max(3) as u64), Value::Map(opts)])?;
        Ok(n)
    }

    fn send(&mut self, msg: Value) -> Result<(), String> {
        let mut buf = Vec::new();
        rmpv::encode::write_value(&mut buf, &msg).map_err(|e| e.to_string())?;
        self.stdin.write_all(&buf).and_then(|_| self.stdin.flush()).map_err(|e| {
            self.gone = true;
            format!("Neovim is gone: {e}")
        })
    }

    /// Call [method] and wait for its answer; what Neovim sends meanwhile is taken in.
    pub fn request(&mut self, method: &str, params: Vec<Value>) -> Result<Value, String> {
        if self.gone {
            return Err("Neovim is gone".into());
        }
        let id = self.next_id;
        self.next_id += 1;
        self.send(Value::Array(vec![Value::from(0), Value::from(id), Value::from(method), Value::Array(params)]))?;
        let until = Instant::now() + TIMEOUT;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(Msg::Response(rid, r)) if rid == id => return r,
                Ok(Msg::Response(..)) => {}
                Ok(Msg::Notification(m, p)) => self.notified(&m, p),
                Err(RecvTimeoutError::Timeout) => return Err(format!("Neovim did not answer {method}")),
                Err(RecvTimeoutError::Disconnected) => {
                    self.gone = true;
                    return Err("Neovim is gone".into());
                }
            }
        }
    }

    /// Take in what Neovim sent, waiting up to [wait] for the first of it. True when the screen
    /// changed.
    pub fn pump(&mut self, wait: Duration) -> bool {
        let mut first = true;
        loop {
            let got = if first { self.rx.recv_timeout(wait) } else { self.rx.try_recv().map_err(|e| match e {
                std::sync::mpsc::TryRecvError::Empty => RecvTimeoutError::Timeout,
                std::sync::mpsc::TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
            }) };
            first = false;
            match got {
                Ok(Msg::Notification(m, p)) => self.notified(&m, p),
                Ok(Msg::Response(..)) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    self.gone = true;
                    break;
                }
            }
        }
        if let Ok(Some(_)) = self.child.try_wait() {
            self.gone = true;
        }
        std::mem::take(&mut self.redrawn)
    }

    /// Whether the screen changed since asked last.
    pub fn take_redrawn(&mut self) -> bool {
        std::mem::take(&mut self.redrawn)
    }

    /// Keys in Neovim's notation ("i", "<Esc>", "<C-c>1").
    pub fn input(&mut self, keys: &str) -> Result<(), String> {
        if keys.is_empty() {
            return Ok(());
        }
        // A notification: no need to wait for it.
        self.send(Value::Array(vec![Value::from(2), Value::from("nvim_input"), Value::Array(vec![Value::from(keys)])]))
    }

    /// The screen's size changed.
    pub fn resize(&mut self, cols: usize, rows: usize) -> Result<(), String> {
        if cols == self.grid.cols && rows == self.grid.rows {
            return Ok(());
        }
        self.request("nvim_ui_try_resize", vec![Value::from(cols.max(10) as u64), Value::from(rows.max(3) as u64)]).map(|_| ())
    }

    /// Replace the buffer's text with [text] (lines split at '\n'), the cursor on [line] (from 0),
    /// as one change Neovim cannot undo past.
    pub fn set_text(&mut self, text: &str, line: usize) -> Result<(), String> {
        let lines: Vec<Value> = text.split('\n').map(Value::from).collect();
        let n = lines.len();
        self.request("nvim_exec_lua", vec![Value::from("require('onecoat').load(...)"), Value::Array(vec![Value::Array(lines), Value::from((line.min(n.saturating_sub(1)) + 1) as u64)])])?;
        self.tick = self.changedtick()?;
        Ok(())
    }

    fn changedtick(&mut self) -> Result<i64, String> {
        let v = self.request("nvim_buf_get_changedtick", vec![Value::from(0)])?;
        Ok(v.as_i64().unwrap_or(0))
    }

    /// Whether Neovim waits at a prompt ("Press ENTER", a pending operator): it then answers
    /// nothing but this, so OneCoat asks nothing else meanwhile.
    pub fn blocked(&mut self) -> bool {
        let v = self.request("nvim_get_mode", vec![]).unwrap_or(Value::Nil);
        match v {
            Value::Map(m) => m.iter().any(|(k, v)| k.as_str() == Some("blocking") && v.as_bool() == Some(true)),
            _ => true,
        }
    }

    /// The buffer's text when it changed since asked last ([set_text] counts as asked); None
    /// too while Neovim is [blocked](Nvim::blocked).
    pub fn buffer_if_changed(&mut self) -> Result<Option<String>, String> {
        if self.blocked() {
            return Ok(None);
        }
        let tick = self.changedtick()?;
        if tick == self.tick {
            return Ok(None);
        }
        self.tick = tick;
        Ok(Some(self.buffer()?))
    }

    /// The buffer's text, lines joined by '\n'.
    pub fn buffer(&mut self) -> Result<String, String> {
        let v = self.request("nvim_buf_get_lines", vec![Value::from(0), Value::from(0), Value::from(-1), Value::from(false)])?;
        Ok(v.as_array().map(|a| a.iter().map(|l| l.as_str().unwrap_or_default().to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default())
    }

    /// The cursor in the buffer: line from 0, and byte column.
    pub fn cursor(&mut self) -> Result<(usize, usize), String> {
        let v = self.request("nvim_win_get_cursor", vec![Value::from(0)])?;
        let a = v.as_array().cloned().unwrap_or_default();
        let row = a.first().and_then(Value::as_u64).unwrap_or(1) as usize;
        let col = a.get(1).and_then(Value::as_u64).unwrap_or(0) as usize;
        Ok((row.saturating_sub(1), col))
    }

    /// Put the cursor on [line] (from 0), at its first character, unless it is on that line.
    pub fn set_cursor_line(&mut self, line: usize) -> Result<(), String> {
        if self.blocked() || self.cursor()?.0 == line {
            return Ok(());
        }
        let n = self.request("nvim_buf_line_count", vec![Value::from(0)])?.as_u64().unwrap_or(1) as usize;
        self.request("nvim_win_set_cursor", vec![Value::from(0), Value::Array(vec![Value::from(line.min(n.saturating_sub(1)) as u64 + 1), Value::from(0)])]).map(|_| ())
    }

    /// Text pasted from the clipboard, as Neovim pastes (in any mode, one undo step).
    pub fn paste(&mut self, text: &str) -> Result<(), String> {
        self.send(Value::Array(vec![Value::from(2), Value::from("nvim_paste"), Value::Array(vec![Value::from(text), Value::from(true), Value::from(-1)])]))
    }

    /// Ask Neovim to quit, without asking back.
    pub fn quit(&mut self) {
        let _ = self.input("<Esc>:qa!<CR>");
    }

    fn notified(&mut self, method: &str, params: Vec<Value>) {
        match method {
            "redraw" => {
                for batch in params {
                    let Value::Array(items) = batch else { continue };
                    let mut items = items.into_iter();
                    let Some(name) = items.next().and_then(|n| n.as_str().map(str::to_string)) else { continue };
                    for args in items {
                        let args = match args {
                            Value::Array(a) => a,
                            _ => continue,
                        };
                        self.redraw(&name, &args);
                    }
                }
            }
            "onecoat" => {
                if let Some(e) = params.first().and_then(Value::as_str) {
                    self.events.push(e.to_string());
                }
            }
            _ => {}
        }
    }

    fn redraw(&mut self, name: &str, a: &[Value]) {
        let u = |i: usize| a.get(i).and_then(Value::as_u64).unwrap_or(0) as usize;
        let g = &mut self.grid;
        match name {
            "grid_resize" => g.resize(u(1), u(2)),
            "default_colors_set" => {
                g.fg = a.first().and_then(Value::as_i64).filter(|v| *v >= 0).map_or(0xd0d0d0, |v| v as u32);
                g.bg = a.get(1).and_then(Value::as_i64).filter(|v| *v >= 0).map_or(0x1e1e1e, |v| v as u32);
            }
            "hl_attr_define" => {
                let id = u(0) as u64;
                let mut attr = Attr::default();
                if let Some(Value::Map(m)) = a.get(1) {
                    for (k, v) in m {
                        match k.as_str().unwrap_or_default() {
                            "foreground" => attr.fg = v.as_u64().map(|x| x as u32),
                            "background" => attr.bg = v.as_u64().map(|x| x as u32),
                            "reverse" => attr.reverse = v.as_bool().unwrap_or(false),
                            "bold" => attr.bold = v.as_bool().unwrap_or(false),
                            "italic" => attr.italic = v.as_bool().unwrap_or(false),
                            "underline" | "undercurl" => attr.underline = v.as_bool().unwrap_or(false),
                            "strikethrough" => attr.strike = v.as_bool().unwrap_or(false),
                            _ => {}
                        }
                    }
                }
                g.attrs.insert(id, attr);
            }
            "grid_line" => {
                let (row, mut col) = (u(1), u(2));
                let Some(Value::Array(cells)) = a.get(3) else { return };
                let mut hl = 0u64;
                for c in cells {
                    let Value::Array(c) = c else { continue };
                    let text = c.first().and_then(Value::as_str).unwrap_or(" ").to_string();
                    if let Some(h) = c.get(1).and_then(Value::as_u64) {
                        hl = h;
                    }
                    let repeat = c.get(2).and_then(Value::as_u64).unwrap_or(1) as usize;
                    for _ in 0..repeat {
                        if let Some(cell) = g.cells.get_mut(row).and_then(|r| r.get_mut(col)) {
                            *cell = Cell { text: text.clone(), hl };
                        }
                        col += 1;
                    }
                }
            }
            "grid_clear" => {
                for r in &mut g.cells {
                    r.fill(Cell::default());
                }
            }
            "grid_cursor_goto" => g.cursor = (u(1), u(2)),
            "grid_scroll" => {
                let (top, bot, left, right) = (u(1), u(2), u(3), u(4));
                let rows = a.get(5).and_then(Value::as_i64).unwrap_or(0);
                let (bot, right) = (bot.min(g.rows), right.min(g.cols));
                if rows > 0 {
                    for r in top..bot.saturating_sub(rows as usize) {
                        let src = g.cells[r + rows as usize][left..right].to_vec();
                        g.cells[r][left..right].clone_from_slice(&src);
                    }
                } else if rows < 0 {
                    let n = (-rows) as usize;
                    for r in (top + n..bot).rev() {
                        let src = g.cells[r - n][left..right].to_vec();
                        g.cells[r][left..right].clone_from_slice(&src);
                    }
                }
            }
            "mode_info_set" => {
                if let Some(Value::Array(infos)) = a.get(1) {
                    g.shapes = infos
                        .iter()
                        .map(|i| {
                            let get = |k: &str| match i {
                                Value::Map(m) => m.iter().find(|(kk, _)| kk.as_str() == Some(k)).map(|(_, v)| v.clone()),
                                _ => None,
                            };
                            let pct = get("cell_percentage").and_then(|v| v.as_u64()).unwrap_or(25).clamp(1, 100) as u8;
                            match get("cursor_shape").and_then(|v| v.as_str().map(str::to_string)).as_deref() {
                                Some("vertical") => CursorShape::Vertical(pct),
                                Some("horizontal") => CursorShape::Horizontal(pct),
                                _ => CursorShape::Block,
                            }
                        })
                        .collect();
                }
            }
            "mode_change" => {
                g.mode = a.first().and_then(Value::as_str).unwrap_or_default().to_string();
                g.shape = g.shapes.get(u(1)).copied().unwrap_or_default();
            }
            "flush" => self.redrawn = true,
            _ => {}
        }
    }
}

fn parse_message(v: Value) -> Option<Msg> {
    let Value::Array(a) = v else { return None };
    match a.first()?.as_u64()? {
        1 => {
            let id = a.get(1)?.as_u64()?;
            let err = a.get(2).cloned().unwrap_or(Value::Nil);
            let res = a.get(3).cloned().unwrap_or(Value::Nil);
            Some(Msg::Response(id, if err.is_nil() { Ok(res) } else { Err(error_text(&err)) }))
        }
        2 => {
            let method = a.get(1)?.as_str()?.to_string();
            let params = match a.get(2) {
                Some(Value::Array(p)) => p.clone(),
                _ => vec![],
            };
            Some(Msg::Notification(method, params))
        }
        _ => None,
    }
}

fn error_text(err: &Value) -> String {
    match err {
        Value::Array(a) => a.get(1).and_then(Value::as_str).unwrap_or("error").to_string(),
        other => other.to_string(),
    }
}

/// A key pressed, in Neovim's notation: special keys always, letters and signs only with Ctrl or
/// Alt held (typed text comes as text). None for keys Neovim has no use for.
pub fn key_notation(key: egui::Key, m: egui::Modifiers) -> Option<String> {
    use egui::Key as K;
    let special = match key {
        K::Enter => Some("CR"),
        K::Escape => Some("Esc"),
        K::Backspace => Some("BS"),
        K::Tab => Some("Tab"),
        K::Delete => Some("Del"),
        K::Insert => Some("Insert"),
        K::ArrowLeft => Some("Left"),
        K::ArrowRight => Some("Right"),
        K::ArrowUp => Some("Up"),
        K::ArrowDown => Some("Down"),
        K::Home => Some("Home"),
        K::End => Some("End"),
        K::PageUp => Some("PageUp"),
        K::PageDown => Some("PageDown"),
        K::Space => None,
        _ => None,
    };
    let fkey = match key {
        K::F1 => Some(1),
        K::F2 => Some(2),
        K::F3 => Some(3),
        K::F4 => Some(4),
        K::F5 => Some(5),
        K::F6 => Some(6),
        K::F7 => Some(7),
        K::F8 => Some(8),
        K::F9 => Some(9),
        K::F10 => Some(10),
        K::F11 => Some(11),
        K::F12 => Some(12),
        _ => None,
    };
    let ctrl = m.ctrl || m.command;
    let mods = |shift: bool| format!("{}{}{}", if ctrl { "C-" } else { "" }, if m.alt { "A-" } else { "" }, if shift && m.shift { "S-" } else { "" });
    if let Some(s) = special {
        let md = mods(true);
        return Some(if md.is_empty() && s != "Tab" { format!("<{s}>") } else { format!("<{md}{s}>") });
    }
    if let Some(f) = fkey {
        return Some(format!("<{}F{f}>", mods(true)));
    }
    if key == K::Space {
        return (ctrl || m.alt).then(|| format!("<{}Space>", mods(true)));
    }
    // Letters, digits and signs: only as a combination (AltGr, which some systems report as
    // Ctrl+Alt, types text instead).
    if !(ctrl || m.alt) || (ctrl && m.alt) {
        return None;
    }
    let ch = char_of(key)?;
    let ch = if m.shift { ch.to_ascii_uppercase() } else { ch };
    let ch = match ch {
        '<' => "lt".to_string(),
        '\\' => "Bslash".to_string(),
        '|' => "Bar".to_string(),
        c => c.to_string(),
    };
    Some(format!("<{}{ch}>", mods(false)))
}

fn char_of(key: egui::Key) -> Option<char> {
    let name = key.symbol_or_name();
    let mut chars = name.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(c.to_ascii_lowercase())
}

/// Text typed, in Neovim's notation ('<' is "<lt>").
pub fn text_notation(s: &str) -> String {
    s.replace('<', "<lt>")
}

/// OneCoat's Neovim config. Markdown, soft-wrapped lines, numbers, no files of its own; `:w` just
/// says OneCoat saves by itself. The colour macros, in OneNote's colours (1–9, 0 for the tenth):
///
/// * **Ctrl+C then a digit** colours: a selection (each line's part), else the word under the
///   cursor; in insert mode it opens and closes the tag around the cursor.
/// * **Ctrl+H then a digit** highlights the same way.
///
/// Holding Ctrl for the digit works too (Ctrl+C, Ctrl+1).
pub fn config_lua(extra: Option<&std::path::Path>) -> String {
    let list = |cs: &[[u8; 3]]| cs.iter().map(|c| format!("'{}'", hex(*c))).collect::<Vec<_>>().join(", ");
    let mut s = String::new();
    s.push_str(&format!(
        r#"-- OneCoat's Neovim: the note's text as Markdown. Generated by OneCoat; see profile.md.
vim.o.swapfile = false
vim.o.shadafile = 'NONE'
vim.o.number = true
vim.o.wrap = true
vim.o.linebreak = true
vim.o.breakindent = true
vim.o.laststatus = 2
vim.o.showmode = true
vim.o.ruler = true
vim.o.timeoutlen = 800
vim.o.mouse = ''
vim.o.termguicolors = true
vim.o.undolevels = 1000
vim.o.expandtab = true
vim.o.shiftwidth = 2
vim.o.tabstop = 2
vim.o.statusline = ' OneCoat  %{{mode()}}%=%l:%c '
pcall(vim.cmd, 'syntax on')

local M = {{}}
package.loaded['onecoat'] = M

local text_colors = {{ {text} }}
local highlight_colors = {{ {high} }}

local function notify(what) vim.rpcnotify(0, 'onecoat', what) end

-- The note's text, as one change that undo does not go past.
function M.load(lines, line)
  local buf = vim.api.nvim_get_current_buf()
  local ul = vim.bo[buf].undolevels
  vim.bo[buf].undolevels = -1
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, lines)
  vim.bo[buf].undolevels = ul
  vim.bo[buf].modified = false
  pcall(vim.api.nvim_win_set_cursor, 0, {{ line, 0 }})
end

-- Where a line's text starts: after a quote, indent, list marker or heading marks.
local function content_start(line)
  local i = 1
  local q = line:match('^>%s?', i); if q then i = i + #q end
  local sp = line:match('^%s*', i); i = i + #sp
  local m = line:match('^[-+*] %[[ xX]%] ', i) or line:match('^[-+*] ', i) or line:match('^%d+[.)] ', i)
  if m then i = i + #m end
  local h = line:match('^#+ ', i); if h then i = i + #h end
  return i - 1 -- bytes before the text
end

-- Wrap bytes [a, b) of line [row] (from 0) in [open] .. [close].
local function wrap_line(row, a, b, open, close)
  local line = vim.api.nvim_buf_get_lines(0, row, row + 1, false)[1] or ''
  a = math.max(a, 0); b = math.min(b, #line)
  if b <= a then return end
  vim.api.nvim_buf_set_text(0, row, b, row, b, {{ close }})
  vim.api.nvim_buf_set_text(0, row, a, row, a, {{ open }})
end

-- The selection just left ('< and '>): each line's part wrapped on its own, as each line is a
-- paragraph of the note.
local function wrap_selection(open, close, mode)
  local s = vim.api.nvim_buf_get_mark(0, '<')
  local e = vim.api.nvim_buf_get_mark(0, '>')
  for row = s[1] - 1, e[1] - 1 do
    local line = vim.api.nvim_buf_get_lines(0, row, row + 1, false)[1] or ''
    local a, b
    if mode == 'V' then
      a, b = content_start(line), #line
    else
      a = (row == s[1] - 1) and s[2] or content_start(line)
      if row == e[1] - 1 then
        local last = math.min(e[2], math.max(#line - 1, 0))
        b = last + vim.str_utf_end(line, last + 1) + 1
      else
        b = #line
      end
    end
    wrap_line(row, a, b, open, close)
  end
end

local function wrap(open, close)
  local mode = vim.api.nvim_get_mode().mode
  if mode == 'v' or mode == 'V' or mode == '\22' then
    vim.cmd('normal! \27')
    wrap_selection(open, close, mode)
  elseif mode:sub(1, 1) == 'i' then
    local pos = vim.api.nvim_win_get_cursor(0)
    vim.api.nvim_buf_set_text(0, pos[1] - 1, pos[2], pos[1] - 1, pos[2], {{ open .. close }})
    vim.api.nvim_win_set_cursor(0, {{ pos[1], pos[2] + #open }})
  else
    -- The word under the cursor.
    local line = vim.api.nvim_get_current_line()
    local col = vim.api.nvim_win_get_cursor(0)[2] + 1
    local a, b = col, col
    local word = '[%w_\128-\255]'
    if not line:sub(col, col):match(word) then return end
    while a > 1 and line:sub(a - 1, a - 1):match(word) do a = a - 1 end
    while b < #line and line:sub(b + 1, b + 1):match(word) do b = b + 1 end
    wrap_line(vim.api.nvim_win_get_cursor(0)[1] - 1, a - 1, b, open, close)
  end
end
M.wrap = wrap

for i = 1, 10 do
  local key = tostring(i % 10)
  local c, h = text_colors[i], highlight_colors[i]
  for _, lhs in ipairs({{ '<C-c>' .. key, '<C-c><C-' .. key .. '>' }}) do
    vim.keymap.set({{ 'n', 'x', 'i' }}, lhs, function() wrap('<span style="color:' .. c .. '">', '</span>') end, {{ desc = 'OneCoat: colour ' .. key }})
  end
  for _, lhs in ipairs({{ '<C-h>' .. key, '<C-h><C-' .. key .. '>' }}) do
    vim.keymap.set({{ 'n', 'x', 'i' }}, lhs, function() wrap('<mark style="background:' .. h .. '">', '</mark>') end, {{ desc = 'OneCoat: highlight ' .. key }})
  end
end

-- No file: OneCoat keeps the note up to date as you type.
vim.bo.buftype = 'acwrite'
vim.api.nvim_buf_set_name(0, 'OneCoat.md')
vim.bo.filetype = 'markdown'
vim.api.nvim_create_autocmd('BufWriteCmd', {{ buffer = 0, callback = function()
  vim.bo.modified = false
  notify('write')
  vim.api.nvim_echo({{ {{ 'OneCoat speichert selbst' }} }}, false, {{}})
end }})
vim.api.nvim_create_autocmd({{ 'TextChanged', 'TextChangedI' }}, {{ buffer = 0, callback = function() vim.bo.modified = false end }})
"#,
        text = list(&ONENOTE_TEXT_COLORS),
        high = list(&ONENOTE_HIGHLIGHT_COLORS),
    ));
    if let Some(p) = extra.filter(|p| p.exists()) {
        s.push_str(&format!("\n-- The user's own additions.\npcall(dofile, {:?})\n", p.to_string_lossy()));
    }
    s
}
