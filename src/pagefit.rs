// SPDX-License-Identifier: GPL-3.0-or-later
//! J / K: page by page through a note. The first press fits the page in view into the window,
//! whole and centred (zooming in or out as needed); once a page is shown so, each press goes on to
//! the next (J) or previous (K) page, fitted the same way.
//!
//! Stateless: whether the view already shows a page fitted is read from where it rests, so it
//! works whatever was done before (a wheel scroll, a pinch) and with quick repeated presses.
//! Pure, so it is testable without a window.

use crate::view::{MAX_ZOOM, MIN_ZOOM};

/// Room left around a fitted page, in screen points, on each side.
pub const PAD: f32 = 12.0;

/// The pages as laid out at zoom 1, in points from the content's top left: [x0, y0, x1, y1] each.
/// Everything scales with the zoom.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub pages: Vec<[f32; 4]>,
    /// The whole content's size at zoom 1.
    pub content: [f32; 2],
    /// Content narrower than the window is centred in it (a paged note; not a canvas).
    pub center_x: bool,
}

/// The view (zoom, offset) that shows page [i] whole and centred in [viewport], kept within how
/// far the view can scroll at that zoom.
pub fn fit(l: &Layout, i: usize, viewport: [f32; 2]) -> (f32, [f32; 2]) {
    let Some(r) = l.pages.get(i.min(l.pages.len().saturating_sub(1))) else { return (1.0, [0.0; 2]) };
    let (w, h) = ((r[2] - r[0]).max(1.0), (r[3] - r[1]).max(1.0));
    let z = ((viewport[0] - 2.0 * PAD) / w).min((viewport[1] - 2.0 * PAD) / h);
    let z = if z.is_finite() { z.clamp(MIN_ZOOM, MAX_ZOOM) } else { 1.0 };
    let mut o = [(r[0] + r[2]) / 2.0 * z - viewport[0] / 2.0, (r[1] + r[3]) / 2.0 * z - viewport[1] / 2.0];
    for (a, oa) in o.iter_mut().enumerate() {
        let room = viewport[a] - l.content[a] * z;
        let (lo, hi) = if room <= 0.0 { (0.0, -room) } else if a == 0 && l.center_x { (-room, 0.0) } else { (0.0, 0.0) };
        *oa = oa.clamp(lo, hi);
    }
    (z, o)
}

/// The view (zoom, offset) where page [i] fills [viewport]'s width ([PAD] each side), from the
/// note's top so its title shows: a new upright A4 note opens so (INTENTIONS 120).
pub fn fill_width(l: &Layout, i: usize, viewport: [f32; 2]) -> (f32, [f32; 2]) {
    let Some(r) = l.pages.get(i.min(l.pages.len().saturating_sub(1))) else { return (1.0, [0.0; 2]) };
    let z = (viewport[0] - 2.0 * PAD) / (r[2] - r[0]).max(1.0);
    let z = if z.is_finite() { z.clamp(MIN_ZOOM, MAX_ZOOM) } else { 1.0 };
    let room = viewport[0] - l.content[0] * z;
    let x = r[0] * z - PAD;
    let x = if room <= 0.0 { x.clamp(0.0, -room) } else if l.center_x { -room / 2.0 } else { 0.0 };
    (z, [x, 0.0])
}

/// Ctrl+Shift+Plus (INTENTIONS 126): the page in view at [rest] fills [viewport]'s width ([PAD]
/// each side), the spot at the view's top staying at the top.
pub fn fit_width(l: &Layout, rest: (f32, [f32; 2]), viewport: [f32; 2]) -> (f32, [f32; 2]) {
    let i = current(l, rest, viewport).unwrap_or(0);
    let (z, [x, _]) = fill_width(l, i, viewport);
    let top = rest.1[1] / rest.0.max(1e-6);
    let y = (top * z).clamp(0.0, (l.content[1] * z - viewport[1]).max(0.0));
    (z, [x, y])
}

