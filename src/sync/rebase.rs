// SPDX-License-Identifier: GPL-3.0-or-later
//! The merge in use today: replay the unsaved edits, one by one, on the file as it is now.
//!
//! An edit whose item is still there as it was applies. One whose item changed or vanished meanwhile
//! is matched with what the other side made of that item (the item on that page that is new
//! there, of the same kind, overlapping it most), and that pair is a [Conflict]. Two exceptions
//! are not asked about: an item deleted on both sides, and later edits to an item already in a
//! conflict, which update that conflict (moving a stroke twice is one question).

use super::{Conflict, Merged, Merger};
use crate::doc::{bbox, kind, Doc};
use crate::ops::{Miss, Op};
use serde_json::Value;

pub struct Rebase;

impl Merger for Rebase {
    fn merge(&self, base: &Doc, theirs: &Doc, mine: &[Op]) -> Merged {
        let mut doc = theirs.clone();
        let mut applied = Vec::new();
        let mut conflicts: Vec<Conflict> = Vec::new();
        // What the other side made of items, per page: present there, not in the base. Each is
        // claimed by one conflict at most.
        let mut taken: Vec<(usize, usize)> = Vec::new();
        for op in mine {
            // A later edit of an item already in conflict changes what "mine" is.
            let follows = |c: &Conflict, page: usize, item: &Value| c.page == page && c.mine.as_ref() == Some(item);
            match op {
                Op::Replace { page, old, new, .. } => {
                    if let Some(c) = conflicts.iter_mut().find(|c| follows(c, *page, old)) {
                        c.mine = Some(new.clone());
                        continue;
                    }
                }
                Op::Remove { page, item, .. } => {
                    if let Some(c) = conflicts.iter_mut().find(|c| follows(c, *page, item)) {
                        c.mine = None;
                        continue;
                    }
                }
                _ => {}
            }
            match op.apply(&mut doc) {
                Ok(()) => applied.push(op.clone()),
                Err(miss) => {
                    let (page, before, after) = match op {
                        Op::Add { page, item, .. } => (*page, None, Some(item.clone())),
                        Op::Replace { page, old, new, .. } => (*page, Some(old.clone()), Some(new.clone())),
                        Op::Remove { page, item, .. } => (*page, Some(item.clone()), None),
                        Op::Asset { .. } => continue,
                    };
                    let theirs = match (&miss, &before) {
                        (Miss::NoItem, Some(b)) => counterpart(base, &doc, &applied, page, b, &taken),
                        _ => None,
                    };
                    if let Some((at, _)) = &theirs {
                        taken.push((page, *at));
                    }
                    if theirs.is_none() && after.is_none() {
                        continue; // deleted on both sides
                    }
                    let (theirs_at, theirs) = theirs.map_or((0, None), |(at, v)| (at, Some(v)));
                    conflicts.push(Conflict { page, base: before, mine: after, theirs, theirs_at });
                }
            }
        }
        Merged { doc, applied, conflicts }
    }
}

/// The other side's version of [item] on [page] of [doc]: an item new there (not in [base], not
/// put there by an edit replayed from here), of the same kind, overlapping it most.
fn counterpart(base: &Doc, doc: &Doc, applied: &[Op], page: usize, item: &Value, taken: &[(usize, usize)]) -> Option<(usize, Value)> {
    let ours = |v: &Value| applied.iter().any(|op| matches!(op, Op::Add { page: p, item: i, .. } | Op::Replace { page: p, new: i, .. } if *p == page && i == v));
    let b = bbox(item);
    let mut best: Option<(f64, usize)> = None;
    for (i, v) in doc.items(page).iter().enumerate() {
        if kind(v) != kind(item) || taken.contains(&(page, i)) || base.items(page).contains(v) || ours(v) {
            continue;
        }
        let score = match (b, bbox(v)) {
            (Some(a), Some(c)) => overlap(a, c),
            _ => 0.0,
        };
        if score > 0.0 && best.is_none_or(|(s, _)| score > s) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| (i, doc.items(page)[i].clone()))
}

/// How much two boxes `[x, y, w, h]` share, 0..1 (intersection over union; a zero-size box
/// counts as a 1 px one so a dot still overlaps itself).
fn overlap(a: [f64; 4], b: [f64; 4]) -> f64 {
    let g = |r: [f64; 4]| [r[0], r[1], r[0] + r[2].max(1.0), r[1] + r[3].max(1.0)];
    let (a, b) = (g(a), g(b));
    let w = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let h = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let inter = w * h;
    let area = |r: [f64; 4]| (r[2] - r[0]) * (r[3] - r[1]);
    let union = area(a) + area(b) - inter;
    if union > 0.0 { inter / union } else { 0.0 }
}
