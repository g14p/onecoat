// SPDX-License-Identifier: GPL-3.0-or-later
//! Ink that marks a line of typed text moves with the line (INTENTIONS 122).
//!
//! The note does not say which strokes belong to which text, so this guesses, cautiously: a
//! stroke or shape lies on a line when it is not much taller than the line, its middle is on the
//! line and most of its width is over the line's words (a circle round a word, an underline, a
//! highlight). When an edit made in OneCoat moves that line on its page, the ink moves by as
//! much. Ink taller than that, beside the words, on an empty line, or on a line that went to
//! another page stays where it was drawn. The moved ink is saved like any edit, so the phone
//! shows it where OneCoat put it.
//!
//! Pure: lines and ink boxes in, moves out.

/// A laid-out line of the flow: on [page], the [nth] line of paragraph [para], from [top] to
/// [bottom] in content px; its visible characters (not spaces) span [left]..[right] (equal: none).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub page: usize,
    pub para: usize,
    pub nth: usize,
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

/// A stroke or shape: item [index] on [page], its box `[x, y, w, h]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub page: usize,
    pub index: usize,
    pub rect: [f64; 4],
}

/// How much of the ink's width must lie over the line's words (widened by half a line height
/// each side). Up and down, its middle must be on the line.
const ON_LINE: f64 = 0.6;
/// Ink taller than this many line heights is a drawing, not a mark on a line.
const MAX_LINES: f64 = 1.8;

/// For each old paragraph, the new paragraph it became, or None. Paragraphs with the same text
/// pair in order (longest common subsequence); between two such pairs, the paragraphs left over
/// pair in order too, as far as both sides have some (an edited or split paragraph keeps its
/// first lines).
pub fn pair_paragraphs(old: &[String], new: &[String]) -> Vec<Option<usize>> {
    // The same start and end pair as they are; only the middle is compared (typing changes one
    // paragraph, so this stays quick in long notes).
    let pre = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let suf = old[pre..].iter().rev().zip(new[pre..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (on, nn) = (old.len(), new.len());
    let mid = pair_middle(&old[pre..on - suf], &new[pre..nn - suf]);
    let mut out: Vec<Option<usize>> = (0..pre).map(Some).collect();
    out.extend(mid.into_iter().map(|j| j.map(|j| j + pre)));
    out.extend((0..suf).map(|k| Some(nn - suf + k)));
    out
}

fn pair_middle(old: &[String], new: &[String]) -> Vec<Option<usize>> {
    let (n, m) = (old.len(), new.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if old[i] == new[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let mut out = vec![None; n];
    let (mut i, mut j) = (0, 0);
    let (mut gi, mut gj) = (0, 0);
    let fill = |out: &mut Vec<Option<usize>>, gi: usize, i: usize, gj: usize, j: usize| {
        for k in 0..(i - gi).min(j - gj) {
            out[gi + k] = Some(gj + k);
        }
    };
    while i < n && j < m {
        if old[i] == new[j] {
            fill(&mut out, gi, i, gj, j);
            out[i] = Some(j);
            i += 1;
            j += 1;
            (gi, gj) = (i, j);
        } else if l[i + 1][j] >= l[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    fill(&mut out, gi, n, gj, m);
    out
}

/// The moves: (page, item index, dy) for each mark that lies on an old line whose paragraph
/// ([pairs]) still has that line on the same page, at another height.
pub fn follow(old: &[Line], new: &[Line], pairs: &[Option<usize>], marks: &[Mark]) -> Vec<(usize, usize, f64)> {
    let mut out = Vec::new();
    for m in marks {
        let [_, y, _, h] = m.rect;
        let Some(line) = old.iter().filter(|l| l.page == m.page).find(|l| {
            let lh = l.bottom - l.top;
            let mid = y + h / 2.0;
            let (x, w) = (m.rect[0], m.rect[2]);
            let (a, b) = (l.left - lh / 2.0, l.right + lh / 2.0);
            let over = (x + w).min(b) - x.max(a);
            lh > 0.0 && l.right > l.left && h <= lh * MAX_LINES && mid >= l.top && mid < l.bottom && over >= ON_LINE * w.max(1.0)
        }) else {
            continue;
        };
        let Some(Some(para)) = pairs.get(line.para) else { continue };
        let Some(to) = new.iter().find(|l| l.para == *para && l.nth == line.nth) else { continue };
        let dy = to.top - line.top;
        if to.page == line.page && dy.abs() > 0.01 {
            out.push((m.page, m.index, dy));
        }
    }
    out
}

/// The lines of a laid-out flow, each with its place in its paragraph.
pub fn lines_of(frame: &crate::flowlayout::FlowFrame) -> Vec<Line> {
    let mut nth = std::collections::HashMap::<usize, usize>::new();
    let mut out = Vec::new();
    for (page, p) in frame.pages.iter().enumerate() {
        for l in &p.lines {
            let n = nth.entry(l.para_index).or_insert(0);
            let (left, right) = words_span(l);
            out.push(Line { page, para: l.para_index, nth: *n, top: l.top, bottom: l.bottom, left, right });
            *n += 1;
        }
    }
    out
}

/// The strokes and shapes of [doc]: the ink that can mark a line.
pub fn marks_of(doc: &crate::doc::Doc) -> Vec<Mark> {
    let mut out = Vec::new();
    for page in 0..doc.page_count() {
        for (index, it) in doc.items(page).iter().enumerate() {
            if matches!(crate::doc::kind(it), "stroke" | "shape") {
                if let Some(rect) = crate::doc::bbox(it) {
                    out.push(Mark { page, index, rect });
                }
            }
        }
    }
    out
}

/// The edits that move the ink of [doc] with the text, from [old] to [new] (flow and layout).
pub fn ops(doc: &crate::doc::Doc, old: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame), new: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame)) -> Vec<crate::ops::Op> {
    let texts = |f: &crate::flow::TextFlow| f.paragraphs.iter().map(crate::flow::Paragraph::plain_text).collect::<Vec<_>>();
    let pairs = pair_paragraphs(&texts(old.0), &texts(new.0));
    follow(&lines_of(old.1), &lines_of(new.1), &pairs, &marks_of(doc))
        .into_iter()
        .filter_map(|(page, at, dy)| {
            let it = doc.items(page).get(at)?.clone();
            let moved = crate::doc::translated(&it, 0.0, dy);
            Some(crate::ops::Op::Replace { page, at, old: it, new: moved })
        })
        .collect()
}

/// Whether [c] shows on the page: not a space, tab, page break or other control character, nor a
/// zero-width one. Only these can carry ink (INTENTIONS 122).
pub fn visible(c: char) -> bool {
    !(c.is_whitespace() || c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{2064}' | '\u{feff}' | '\u{ad}'))
}

/// Where a line's visible characters start and end; (0, 0) when it has none.
fn words_span(l: &crate::flowlayout::PlacedLine) -> (f64, f64) {
    let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
    for seg in &l.segs {
        for (k, c) in seg.text.chars().enumerate() {
            if !visible(c) {
                continue;
            }
            let Some(i) = (seg.start + k).checked_sub(l.start_char) else { continue };
            let (Some(&a), Some(&b)) = (l.xs.get(i), l.xs.get(i + 1)) else { continue };
            left = left.min(a.min(b));
            right = right.max(a.max(b));
        }
    }
    if left < right { (left, right) } else { (0.0, 0.0) }
}
