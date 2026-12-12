// SPDX-License-Identifier: GPL-3.0-or-later
//! Selected items carried from one page to another, or from one note to another: copied, cut and
//! pasted (Ctrl+C / X / V), or dragged (INTENTIONS 141). A [Clip] holds the items as they are in
//! the file and the bytes of the pictures they show, so it pastes into any note.

use crate::doc::{bbox, kind, translated, Doc};
use crate::ops::Op;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// Items taken from a page, with the pictures they show.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Clip {
    /// The items, in their page order (bottom first).
    pub items: Vec<Value>,
    /// Each picture's asset name in the note it came from, with its bytes.
    pub assets: Vec<(String, Arc<Vec<u8>>)>,
}

/// The box `[x, y, w, h]` round [items].
pub fn bounds(items: &[Value]) -> Option<[f64; 4]> {
    let boxes: Vec<[f64; 4]> = items.iter().filter_map(bbox).collect();
    let x0 = boxes.iter().map(|b| b[0]).reduce(f64::min)?;
    let y0 = boxes.iter().map(|b| b[1]).reduce(f64::min)?;
    let x1 = boxes.iter().map(|b| b[0] + b[2]).reduce(f64::max)?;
    let y1 = boxes.iter().map(|b| b[1] + b[3]).reduce(f64::max)?;
    Some([x0, y0, x1 - x0, y1 - y0])
}

impl Clip {
    /// Items [items] of [page] of [doc].
    pub fn take(doc: &Doc, page: usize, items: &[usize]) -> Clip {
        let mut idx = items.to_vec();
        idx.sort_unstable();
        idx.dedup();
        let items: Vec<Value> = idx.iter().filter_map(|&i| doc.items(page).get(i).cloned()).collect();
        let mut assets: Vec<(String, Arc<Vec<u8>>)> = Vec::new();
        for it in &items {
            if let Some(name) = it.get("asset").and_then(Value::as_str) {
                if let (Some(data), false) = (doc.asset(name), assets.iter().any(|(n, _)| n == name)) {
                    assets.push((name.to_string(), data.clone()));
                }
            }
        }
        Clip { items, assets }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds(&self.items)
    }

    /// The operations that put the clip on top of [page] of [doc] with its middle at [centre]
    /// (content px), and the indices the items get there.
    pub fn paste_ops(&self, doc: &Doc, page: usize, centre: [f64; 2]) -> (Vec<Op>, Vec<usize>) {
        let [dx, dy] = match self.bounds() {
            Some(b) => [centre[0] - (b[0] + b[2] / 2.0), centre[1] - (b[1] + b[3] / 2.0)],
            None => [0.0, 0.0],
        };
        self.paste_shifted(doc, page, dx, dy)
    }

    /// The operations that put the clip on top of [page] of [doc], moved by (dx, dy), and the
    /// indices the items get there. A picture keeps its asset where the note has the same bytes
    /// under that name, else it gets a name free in [doc]; groups get ids of their own, so the
    /// copy is not joined to the original.
    pub fn paste_shifted(&self, doc: &Doc, page: usize, dx: f64, dy: f64) -> (Vec<Op>, Vec<usize>) {
        let (dx, dy) = kept_on(doc, page, self.bounds(), dx, dy);
        let mut ops = Vec::new();
        let mut names: HashMap<&str, String> = HashMap::new();
        for (name, data) in &self.assets {
            let new = match doc.asset(name) {
                Some(have) if have.as_slice() == data.as_slice() => name.clone(),
                None => name.clone(),
                Some(_) => {
                    let ext = name.rsplit('.').next().filter(|e| e.len() <= 4).unwrap_or("png");
                    doc.fresh_asset_name(ext)
                }
            };
            if doc.asset(&new).is_none() {
                ops.push(Op::Asset { name: new.clone(), data: data.clone() });
            }
            names.insert(name.as_str(), new);
        }
        let mut next_group = max_group(doc) + 1;
        let mut groups: HashMap<i64, i64> = HashMap::new();
        let start = doc.items(page).len();
        let mut new_items = Vec::new();
        for (n, it) in self.items.iter().enumerate() {
            let mut v = translated(it, dx, dy);
            if let Some(new) = it.get("asset").and_then(Value::as_str).and_then(|a| names.get(a)) {
                v["asset"] = Value::from(new.clone());
            }
            if let Some(g) = it.get("group").and_then(Value::as_i64) {
                let id = *groups.entry(g).or_insert_with(|| {
                    next_group += 1;
                    next_group - 1
                });
                v["group"] = Value::from(id);
            }
            ops.push(Op::Add { page, at: start + n, item: v });
            new_items.push(start + n);
        }
        (ops, new_items)
    }

    /// The clipboard text for other programs: the text boxes' text, or what was copied.
    pub fn text(&self) -> String {
        let texts: Vec<&str> = self.items.iter().filter(|it| kind(it) == "text").filter_map(|it| it.get("text").and_then(Value::as_str)).collect();
        if !texts.is_empty() {
            return texts.join("\n\n");
        }
        let n = self.items.len();
        format!("OneCoat: {n} item{}", if n == 1 { "" } else { "s" })
    }
}

/// The shift (dx, dy) of items with box [b], changed so that on a page (not a canvas) they land
/// on it where they fit: none of them past an edge of [page].
fn kept_on(doc: &Doc, page: usize, b: Option<[f64; 4]>, dx: f64, dy: f64) -> (f64, f64) {
    let size = |k: &str| doc.pages().get(page).and_then(|p| p.get(k)).and_then(Value::as_f64);
    match (b, doc.is_canvas(), size("width"), size("height")) {
        (Some(b), false, Some(w), Some(h)) => {
            let cx = inside(b[0] + b[2] / 2.0 + dx, b[2], w);
            let cy = inside(b[1] + b[3] / 2.0 + dy, b[3], h);
            (cx - (b[0] + b[2] / 2.0), cy - (b[1] + b[3] / 2.0))
        }
        _ => (dx, dy),
    }
}

/// A middle [c] for a span [len] that keeps it within 0…[room] (centred when it is longer).
fn inside(c: f64, len: f64, room: f64) -> f64 {
    if len >= room { room / 2.0 } else { c.clamp(len / 2.0, room - len / 2.0) }
}

/// The highest group id in [doc] (0 when none).
fn max_group(doc: &Doc) -> i64 {
    (0..doc.page_count()).flat_map(|p| doc.items(p).iter()).filter_map(|it| it.get("group").and_then(Value::as_i64)).max().unwrap_or(0)
}

/// Move items [items] of page [from] to page [to] of the same note, by (dx, dy) in [from]'s
/// content px as seen on [to] (the window has worked out how the pages lie). They go on top there,
/// in their order; returns the operations and their indices on [to].
pub fn move_to_page_ops(doc: &Doc, from: usize, items: &[usize], to: usize, dx: f64, dy: f64) -> (Vec<Op>, Vec<usize>) {
    let clip = Clip::take(doc, from, items);
    let (dx, dy) = if from == to { (dx, dy) } else { kept_on(doc, to, clip.bounds(), dx, dy) };
    let mut ops = crate::editor::delete_ops(doc, from, items);
    let start = doc.items(to).len() - if from == to { ops.len() } else { 0 };
    let mut new = Vec::new();
    for (n, it) in clip.items.iter().enumerate() {
        ops.push(Op::Add { page: to, at: start + n, item: translated(it, dx, dy) });
        new.push(start + n);
    }
    (ops, new)
}
