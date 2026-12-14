// SPDX-License-Identifier: GPL-3.0-or-later
//! Smart overflow stopping (INTENTIONS 123): Enter on a full page eats blank lines below the
//! caret on that page before any text is pushed on to the next page, so typing on page 3 does
//! not move the text of page 11.
//!
//! When the new line would push the page's last line off the page, the blank paragraphs below the
//! caret on that page (only spaces, tabs or nothing; not list items, table cells or page breaks)
//! go, the lowest first, until the page's last line fits again. With none left (the blank lines
//! are above the caret, or the caret is on the last line), the text overflows as before.
//!
//! Enter never eats a blank line when that harms a drawing (md/stroke-text-overlap.md).
//!
//! Pure: the flow before and after the Enter and a layout function in, the paragraphs eaten out.

use crate::flow::{ListKind, Paragraph, TextFlow};
use crate::flowlayout::FlowFrame;

fn blank(p: &Paragraph) -> bool {
    p.list == ListKind::None && p.table.is_none() && !p.break_before && !p.plain_text().chars().any(crate::inkfollow::visible)
}

/// The page of the last line of paragraph [para], if it is laid out.
fn page_of(frame: &FlowFrame, para: usize) -> Option<usize> {
    frame.pages.iter().rposition(|p| p.lines.iter().any(|l| l.para_index == para))
}

/// [after] is [before] with one Enter typed, the caret now at the start of paragraph [caret]
/// (the paragraph split is [caret] - 1). Removes from [after] the blank paragraphs that make room
/// for the new line on its page, and returns how many it removed.
pub fn eat_blanks(before: &TextFlow, after: &mut TextFlow, caret: usize, lay: &dyn Fn(&TextFlow) -> FlowFrame) -> usize {
    eat_blanks_guarded(before, after, caret, lay, &|_| 0)
}

/// [eat_blanks], but [harm] tells how many drawings a flow harms (the stroke-text overlap handler,
/// md/stroke-text-overlap.md): a blank line is eaten only if that harms no more drawings than the
/// plain Enter does; one that harms none is preferred, the lowest first. With none such left,
/// the text overflows.
pub fn eat_blanks_guarded(before: &TextFlow, after: &mut TextFlow, caret: usize, lay: &dyn Fn(&TextFlow) -> FlowFrame, harm: &dyn Fn(&TextFlow) -> usize) -> usize {
    if caret == 0 || after.paragraphs.len() != before.paragraphs.len() + 1 {
        return 0;
    }
    let split = caret - 1;
    let old = lay(before);
    let Some(page) = page_of(&old, split) else { return 0 };
    // The old paragraphs below the caret whose lines all lie on this page.
    let on_page: Vec<usize> = (split + 1..before.paragraphs.len())
        .filter(|&a| old.pages.iter().enumerate().all(|(i, p)| i == page || !p.lines.iter().any(|l| l.para_index == a)) && page_of(&old, a) == Some(page))
        .collect();
    let Some(&last) = on_page.last() else { return 0 };
    let mut candidates: Vec<usize> = on_page.iter().copied().filter(|&a| blank(&before.paragraphs[a])).collect();
    let mut eaten: Vec<usize> = Vec::new(); // old indices
    // Where old paragraph [a] is in [after] now.
    let index = |a: usize, eaten: &[usize]| a + 1 - eaten.iter().filter(|&&e| e < a).count();
    let fits = |after: &TextFlow, eaten: &[usize]| {
        let keep = (split + 1..=last).rev().find(|a| !eaten.contains(a) && on_page.contains(a));
        match keep {
            Some(a) => page_of(&lay(after), index(a, eaten)) == Some(page),
            None => true,
        }
    };
    let mut baseline: Option<usize> = None;
    while !fits(after, &eaten) {
        let base = *baseline.get_or_insert_with(|| harm(after));
        // The candidates, lowest first, with the harm eating each does.
        let mut best: Option<(usize, usize)> = None; // (position in candidates, harm)
        for k in (0..candidates.len()).rev() {
            let mut trial = after.clone();
            trial.paragraphs.remove(index(candidates[k], &eaten));
            let h = harm(&trial);
            if best.is_none_or(|(_, b)| h < b) {
                best = Some((k, h));
            }
            if h == 0 {
                break;
            }
        }
        let Some((k, _)) = best.filter(|&(_, h)| h <= base) else { break };
        let a = candidates.remove(k);
        after.paragraphs.remove(index(a, &eaten));
        eaten.push(a);
    }
    eaten.len()
}