/// [n] pages on ([n] < 0: back) from the page in view, fitted: 4j, 22k (INTENTIONS 106). One page
/// is [step] (the page in view fitted first, if it is not). Stops at the first and last page.
pub fn step_by(l: &Layout, rest: (f32, [f32; 2]), viewport: [f32; 2], n: i32) -> Option<(f32, [f32; 2])> {
    if n.abs() <= 1 {
        return step(l, rest, viewport, n.signum());
    }
    let cur = current(l, rest, viewport)?;
    Some(fit(l, (cur as i64 + n as i64).clamp(0, l.pages.len() as i64 - 1) as usize, viewport))
}

/// Page [number] (counted from 1) fitted, as vim's 5G: within the pages there are.
pub fn numbered(l: &Layout, viewport: [f32; 2], number: u32) -> Option<(f32, [f32; 2])> {
    let n = l.pages.len();
    (n > 0).then(|| fit(l, (number.max(1) as usize - 1).min(n - 1), viewport))
}

/// The first page ([last] false) or the last fitted, as vim's gg and G. None without pages.
pub fn edge(l: &Layout, viewport: [f32; 2], last: bool) -> Option<(f32, [f32; 2])> {
    let n = l.pages.len();
    (n > 0).then(|| fit(l, if last { n - 1 } else { 0 }, viewport))
}

/// gg with the page markers shown: the first page whole and centred in [viewport] below [top]
/// screen points kept free above its top edge, where the markers stand on it (owner's screenshot).
/// [top] 0 is [fit].
pub fn first_with_room(l: &Layout, viewport: [f32; 2], top: f32) -> (f32, [f32; 2]) {
    if top <= 0.0 {
        return fit(l, 0, viewport);
    }
    let (z, [x, _]) = fit(l, 0, [viewport[0], viewport[1] - top]);
    let Some(r) = l.pages.first() else { return (z, [x, 0.0]) };
    let y = (r[1] + r[3]) / 2.0 * z - (top + viewport[1]) / 2.0;
    (z, [x, y.clamp(0.0, (l.content[1] * z - viewport[1]).max(0.0))])
}

/// The page nearest the middle of the window for the view at [rest] (zoom, offset).
pub fn current(l: &Layout, rest: (f32, [f32; 2]), viewport: [f32; 2]) -> Option<usize> {
    let (z, o) = rest;
    let y = (o[1] + viewport[1] / 2.0) / z.max(1e-6);
    let d = |r: &[f32; 4]| if y < r[1] { r[1] - y } else if y > r[3] { y - r[3] } else { 0.0 };
    l.pages.iter().enumerate().min_by(|(_, a), (_, b)| d(a).total_cmp(&d(b))).map(|(i, _)| i)
}

/// Whether the view at [rest] shows page [i] fitted.
pub fn fitted(l: &Layout, i: usize, rest: (f32, [f32; 2]), viewport: [f32; 2]) -> bool {
    let (z, o) = fit(l, i, viewport);
    (rest.0 / z - 1.0).abs() < 0.01 && (rest.1[0] - o[0]).abs() < 2.0 && (rest.1[1] - o[1]).abs() < 2.0
}

/// Where a press of J ([dir] 1) or K ([dir] −1) takes the view resting at [rest]: the page in
/// view fitted, or, when it is already, the next or previous page fitted. None without pages.
pub fn step(l: &Layout, rest: (f32, [f32; 2]), viewport: [f32; 2], dir: i32) -> Option<(f32, [f32; 2])> {
    let cur = current(l, rest, viewport)?;
    let to = if fitted(l, cur, rest, viewport) { (cur as i64 + dir as i64).clamp(0, l.pages.len() as i64 - 1) as usize } else { cur };
    Some(fit(l, to, viewport))
}

/// Whether a key press is Ctrl+Shift+Plus (fill the width, INTENTIONS 126), on any layout. On a
/// German keyboard Shift turns + into *, which egui has no key for, so it names the key by its
/// place on a US keyboard: "]" (a US Ctrl+Shift+] comes as "}" instead).
pub fn fit_width_chord(key: eframe::egui::Key, physical: Option<eframe::egui::Key>, m: eframe::egui::Modifiers) -> bool {
    use eframe::egui::Key;
    m.command && m.shift && !m.alt && (matches!(key, Key::Plus | Key::Equals) || (key == Key::CloseBracket && physical == Some(Key::CloseBracket)))
}
