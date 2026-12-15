// SPDX-License-Identifier: GPL-3.0-or-later
//! Edits as operations on a [Doc]. xnotes items carry no ids, so an operation names its item by
//! value, with the index it had as a hint: replayed on a file that changed meanwhile, it finds the
//! same item wherever it moved in the list, and misses (rather than hitting a different item) when
//! the item itself was changed or removed. Every operation has an exact inverse, for undo.

use crate::doc::Doc;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Put [item] on [page] at index [at] (or on top, when the page is shorter now).
    Add { page: usize, at: usize, item: Value },
    /// Take [item] off [page]; [at] is where it was.
    Remove { page: usize, at: usize, item: Value },
    /// Change [old] into [new], in place (its z-order kept).
    Replace { page: usize, at: usize, old: Value, new: Value },
    /// An image's bytes, for the items that show it. Applying it twice is harmless.
    Asset { name: String, data: Arc<Vec<u8>> },
    /// Put [page] (a whole page object) in at [at] (or last, when there are fewer pages now).
    AddPage { at: usize, page: Value },
    /// Take [page] out; [at] is where it was.
    RemovePage { at: usize, page: Value },
    /// The flow (the note's rich text, `flow.xml`) changed from [old] to [new]; None is none.
    Flow { old: Option<Arc<Vec<u8>>>, new: Option<Arc<Vec<u8>>> },
}

/// Why an operation could not be applied.
#[derive(Debug, Clone, PartialEq)]
pub enum Miss {
    NoPage(usize),
    /// The item is not on the page any more (changed or removed).
    NoItem,
}

impl std::fmt::Display for Miss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Miss::NoPage(p) => write!(f, "page {} is not in the note any more", p + 1),
            Miss::NoItem => write!(f, "the item is not on the page any more"),
        }
    }
}

/// Where [item] is on [items]: at [hint] if it is still there, else the nearest equal item.
pub fn locate(items: &[Value], hint: usize, item: &Value) -> Option<usize> {
    if items.get(hint) == Some(item) {
        return Some(hint);
    }
    items.iter().enumerate().filter(|(_, it)| *it == item).min_by_key(|(i, _)| i.abs_diff(hint)).map(|(i, _)| i)
}

impl Op {
    pub fn page(&self) -> Option<usize> {
        match self {
            Op::Add { page, .. } | Op::Remove { page, .. } | Op::Replace { page, .. } => Some(*page),
            Op::Asset { .. } | Op::AddPage { .. } | Op::RemovePage { .. } | Op::Flow { .. } => None,
        }
    }

    /// Adds or removes a page (every page after it moves).
    pub fn is_page_op(&self) -> bool {
        matches!(self, Op::AddPage { .. } | Op::RemovePage { .. })
    }

    pub fn apply(&self, doc: &mut Doc) -> Result<(), Miss> {
        match self {
            Op::Asset { name, data } => {
                doc.put_asset(name, data.clone());
                return Ok(());
            }
            Op::Flow { new, .. } => {
                // The flow as it is now, whatever another device made of it meanwhile.
                doc.set_entry(crate::flowview::ENTRY, new.clone());
                return Ok(());
            }
            Op::AddPage { at, .. } | Op::RemovePage { at, .. } if doc.is_canvas() => return Err(Miss::NoPage(*at)),
            Op::AddPage { at, page } => {
                let pages = doc.pages_mut();
                let at = (*at).min(pages.len());
                pages.insert(at, page.clone());
                shift_bookmarks(doc, at, 1);
                return Ok(());
            }
            Op::RemovePage { at, page } => {
                let i = locate(doc.pages(), *at, page).ok_or(Miss::NoPage(*at))?;
                doc.pages_mut().remove(i);
                shift_bookmarks(doc, i, -1);
                return Ok(());
            }
            _ => {}
        }
        let page = self.page().unwrap_or(0);
        let items = doc.items_mut(page).ok_or(Miss::NoPage(page))?;
        match self {
            Op::Add { at, item, .. } => items.insert((*at).min(items.len()), item.clone()),
            Op::Remove { at, item, .. } => {
                let i = locate(items, *at, item).ok_or(Miss::NoItem)?;
                items.remove(i);
            }
            Op::Replace { at, old, new, .. } => {
                let i = locate(items, *at, old).ok_or(Miss::NoItem)?;
                items[i] = new.clone();
            }
            Op::Asset { .. } | Op::AddPage { .. } | Op::RemovePage { .. } | Op::Flow { .. } => unreachable!(),
        }
        Ok(())
    }

    /// The operation that undoes this one.
    pub fn inverse(&self) -> Op {
        match self {
            Op::Add { page, at, item } => Op::Remove { page: *page, at: *at, item: item.clone() },
            Op::Remove { page, at, item } => Op::Add { page: *page, at: *at, item: item.clone() },
            Op::Replace { page, at, old, new } => Op::Replace { page: *page, at: *at, old: new.clone(), new: old.clone() },
            Op::Asset { .. } => self.clone(),
            Op::Flow { old, new } => Op::Flow { old: new.clone(), new: old.clone() },
            Op::AddPage { at, page } => Op::RemovePage { at: *at, page: page.clone() },
            Op::RemovePage { at, page } => Op::AddPage { at: *at, page: page.clone() },
        }
    }
}

/// Bookmarks on pages from [from] on move by [by] (a page was put in or taken out there).
fn shift_bookmarks(doc: &mut Doc, from: usize, by: i64) {
    if let Some(b) = doc.manifest_mut().get_mut("bookmarks").and_then(Value::as_array_mut) {
        for m in b {
            if let Some(p) = m.get("page").and_then(Value::as_u64) {
                if p as usize > from || (by > 0 && p as usize == from) {
                    m["page"] = Value::from((p as i64 + by).max(0));
                }
            }
        }
    }
}

/// A blank page the size of [like] (its paper style kept, its PDF page and items not).
pub fn blank_page(like: Option<&Value>) -> Value {
    let n = |k: &str, d: f64| like.and_then(|p| p.get(k)).and_then(Value::as_f64).unwrap_or(d);
    let mut p = serde_json::json!({"width": n("width", 1240.157), "height": n("height", 1753.937), "pdf_page": null, "items": []});
    if let Some(style) = like.and_then(|p| p.get("style")) {
        p["style"] = style.clone();
    }
    p
}

/// Apply [ops] in order, all or nothing (what was applied is undone again on a miss, rather than
/// copying a note that may hold a whole lecture).
pub fn apply_all(doc: &mut Doc, ops: &[Op]) -> Result<(), Miss> {
    for (n, op) in ops.iter().enumerate() {
        if let Err(m) = op.apply(doc) {
            for done in ops[..n].iter().rev() {
                let _ = done.inverse().apply(doc);
            }
            return Err(m);
        }
    }
    Ok(())
}
