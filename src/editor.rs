// SPDX-License-Identifier: GPL-3.0-or-later
//! The editor's state between frames, and what its gestures turn into: the operations
//! (ops.rs) that move, delete and insert items. The window (app.rs) does the drawing and the input.

use crate::doc::{image_item, translated, Doc};
use crate::ops::Op;
use crate::select::place_image;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Scroll by dragging; a click selects the item under it.
    Hand,
    /// Draw a loop round items to select them.
    Lasso,
    /// Click to write a text box, or into one to change it.
    Text,
    /// Draw with the pen, the pencil or the highlighter (draw.rs).
    Draw(crate::draw::Kind),
    /// The stroke eraser: takes whole the strokes, shapes and tape it touches (as the phone's).
    Erase,
}

/// Whether a press on the page starts [tool]'s gesture at once: the pen, pencil, highlighter and
/// eraser (E and Shift+E alike) do. egui calls a press a drag only after 6 points of movement or
/// 0.8 s, and waiting for that made strokes and erasing start late (owner). With drawing after a
/// tap ([tap_draw]) a tap arms the pen, so a press does not draw there.
pub fn starts_on_press(tool: Tool, tap_draw: bool) -> bool {
    match tool {
        Tool::Draw(_) => !tap_draw,
        Tool::Erase => true,
        Tool::Hand | Tool::Lasso | Tool::Text => false,
    }
}

/// What the pointer did during one frame, in order (egui's events, primary button only).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerStep {
    Moved([f32; 2]),
    Pressed([f32; 2]),
    Released([f32; 2]),
}

/// What a stroke (pen, pencil, highlighter, eraser) does with them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StrokeStep {
    Begin([f32; 2]),
    Follow([f32; 2]),
    End,
}

/// The strokes in one frame's pointer events, in order. A fast hand (or a busy frame) can put
/// several presses and releases into one frame; the moves made with the button up between them
/// draw nothing, so they never join two strokes (owner: a fast H got lines he did not draw).
/// [stroking]: a stroke is under way from the frame before. [starts_here]: whether a press at
/// that point is on the page. Returns the steps and whether a stroke is still under way.
pub fn stroke_steps(events: &[PointerStep], mut stroking: bool, starts_here: impl Fn([f32; 2]) -> bool) -> (Vec<StrokeStep>, bool) {
    let mut steps = vec![];
    for e in events {
        match *e {
            PointerStep::Pressed(p) if !stroking && starts_here(p) => {
                steps.push(StrokeStep::Begin(p));
                stroking = true;
            }
            PointerStep::Moved(p) if stroking => steps.push(StrokeStep::Follow(p)),
            PointerStep::Released(p) if stroking => {
                steps.push(StrokeStep::Follow(p));
                steps.push(StrokeStep::End);
                stroking = false;
            }
            _ => {}
        }
    }
    (steps, stroking)
}

/// The tool after something was pasted: a picture switches to the hand, so it can be dragged
/// where it belongs right away (owner); text keeps the tool.
pub fn tool_after_paste(tool: Tool, picture: bool) -> Tool {
    if picture { Tool::Hand } else { tool }
}

/// A tool used only while its key is held (Shift+E: the eraser, owner), then the one before it
/// comes back.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HeldTool {
    before: Option<Tool>,
}

impl HeldTool {
    /// The key went down (or repeats): [held] while it is down, from [current].
    pub fn press(&mut self, current: Tool, held: Tool) -> Tool {
        if self.before.is_none() {
            self.before = Some(current);
        }
        held
    }

    /// The key went up: the tool from before, unless another one was picked meanwhile.
    pub fn release(&mut self, current: Tool, held: Tool) -> Tool {
        match self.before.take() {
            Some(b) if current == held => b,
            _ => current,
        }
    }

    pub fn active(&self) -> bool {
        self.before.is_some()
    }
}

/// The stroke eraser's radius in screen px: the same size on screen at any zoom, as on the phone.
pub const ERASER_RADIUS: f64 = 10.0;

/// Selected items, all on one page (indices ascending).
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    pub page: usize,
    pub items: Vec<usize>,
}

