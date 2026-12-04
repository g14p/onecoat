// SPDX-License-Identifier: GPL-3.0-or-later
//! Searching a note (Ctrl+F or /): its text boxes, and the text of the PDF under it.

use serde_json::Value;

/// A page's text with a box per character (fractions of the page, top left 0,0), as read from
/// its PDF page ([crate::pdf::PdfDoc::page_text]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageText {
    pub text: String,
    /// One box `[x0, y0, x1, y1]` per character of [text].
    pub boxes: Vec<[f64; 4]>,
}

fn fold(c: char) -> char {
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

/// Where [needle] is in [hay], ignoring case and runs of white space: (first char, char count).
pub fn find_all(hay: &str, needle: &str) -> Vec<(usize, usize)> {
    let n: Vec<char> = needle.split_whitespace().collect::<Vec<_>>().join(" ").chars().map(fold).collect();
    if n.is_empty() {
        return vec![];
    }
    // The haystack with white space runs folded to one space, remembering where each char was.
    let mut h: Vec<char> = vec![];
    let mut at: Vec<usize> = vec![];
    let mut space = false;
    for (i, c) in hay.chars().enumerate() {
        if c.is_whitespace() {
            if !space && !h.is_empty() {
                h.push(' ');
                at.push(i);
            }
            space = true;
        } else {
            h.push(fold(c));
            at.push(i);
            space = false;
        }
    }
    let mut out = vec![];
    let mut i = 0;
    while i + n.len() <= h.len() {
        if h[i..i + n.len()] == n[..] {
            let (a, b) = (at[i], at[i + n.len() - 1]);
            out.push((a, b - a + 1));
            i += n.len();
        } else {
            i += 1;
        }
    }
    out
}

/// The boxes of [needle]'s matches on a PDF page: one box per line a match covers.
pub fn find_in_page(page: &PageText, needle: &str) -> Vec<[f64; 4]> {
    let mut out = vec![];
    for (start, len) in find_all(&page.text, needle) {
        let mut cur: Option<[f64; 4]> = None;
        for b in page.boxes.iter().skip(start).take(len) {
            if b[2] <= b[0] && b[3] <= b[1] {
                continue; // a space put in between words: no box
            }
            cur = match cur {
                // Same line (overlapping heights): grow the box.
                Some(c) if b[1] < c[3] && b[3] > c[1] => Some([c[0].min(b[0]), c[1].min(b[1]), c[2].max(b[2]), c[3].max(b[3])]),
                Some(c) => {
                    out.push(c);
                    Some(*b)
                }
                None => Some(*b),
            };
        }
        out.extend(cur);
    }
    out
}

/// The text boxes of a page ([items]) containing [needle]: their indices.
pub fn find_in_items(items: &[Value], needle: &str) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, it)| it.get("kind").and_then(Value::as_str) == Some("text"))
        .filter(|(_, it)| it.get("text").and_then(Value::as_str).is_some_and(|t| !find_all(t, needle).is_empty()))
        .map(|(i, _)| i)
        .collect()
}

/// A box on a PDF page ([PageText] fractions, unturned) on the note page that shows it, in content
/// px: the PDF page is turned [turn] quarter turns clockwise, fills the page's source
/// ([source] = `Page::source_size`), and is cut apart where [rooms] were inserted.
pub fn pdf_box_on_page(b: [f64; 4], turn: u8, source: (f64, f64), rooms: &[crate::note::Room]) -> [f64; 4] {
    let turn_pt = |x: f64, y: f64| match turn % 4 {
        0 => (x, y),
        1 => (1.0 - y, x),
        2 => (1.0 - x, 1.0 - y),
        _ => (y, 1.0 - x),
    };
    let (ax, ay) = turn_pt(b[0], b[1]);
    let (bx, by) = turn_pt(b[2], b[3]);
    let (sw, sh) = source;
    let shift = |c: f64, len: f64, sideways: bool| {
        let bands = crate::pdf::bands(rooms, len, sideways);
        let s = bands.iter().find(|band| c <= band.to + 1e-9).or(bands.last()).map_or(0.0, |band| band.shift);
        c + s
    };
    let (x0, x1) = (ax.min(bx) * sw, ax.max(bx) * sw);
    let (y0, y1) = (ay.min(by) * sh, ay.max(by) * sh);
    // The box moves with the band its middle is in, so it is not stretched over a room.
    let dx = shift((x0 + x1) / 2.0, sw, true) - (x0 + x1) / 2.0;
    let dy = shift((y0 + y1) / 2.0, sh, false) - (y0 + y1) / 2.0;
    [x0 + dx, y0 + dy, x1 + dx, y1 + dy]
}
