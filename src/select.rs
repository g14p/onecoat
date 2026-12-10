// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! Which items a lasso takes, and which item a click is on. The lasso follows xnotes'
//! SelectionMath: an item is in when the loop touches what the item draws (its ink within the
//! ink's half width, a shape's outline, an image's edge, a text box's frame) or goes all the way
//! round it. Locked items are left out; items sharing a `group` id come along together.

use crate::doc::text_height;
use crate::note::Item;
use serde_json::Value;

type P = [f64; 2];

/// One run of what an item draws, closed back to its start or not.
struct Line {
    pts: Vec<P>,
    closed: bool,
}

/// What an item draws, as lines, and how far its ink spreads either side of them.
fn drawn(item: &Item, value: &Value) -> (Vec<Line>, f64) {
    match item {
        Item::Stroke(s) => (vec![Line { pts: s.samples.iter().map(|p| [p[0], p[1]]).collect(), closed: false }], s.base_width / 2.0),
        Item::Shape(s) => (vec![Line { pts: s.outline.clone(), closed: s.closed }], s.width / 2.0),
        // Tape is all body: its centre line, as wide as the tape.
        Item::Tape(t) => (vec![Line { pts: t.points.clone(), closed: false }], t.width / 2.0),
        Item::Image(i) => (vec![Line { pts: image_corners(i.rect, i.angle + i.orientation as f64 * std::f64::consts::FRAC_PI_2).to_vec(), closed: true }], 0.0),
        Item::Text(t) => {
            let h = text_height(value);
            (vec![Line { pts: vec![[t.x, t.y], [t.x + t.width, t.y], [t.x + t.width, t.y + h], [t.x, t.y + h]], closed: true }], 0.0)
        }
        Item::Unknown(_) => (vec![], 0.0),
    }
}

/// An image box `[x, y, w, h]`'s corners, turned [angle] radians about its centre.
pub fn image_corners(r: [f64; 4], angle: f64) -> [P; 4] {
    let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    let (s, c) = angle.sin_cos();
    [[r[0], r[1]], [r[0] + r[2], r[1]], [r[0] + r[2], r[1] + r[3]], [r[0], r[1] + r[3]]].map(|[x, y]| {
        let (dx, dy) = (x - cx, y - cy);
        [cx + dx * c - dy * s, cy + dx * s + dy * c]
    })
}

fn locked(v: &Value) -> bool {
    v.get("locked").and_then(Value::as_bool) == Some(true)
}

/// Inside [ring] by the even-odd rule.
pub fn inside(ring: &[P], p: P) -> bool {
    let mut odd = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            odd = !odd;
        }
    }
    odd
}

fn dist_pt_seg(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

fn cross(o: P, a: P, b: P) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn dist_seg_seg(p: P, q: P, a: P, b: P) -> f64 {
    let (d1, d2, d3, d4) = (cross(a, b, p), cross(a, b, q), cross(p, q, a), cross(p, q, b));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return 0.0;
    }
    dist_pt_seg(p, a, b).min(dist_pt_seg(q, a, b)).min(dist_pt_seg(a, p, q)).min(dist_pt_seg(b, p, q))
}

fn segments(l: &Line) -> impl Iterator<Item = (P, P)> + '_ {
    let n = l.pts.len();
    let count = if l.closed { n } else { n.saturating_sub(1) };
    (0..count).map(move |k| (l.pts[k], l.pts[(k + 1) % n]))
}

/// Whether the loop [ring] takes an item drawing [lines] with ink [reach].
fn meets(ring: &[P], lines: &[Line], reach: f64) -> bool {
    if lines.iter().any(|l| l.pts.first().is_some_and(|p| inside(ring, *p))) {
        return true;
    }
    let n = ring.len();
    lines.iter().any(|l| {
        if l.pts.len() == 1 {
            return (0..n).any(|e| dist_pt_seg(l.pts[0], ring[e], ring[(e + 1) % n]) <= reach);
        }
        segments(l).any(|(p, q)| (0..n).any(|e| dist_seg_seg(p, q, ring[e], ring[(e + 1) % n]) <= reach))
    })
}