/// A pointer gesture in progress, in the content px of its page.
#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    Lasso { page: usize, points: Vec<[f64; 2]> },
    Move { page: usize, from: [f64; 2], delta: [f64; 2] },
    Resize { page: usize, item: usize, corner: usize, rect: [f64; 4] },
    /// A stroke being drawn: its samples `[x, y, pressure]` in content px.
    Draw { page: usize, points: Vec<[f64; 3]> },
    /// The stroke eraser sweeping: where it was last, and the items it has taken (hidden until
    /// it lifts, then deleted in one undo step).
    Erase { page: usize, last: [f64; 2], taken: Vec<usize> },
}

/// A text box being typed into.
#[derive(Debug, Clone, PartialEq)]
pub struct Typing {
    pub page: usize,
    /// The item it changes; None for a new box.
    pub index: Option<usize>,
    pub original: Option<Value>,
    pub pos: [f64; 2],
    pub width: f64,
    pub text: String,
    pub point_size: f64,
    pub rgba: [u8; 4],
}

/// Move items [items] of [page] by (dx, dy) content px.
pub fn move_ops(doc: &Doc, page: usize, items: &[usize], dx: f64, dy: f64) -> Vec<Op> {
    items
        .iter()
        .filter_map(|&i| {
            let old = doc.items(page).get(i)?.clone();
            let new = translated(&old, dx, dy);
            Some(Op::Replace { page, at: i, old, new })
        })
        .collect()
}

/// Delete items [items] of [page], from the top down so each index still holds when it runs.
pub fn delete_ops(doc: &Doc, page: usize, items: &[usize]) -> Vec<Op> {
    let mut v: Vec<usize> = items.to_vec();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.dedup();
    v.into_iter().filter_map(|i| Some(Op::Remove { page, at: i, item: doc.items(page).get(i)?.clone() })).collect()
}

/// Put the PNG [png] of [w] × [h] pixels on [page], on top, centred at [at]. Returns the
/// operations and the new item's index.
pub fn image_ops(doc: &Doc, page: usize, png: Vec<u8>, w: u32, h: u32, at: [f64; 2]) -> (Vec<Op>, usize) {
    let name = doc.fresh_asset_name("png");
    let page_w = doc.pages().get(page).and_then(|p| p.get("width")).and_then(Value::as_f64).unwrap_or(1240.0);
    let rect = place_image(w, h, at, page_w);
    let index = doc.items(page).len();
    (vec![Op::Asset { name: name.clone(), data: Arc::new(png) }, Op::Add { page, at: index, item: image_item(&name, rect, w, h) }], index)
}

/// A picture file's bytes as PNG (the format xnotes stores pictures in), with its pixel size.
pub fn to_png(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let img = image::load_from_memory(bytes).map_err(|_| "this is not a picture the editor can read (PNG, JPEG, WebP)".to_string())?;
    let (w, h) = (img.width(), img.height());
    if bytes.starts_with(b"\x89PNG") {
        return Ok((bytes.to_vec(), w, h));
    }
    Ok((png(img.to_rgba8().as_raw(), w, h)?, w, h))
}

/// RGBA pixels (a pasted picture) as PNG.
pub fn png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_raw(w, h, rgba.to_vec()).ok_or("the picture's size does not match its pixels")?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// A file named by pasted text: a path, or a `file://` URI as file managers copy them (first line).
pub fn pasted_path(text: &str) -> Option<PathBuf> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let path = match line.strip_prefix("file://") {
        Some(rest) => percent_decode(rest.strip_prefix("localhost").unwrap_or(rest)),
        None => line.to_string(),
    };
    let p = PathBuf::from(path);
    (p.is_absolute() && p.is_file()).then_some(p)
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Where the file dialog for importing a PDF opens (INTENTIONS 65): the computer's home folder
/// ([home], `$HOME`), else [fallback] (the folder the note will go into).
pub fn pdf_dialog_start(home: Option<std::path::PathBuf>, fallback: &std::path::Path) -> std::path::PathBuf {
    crate::platform::dialog_start(home, fallback)
}

/// Picture files the editor inserts (by extension).
pub fn is_picture(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_ascii_lowercase().as_str()))
}