/// The items (indices, ascending) a lasso [ring] takes, from a page's [items] as drawn and as
/// stored ([values], for `locked` and `group`).
pub fn lasso(items: &[Item], values: &[Value], ring: &[P]) -> Vec<usize> {
    if ring.len() < 3 {
        return vec![];
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in ring {
        (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
    }
    let mut out: Vec<usize> = items
        .iter()
        .zip(values)
        .enumerate()
        .filter(|(_, (_, v))| !locked(v))
        .filter(|(_, (it, v))| {
            let (lines, reach) = drawn(it, v);
            // Skip what is out of the loop's reach before the exact test.
            let near = lines.iter().flat_map(|l| &l.pts).any(|p| p[0] >= x0 - reach - 1.0 && p[0] <= x1 + reach + 1.0 && p[1] >= y0 - reach - 1.0 && p[1] <= y1 + reach + 1.0)
                || lines.iter().any(|l| l.closed && l.pts.len() >= 3 && inside(&l.pts, ring[0]));
            near && meets(ring, &lines, reach)
        })
        .map(|(i, _)| i)
        .collect();
    with_groups(values, &mut out);
    out
}

/// Add every unlocked item that shares a group with one in [sel].
pub fn with_groups(values: &[Value], sel: &mut Vec<usize>) {
    let groups: Vec<i64> = sel.iter().filter_map(|&i| values.get(i)?.get("group")?.as_i64()).collect();
    if groups.is_empty() {
        return;
    }
    for (i, v) in values.iter().enumerate() {
        if !locked(v) && v.get("group").and_then(Value::as_i64).is_some_and(|g| groups.contains(&g)) && !sel.contains(&i) {
            sel.push(i);
        }
    }
    sel.sort_unstable();
}

/// The topmost unlocked item at [p]: ink within its half width plus [tol], inside an image or a
/// text box, or on a shape's outline (or inside it when filled).
pub fn hit(items: &[Item], values: &[Value], p: P, tol: f64) -> Option<usize> {
    for i in (0..items.len()).rev() {
        let v = values.get(i).unwrap_or(&Value::Null);
        if locked(v) {
            continue;
        }
        let (lines, reach) = drawn(&items[i], v);
        let filled = match &items[i] {
            Item::Image(_) | Item::Text(_) => true,
            Item::Shape(s) => s.fill.is_some() && s.closed,
            _ => false,
        };
        if filled && lines.iter().any(|l| l.pts.len() >= 3 && inside(&l.pts, p)) {
            return Some(i);
        }
        let near = lines.iter().any(|l| if l.pts.len() == 1 { dist_pt_seg(p, l.pts[0], l.pts[0]) <= reach + tol } else { segments(l).any(|(a, b)| dist_pt_seg(p, a, b) <= reach + tol) });
        if near {
            return Some(i);
        }
    }
    None
}

/// Smallest side an image can be resized to, in content px.
const MIN_SIDE: f64 = 4.0;

/// The eight handles of a picture's box [r] (x, y, w, h): its corners 0–3 clockwise from the top
/// left, then the middles of its top (4), right (5), bottom (6) and left (7) edges.
pub fn handles(r: [f64; 4]) -> [P; 8] {
    let (x0, y0, x1, y1) = (r[0], r[1], r[0] + r[2], r[1] + r[3]);
    let (mx, my) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [mx, y0], [x1, my], [mx, y1], [x0, my]]
}

/// Box `[x, y, w, h]` with handle [corner] (see [handles]) dragged to [to]. A corner (0–3) moves
/// from the opposite corner left in place; [keep_aspect]: the box keeps its shape, following
/// whichever way the pointer pulls further. An edge (4–7) moves only its side, stretching the
/// picture one way.
pub fn resize(r: [f64; 4], corner: usize, to: P, keep_aspect: bool) -> [f64; 4] {
    // An edge handle (4–7) moves that one side: the other axis stays as it is.
    match corner {
        4 => {
            let h = (r[1] + r[3] - to[1]).max(MIN_SIDE);
            return [r[0], r[1] + r[3] - h, r[2], h];
        }
        5 => return [r[0], r[1], (to[0] - r[0]).max(MIN_SIDE), r[3]],
        6 => return [r[0], r[1], r[2], (to[1] - r[1]).max(MIN_SIDE)],
        7 => {
            let w = (r[0] + r[2] - to[0]).max(MIN_SIDE);
            return [r[0] + r[2] - w, r[1], w, r[3]];
        }
        _ => {}
    }
    let fixed = match corner % 4 {
        0 => [r[0] + r[2], r[1] + r[3]],
        1 => [r[0], r[1] + r[3]],
        2 => [r[0], r[1]],
        _ => [r[0] + r[2], r[1]],
    };
    // Which way from the fixed corner the dragged corner lies.
    let sx = if corner % 4 == 1 || corner % 4 == 2 { 1.0 } else { -1.0 };
    let sy = if corner % 4 >= 2 { 1.0 } else { -1.0 };
    let aspect = if r[3] > 0.0 { r[2] / r[3] } else { 1.0 };
    let mut w = ((to[0] - fixed[0]) * sx).max(0.0);
    let mut h = ((to[1] - fixed[1]) * sy).max(0.0);
    if keep_aspect {
        if w / aspect > h { h = w / aspect } else { w = h * aspect }
        // Never smaller than MIN_SIDE on its short side.
        let grow = (MIN_SIDE / w.min(h).max(1e-9)).max(1.0);
        if w.min(h) < MIN_SIDE {
            (w, h) = if aspect >= 1.0 { (MIN_SIDE * aspect, MIN_SIDE) } else { (MIN_SIDE, MIN_SIDE / aspect) };
        } else {
            (w, h) = (w * grow, h * grow);
        }
    } else {
        (w, h) = (w.max(MIN_SIDE), h.max(MIN_SIDE));
    }
    let x = if sx > 0.0 { fixed[0] } else { fixed[0] - w };
    let y = if sy > 0.0 { fixed[1] } else { fixed[1] - h };
    [x, y, w, h]
}

/// Where a pasted or inserted image of [w] × [h] pixels goes: one pixel a content px, at most 80 %
/// of the page's [page_width], centred on [at].
pub fn place_image(w: u32, h: u32, at: P, page_width: f64) -> [f64; 4] {
    let (w, h) = (w.max(1) as f64, h.max(1) as f64);
    let scale = (page_width * 0.8 / w).min(1.0);
    let (w, h) = (w * scale, h * scale);
    [at[0] - w / 2.0, at[1] - h / 2.0, w, h]
}

/// The items (indices, ascending) the stroke eraser takes as its circle of [radius] sweeps from
/// [from] to [to], following the phone's EraseRule: whole strokes, shape outlines and tape it
/// touches, a dropped colour touched anywhere; never pictures, text boxes or locked items.
pub fn erased(items: &[Item], values: &[Value], from: P, to: P, radius: f64) -> Vec<usize> {
    let (x0, y0) = (from[0].min(to[0]) - radius, from[1].min(to[1]) - radius);
    let (x1, y1) = (from[0].max(to[0]) + radius, from[1].max(to[1]) + radius);
    items
        .iter()
        .zip(values)
        .enumerate()
        .filter(|(_, (it, v))| !locked(v) && matches!(it, Item::Stroke(_) | Item::Shape(_) | Item::Tape(_)))
        .filter(|(_, (it, v))| {
            let (lines, reach) = drawn(it, v);
            let dropped = crate::doc::kind(v) == "fill";
            if dropped && lines.iter().any(|l| l.pts.len() >= 3 && (inside(&l.pts, from) || inside(&l.pts, to))) {
                return true;
            }
            let near = lines.iter().flat_map(|l| &l.pts).any(|p| p[0] >= x0 - reach && p[0] <= x1 + reach && p[1] >= y0 - reach && p[1] <= y1 + reach)
                || lines.iter().any(|l| segments(l).any(|(a, b)| a[0].min(b[0]) <= x1 + reach && a[0].max(b[0]) >= x0 - reach && a[1].min(b[1]) <= y1 + reach && a[1].max(b[1]) >= y0 - reach));
            near && lines.iter().any(|l| {
                if l.pts.len() == 1 {
                    dist_pt_seg(l.pts[0], from, to) <= radius + reach
                } else {
                    segments(l).any(|(a, b)| dist_seg_seg(a, b, from, to) <= radius + reach)
                }
            })
        })
        .map(|(i, _)| i)
        .collect()
}

/// Shift- or Ctrl-click on an item (INTENTIONS 109): [group] (the item and its group) joins the
/// selection [sel], or leaves it when it is in it. In page order, without repeats.
pub fn toggled(sel: &[usize], group: &[usize]) -> Vec<usize> {
    let mut out: Vec<usize> = if group.iter().any(|i| sel.contains(i)) {
        sel.iter().copied().filter(|i| !group.contains(i)).collect()
    } else {
        sel.iter().chain(group).copied().collect()
    };
    out.sort_unstable();
    out.dedup();
    out
}
