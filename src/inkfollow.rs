// SPDX-License-Identifier: GPL-3.0-or-later
//! The stroke-text overlap handler (INTENTIONS 122, 162; the spec is md/stroke-text-overlap.md):
//! handwritten ink follows the typed text when an edit in OneCoat moves it, as whole drawings
//! that keep their distance from the text.
//!
//! The note does not say which strokes belong together or to which text, so this guesses,
//! cautiously. Ink chained by nearness is one *drawing*, moved whole or not at all. A drawing
//! follows the lines it covers (empty ones too) when they all moved alike and it stays on its
//! page. A drawing that was clear of the words stays clear: if the text comes closer than the
//! clearance, it goes a little up, down or sideways. Ink on PDF pages or touching a picture never
//! moves. The moved ink is saved like any edit, so the phone shows it where OneCoat put it.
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

/// A page: its size in content px; [fixed]: it shows a PDF page, so its ink never moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    pub width: f64,
    pub height: f64,
    pub fixed: bool,
}

/// The ink of a note and what holds it in place: its strokes and shapes ([marks]), its pictures,
/// its pages (a page with no sheet has no edges and isn't fixed) and the clearance, the space in
/// content px a drawing keeps from the words (negative: into the drawing).
#[derive(Debug, Clone, Copy)]
pub struct Ink<'a> {
    pub marks: &'a [Mark],
    pub pictures: &'a [Mark],
    pub sheets: &'a [Sheet],
    pub clearance: f64,
}

/// How a drawing lies to the text before an edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// Its box touches words: a circle round a word, an underline, a drawing over text.
    OnText,
    /// Not on the words, but closer to them than the clearance.
    Near,
    /// Its keep-out zone touches no words.
    Clear,
}

/// Ink chained by nearness on [page]: the item indices of its [members], its box, its keep-out
/// zone (the box grown by the clearance), how it lies to the text, and whether it is [fixed] (on a
/// PDF page or touching a picture).
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub page: usize,
    pub members: Vec<usize>,
    pub rect: [f64; 4],
    pub zone: [f64; 4],
    pub relation: Relation,
    pub fixed: bool,
    /// All its members are text marks (on one line): it follows the characters under it.
    pub mark: bool,
}

/// A move of item [index] on [page] by (dx, dy) content px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub page: usize,
    pub index: usize,
    pub dx: f64,
    pub dy: f64,
}

/// What an edit does to the ink: the [moves], and how many drawings are [harmed] (brought closer
/// to the text than they were allowed: a clear one into its zone, a near one onto the words).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub moves: Vec<Move>,
    pub harmed: usize,
    /// Text marks whose characters were all deleted (page, item), removed with them.
    pub removed: Vec<(usize, usize)>,
    /// What the next edit needs to know (kept in memory only, never in the note).
    pub memory: Memory,
}

/// What the handler remembers between edits of an open note (INTENTIONS 174); nothing of it is
/// saved. Keyed by item (page, index).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Memory {
    /// Ink that had text on or in it while the note was open: the text may leave it and come
    /// back without pushing it away.
    pub homes: std::collections::BTreeSet<(usize, usize)>,
    /// How far the text pushed each item away from where it was drawn; it goes back when it can.
    pub pushed: std::collections::BTreeMap<(usize, usize), (f64, f64)>,
    /// Where the remembered items were after the last edit: an item found anywhere else (moved
    /// by hand, erased, undone) is forgotten.
    pub rects: std::collections::BTreeMap<(usize, usize), [f64; 4]>,
}

impl Memory {
    /// What still holds for [marks]: the items that are where this memory left them.
    pub fn still(&self, marks: &[Mark]) -> Memory {
        let same = |k: &(usize, usize)| {
            let at = self.rects.get(k);
            marks.iter().any(|m| (m.page, m.index) == *k && at.is_some_and(|r| r.iter().zip(m.rect).all(|(a, b)| (a - b).abs() < 0.01)))
        };
        Memory {
            homes: self.homes.iter().copied().filter(|k| same(k)).collect(),
            pushed: self.pushed.iter().filter(|(k, _)| same(k)).map(|(k, v)| (*k, *v)).collect(),
            rects: self.rects.iter().filter(|(k, _)| same(k)).map(|(k, v)| (*k, *v)).collect(),
        }
    }
}

/// A visible character of the laid-out flow: its index [at] in the flow text (paragraphs joined
/// by a line break), its page and its box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub at: usize,
    pub page: usize,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// One edit of the flow text, as typing makes it: the first [prefix] and the last [suffix]
/// characters stayed, the middle of [old_len] became the middle of [new_len].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub prefix: usize,
    pub suffix: usize,
    pub old_len: usize,
    pub new_len: usize,
}

impl Change {
    pub fn of(old: &[char], new: &[char]) -> Change {
        let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let room = old.len().min(new.len()) - prefix;
        let suffix = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
        Change { prefix, suffix, old_len: old.len(), new_len: new.len() }
    }

    /// Where old character [i] is now, or None when the edit deleted it.
    pub fn map(&self, i: usize) -> Option<usize> {
        if i < self.prefix {
            Some(i)
        } else if i >= self.old_len - self.suffix && i < self.old_len {
            Some(i + self.new_len - self.old_len)
        } else {
            None
        }
    }

    /// The edit only deleted (nothing was typed in place of what went).
    pub fn deletes_only(&self) -> bool {
        self.new_len == self.prefix + self.suffix && self.old_len > self.new_len
    }
}

/// The text of an edit for the parenting: the characters before and after, and the change.
#[derive(Debug, Clone, Copy)]
pub struct Chars<'a> {
    pub old: &'a [Glyph],
    pub new: &'a [Glyph],
    pub change: Change,
}

/// A text mark is ink not taller than this many lines (with its middle on a line, over its words).
const MAX_LINES: f64 = 1.8;
/// ... and with this much of its width over the line's words (widened by half a line each side).
const ON_LINE: f64 = 0.6;
/// Two pieces of ink are near when their boxes grown by this overlap (half a line, 2.5 mm).
pub const JOIN: f64 = 15.0;
/// A line is covered by a drawing that overlaps this much of its height (or holds its middle).
const COVER: f64 = 0.4;
/// How far a drawing may go sideways to keep its distance: 5 mm, in steps of 1 mm.
pub const SIDEWAYS: f64 = 30.0;
const STEP: f64 = 150.0 / 25.4;

fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// [r] grown by [by] on every side; shrinking stops at its middle.
fn grown(r: [f64; 4], by: f64) -> [f64; 4] {
    let (w, h) = ((r[2] + 2.0 * by).max(0.0), (r[3] + 2.0 * by).max(0.0));
    let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    [cx - w / 2.0, cy - h / 2.0, w, h]
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let (x0, y0) = (a[0].min(b[0]), a[1].min(b[1]));
    let (x1, y1) = ((a[0] + a[2]).max(b[0] + b[2]), (a[1] + a[3]).max(b[1] + b[3]));
    [x0, y0, x1 - x0, y1 - y0]
}

fn shifted(r: [f64; 4], dx: f64, dy: f64) -> [f64; 4] {
    [r[0] + dx, r[1] + dy, r[2], r[3]]
}

/// The words of a line as a box; None for a line with no visible character.
fn words(l: &Line) -> Option<[f64; 4]> {
    (l.right > l.left && l.bottom > l.top).then_some([l.left, l.top, l.right - l.left, l.bottom - l.top])
}

fn on_words(r: [f64; 4], lines: &[&Line]) -> bool {
    lines.iter().filter_map(|l| words(l)).any(|w| overlaps(r, w))
}

/// The line (index into [lines]) that ink with box [r] marks, if it is a text mark: not taller
/// than [MAX_LINES] lines, its middle on a line with words, most of its width over them.
fn marked_line(r: [f64; 4], lines: &[&Line]) -> Option<usize> {
    let [x, y, w, h] = r;
    lines.iter().position(|l| {
        let lh = l.bottom - l.top;
        let mid = y + h / 2.0;
        let (a, b) = (l.left - lh / 2.0, l.right + lh / 2.0);
        let over = (x + w).min(b) - x.max(a);
        lh > 0.0 && l.right > l.left && h <= lh * MAX_LINES && mid >= l.top && mid < l.bottom && over >= ON_LINE * w.max(1.0)
    })
}

/// The lines of [lines] a drawing with box [r] covers: overlapping [COVER] of their height, or
/// holding its vertical middle. Empty lines count; where they are across does not.
fn covered<'a>(r: [f64; 4], lines: &[&'a Line]) -> Vec<&'a Line> {
    let mid = r[1] + r[3] / 2.0;
    lines
        .iter()
        .filter(|l| {
            let lh = l.bottom - l.top;
            let over = (r[1] + r[3]).min(l.bottom) - r[1].max(l.top);
            lh > 0.0 && (over >= COVER * lh || (mid >= l.top && mid < l.bottom))
        })
        .copied()
        .collect()
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// The drawings of [ink], with [lines] (the text before an edit) telling how they lie to the text
/// (md/stroke-text-overlap.md, "What a drawing is"). Page after page, each from the top.
pub fn drawings(lines: &[Line], ink: &Ink) -> Vec<Drawing> {
    let mut out = Vec::new();
    let mut pages: Vec<usize> = ink.marks.iter().map(|m| m.page).collect();
    pages.sort_unstable();
    pages.dedup();
    for page in pages {
        let on: Vec<&Line> = lines.iter().filter(|l| l.page == page).collect();
        let marks: Vec<&Mark> = ink.marks.iter().filter(|m| m.page == page).collect();
        let text_mark: Vec<Option<usize>> = marks.iter().map(|m| marked_line(m.rect, &on)).collect();
        let boxes: Vec<[f64; 4]> = marks.iter().map(|m| grown(m.rect, JOIN)).collect();
        // Sorted by their left edge, so only boxes reaching each other across are compared.
        let mut by_x: Vec<usize> = (0..marks.len()).collect();
        by_x.sort_by(|&a, &b| boxes[a][0].total_cmp(&boxes[b][0]));
        let mut parent: Vec<usize> = (0..marks.len()).collect();
        for (k, &a) in by_x.iter().enumerate() {
            let right = boxes[a][0] + boxes[a][2];
            for &b in &by_x[k + 1..] {
                if boxes[b][0] >= right {
                    break;
                }
                // A mark on a line of text belongs to that line: it joins only marks on the same
                // line, never other ink, so it follows its words (INTENTIONS 173).
                let apart = text_mark[a] != text_mark[b];
                if !apart && overlaps(boxes[a], boxes[b]) {
                    let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
                    parent[ra.max(rb)] = ra.min(rb);
                }
            }
        }
        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
        for i in 0..marks.len() {
            let root = find(&mut parent, i);
            groups.entry(root).or_default().push(i);
        }
        let sheet = ink.sheets.get(page);
        let mut here: Vec<Drawing> = groups
            .into_values()
            .map(|g| {
                let rect = g.iter().map(|&i| marks[i].rect).reduce(union).unwrap_or_default();
                let zone = grown(rect, ink.clearance);
                let relation = if on_words(rect, &on) {
                    Relation::OnText
                } else if on_words(zone, &on) {
                    Relation::Near
                } else {
                    Relation::Clear
                };
                let fixed = sheet.is_some_and(|s| s.fixed) || ink.pictures.iter().any(|p| p.page == page && overlaps(p.rect, rect));
                let mut members: Vec<usize> = g.iter().map(|&i| marks[i].index).collect();
                members.sort_unstable();
                let mark = g.iter().all(|&i| text_mark[i].is_some());
                Drawing { page, members, rect, zone, relation, fixed, mark }
            })
            .collect();
        here.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]).then(a.rect[0].total_cmp(&b.rect[0])));
        out.extend(here);
    }
    out
}

/// Whether drawing [d], moved by (dx, dy), keeps its distance from the words of [after] (the
/// lines of its page after the edit).
fn keeps_distance(d: &Drawing, dx: f64, dy: f64, after: &[&Line]) -> bool {
    match d.relation {
        Relation::Clear => !on_words(shifted(d.zone, dx, dy), after),
        Relation::Near => !on_words(shifted(d.rect, dx, dy), after),
        Relation::OnText => true,
    }
}

/// Whether going from [from] to [to] passes over words of [lines] that [from] did not touch.
fn jumps_text(from: [f64; 4], to: [f64; 4], lines: &[&Line]) -> bool {
    let swept = union(from, to);
    lines.iter().filter_map(|l| words(l)).any(|w| overlaps(swept, w) && !overlaps(from, w) && !overlaps(to, w))
}

fn on_sheet(r: [f64; 4], sheet: Option<&Sheet>) -> bool {
    sheet.is_none_or(|s| r[0] >= -0.01 && r[1] >= -0.01 && r[0] + r[2] <= s.width + 0.01 && r[1] + r[3] <= s.height + 0.01)
}

/// What an edit that took the lines from [old] to [new] does to the ink ([pairs]: for each old
/// paragraph, the new one it became): each drawing follows the lines it covers when they all
/// moved alike on its page, stays on its page, and keeps its distance from the text, going a
/// little up, down or sideways if it must (md/stroke-text-overlap.md, "How a drawing moves").
pub fn plan(old: &[Line], new: &[Line], pairs: &[Option<usize>], ink: &Ink) -> Plan {
    plan_with(old, new, pairs, ink, None, &Memory::default())
}

/// The characters a text-mark drawing [d] lies on, in text order.
fn anchors<'a>(d: &Drawing, glyphs: &'a [Glyph]) -> Vec<&'a Glyph> {
    let mid = d.rect[1] + d.rect[3] / 2.0;
    let mut on: Vec<&Glyph> = glyphs
        .iter()
        .filter(|g| g.page == d.page && mid >= g.top && mid < g.bottom && g.right > d.rect[0] - 2.0 && g.left < d.rect[0] + d.rect[2] + 2.0)
        .collect();
    on.sort_by_key(|g| g.at);
    on
}

/// Where a text-mark drawing goes: with the first of its characters the edit kept (Some move),
/// or away with them when the edit only deleted them all (None). It stays when that character
/// went to another page or would take it off its page (md/text-parents-ink.md).
fn follow_chars(d: &Drawing, anchor: &[&Glyph], chars: &Chars, sheet: Option<&Sheet>) -> Option<(f64, f64)> {
    let kept = anchor.iter().find_map(|g| {
        let to = chars.change.map(g.at)?;
        chars.new.iter().find(|n| n.at == to).map(|n| (*g, n))
    });
    match kept {
        Some((g, n)) if n.page == g.page => {
            let (dx, dy) = (n.left - g.left, n.top - g.top);
            Some(if on_sheet(shifted(d.rect, dx, dy), sheet) { (dx, dy) } else { (0.0, 0.0) })
        }
        Some(_) => Some((0.0, 0.0)),
        None if chars.change.deletes_only() => None,
        None => Some((0.0, 0.0)),
    }
}

/// [plan], knowing the characters of the edit (text marks then follow their characters) and
/// what earlier edits left in [memory] (INTENTIONS 174, md/text-parents-ink.md).
pub fn plan_with(old: &[Line], new: &[Line], pairs: &[Option<usize>], ink: &Ink, chars: Option<Chars>, memory: &Memory) -> Plan {
    let memory = &memory.still(ink.marks);
    let all = drawings(old, ink);
    let key = |d: &Drawing, i: usize| (d.page, i);
    let home = |d: &Drawing| d.relation == Relation::OnText || d.members.iter().any(|&i| memory.homes.contains(&key(d, i)));
    let push_of = |d: &Drawing| d.members.iter().find_map(|&i| memory.pushed.get(&key(d, i)).copied()).unwrap_or((0.0, 0.0));
    let mut removed = Vec::new();
    // Text marks with their characters known: parented by them, not by lines.
    let mut parented = vec![false; all.len()];
    let mut at: Vec<(f64, f64)> = vec![(0.0, 0.0); all.len()];
    if let Some(c) = &chars {
        for (k, d) in all.iter().enumerate().filter(|(_, d)| d.mark && !d.fixed) {
            let anchor = anchors(d, c.old);
            if anchor.is_empty() {
                continue;
            }
            parented[k] = true;
            match follow_chars(d, &anchor, c, ink.sheets.get(d.page)) {
                Some(m) => at[k] = m,
                None => removed.extend(d.members.iter().map(|&i| (d.page, i))),
            }
        }
    }
    // Step 2 and 3: follow the covered lines, on the page.
    for (k, d) in all.iter().enumerate() {
        if d.fixed || parented[k] {
            continue;
        }
        let on: Vec<&Line> = old.iter().filter(|l| l.page == d.page).collect();
        let mut dy: Option<f64> = None;
        let mut alike = true;
        for l in covered(d.rect, &on) {
            let to = pairs.get(l.para).copied().flatten().and_then(|p| new.iter().find(|n| n.para == p && n.nth == l.nth));
            let Some(to) = to.filter(|t| t.page == l.page) else {
                alike = false;
                break;
            };
            let this = to.top - l.top;
            match dy {
                Some(d) if (d - this).abs() > 0.5 => {
                    alike = false;
                    break;
                }
                _ => dy = Some(this),
            }
        }
        let dy = if alike { dy.unwrap_or(0.0) } else { 0.0 };
        if on_sheet(shifted(d.rect, 0.0, dy), ink.sheets.get(d.page)) {
            at[k] = (0.0, dy);
        }
    }
    let follow = at.clone();
    // Step 4: keep the distance, and go back towards where the text pushed it from.
    let mut harmed = 0;
    for k in 0..all.len() {
        let d = &all[k];
        if parented[k] || removed.contains(&(d.page, d.members[0])) {
            continue;
        }
        let after: Vec<&Line> = new.iter().filter(|l| l.page == d.page).collect();
        let (dx0, dy0) = at[k];
        let others: Vec<[f64; 4]> = (0..all.len())
            .filter(|&j| j != k && all[j].page == d.page && !removed.contains(&(all[j].page, all[j].members[0])))
            .map(|j| shifted(all[j].rect, at[j].0, at[j].1))
            .collect();
        let fits = |dx: f64, dy: f64| {
            let r = shifted(d.rect, dx, dy);
            keeps_distance(d, dx, dy, &after) && on_sheet(r, ink.sheets.get(d.page)) && !others.iter().any(|o| overlaps(*o, r)) && !jumps_text(shifted(d.rect, dx0, dy0), r, &after)
        };
        let (px, py) = push_of(d);
        if !d.fixed && (px.abs() > 0.01 || py.abs() > 0.01) {
            if let Some(f) = [1.0, 0.75, 0.5, 0.25].into_iter().find(|f| fits(dx0 - f * px, dy0 - f * py)) {
                at[k] = (dx0 - f * px, dy0 - f * py);
                continue;
            }
        }
        // Ink the text was on or in may have it back: it is not pushed away.
        if home(d) || keeps_distance(d, dx0, dy0, &after) {
            continue;
        }
        if d.fixed {
            harmed += 1;
            continue;
        }
        let mut dys = vec![dy0, 0.0];
        let before: Vec<&Line> = old.iter().filter(|l| l.page == d.page).collect();
        dys.extend(covered(d.rect, &before).iter().filter_map(|l| {
            let p = pairs.get(l.para).copied().flatten()?;
            let to = new.iter().find(|n| n.para == p && n.nth == l.nth && n.page == l.page)?;
            Some(to.top - l.top)
        }));
        let need = if d.relation == Relation::Clear { d.zone } else { d.rect };
        let moved = shifted(need, 0.0, dy0);
        // Away from the words that came too close, on the side of them it is on: a drawing
        // never jumps over a line of text.
        for w in after.iter().filter_map(|l| words(l)).filter(|w| overlaps(moved, *w)) {
            if moved[1] + moved[3] / 2.0 >= w[1] + w[3] / 2.0 {
                dys.push(w[1] + w[3] - need[1]);
            } else {
                dys.push(w[1] - (need[1] + need[3]));
            }
        }
        let steps = (SIDEWAYS / STEP).floor() as i32;
        let mut tries: Vec<(f64, f64, f64)> = Vec::new();
        for &dy in &dys {
            for s in -steps..=steps {
                let dx = s as f64 * STEP;
                tries.push((2.0 * dx.abs() + (dy - dy0).abs(), dx, dy));
            }
        }
        tries.sort_by(|a, b| a.0.total_cmp(&b.0));
        match tries.into_iter().find(|&(_, dx, dy)| fits(dx, dy)) {
            Some((_, dx, dy)) => at[k] = (dx, dy),
            None => harmed += 1,
        }
    }
    let mut moves = Vec::new();
    let mut next = Memory::default();
    for (k, (d, (dx, dy))) in all.iter().zip(at.iter().copied()).enumerate() {
        if removed.contains(&(d.page, d.members[0])) {
            continue;
        }
        if dx.abs() > 0.01 || dy.abs() > 0.01 {
            moves.extend(d.members.iter().map(|&index| Move { page: d.page, index, dx, dy }));
        }
        if parented[k] {
            continue;
        }
        if home(d) {
            next.homes.extend(d.members.iter().map(|&i| key(d, i)));
        }
        let (px, py) = push_of(d);
        let push = (px + dx - follow[k].0, py + dy - follow[k].1);
        if push.0.abs() > 0.01 || push.1.abs() > 0.01 {
            next.pushed.extend(d.members.iter().map(|&i| (key(d, i), push)));
        }
    }
    for m in ink.marks {
        let k = (m.page, m.index);
        if next.homes.contains(&k) || next.pushed.contains_key(&k) {
            let mv = moves.iter().find(|v| (v.page, v.index) == k).map_or((0.0, 0.0), |v| (v.dx, v.dy));
            next.rects.insert(k, shifted(m.rect, mv.0, mv.1));
        }
    }
    Plan { moves, harmed, removed, memory: next }
}

/// The plan for an edit from [old] to [new] (flow and its layout), with nothing remembered.
pub fn plan_flows(ink: &Ink, old: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame), new: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame)) -> Plan {
    plan_edit(ink, old, new, &Memory::default())
}

/// The plan for an edit from [old] to [new] (flow and its layout), with what earlier edits left
/// in [memory]; the plan's memory is for the next edit.
pub fn plan_edit(ink: &Ink, old: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame), new: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame), memory: &Memory) -> Plan {
    let texts = |f: &crate::flow::TextFlow| f.paragraphs.iter().map(crate::flow::Paragraph::plain_text).collect::<Vec<_>>();
    let pairs = pair_paragraphs(&texts(old.0), &texts(new.0));
    let (go, gn) = (glyphs_of(old.0, old.1), glyphs_of(new.0, new.1));
    let (co, cn): (Vec<char>, Vec<char>) = (old.0.plain_text().chars().collect(), new.0.plain_text().chars().collect());
    let chars = Chars { old: &go, new: &gn, change: Change::of(&co, &cn) };
    plan_with(&lines_of(old.1), &lines_of(new.1), &pairs, ink, Some(chars), memory)
}

/// The visible characters of [flow] as laid out in [frame], in text order.
pub fn glyphs_of(flow: &crate::flow::TextFlow, frame: &crate::flowlayout::FlowFrame) -> Vec<Glyph> {
    let mut start = Vec::with_capacity(flow.paragraphs.len());
    let mut n = 0;
    for p in &flow.paragraphs {
        start.push(n);
        n += p.plain_text().chars().count() + 1;
    }
    let mut out = Vec::new();
    for (page, p) in frame.pages.iter().enumerate() {
        for l in &p.lines {
            let Some(&base) = start.get(l.para_index) else { continue };
            for seg in &l.segs {
                for (k, c) in seg.text.chars().enumerate() {
                    if !visible(c) {
                        continue;
                    }
                    let Some(i) = (seg.start + k).checked_sub(l.start_char) else { continue };
                    let (Some(&a), Some(&b)) = (l.xs.get(i), l.xs.get(i + 1)) else { continue };
                    out.push(Glyph { at: base + seg.start + k, page, left: a.min(b), right: a.max(b), top: l.top, bottom: l.bottom });
                }
            }
        }
    }
    out.sort_by_key(|g| g.at);
    out
}

/// How many drawings an edit from [old] to [new] harms (for Enter eating blank lines).
pub fn harm(ink: &Ink, old: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame), new: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame)) -> usize {
    plan_flows(ink, old, new).harmed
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

/// The ink of [doc]: its strokes and shapes (the ink that moves) and its pictures (which hold
/// ink in place).
pub fn ink_of(doc: &crate::doc::Doc) -> (Vec<Mark>, Vec<Mark>) {
    let (mut marks, mut pictures) = (Vec::new(), Vec::new());
    for page in 0..doc.page_count() {
        for (index, it) in doc.items(page).iter().enumerate() {
            let to = match crate::doc::kind(it) {
                "stroke" | "shape" => &mut marks,
                "image" => &mut pictures,
                _ => continue,
            };
            if let Some(rect) = crate::doc::bbox(it) {
                to.push(Mark { page, index, rect });
            }
        }
    }
    (marks, pictures)
}

/// The pages of [note] as sheets.
pub fn sheets_of(note: &crate::note::Note) -> Vec<Sheet> {
    note.pages.iter().map(|p| Sheet { width: p.width, height: p.height, fixed: p.pdf_page.is_some() }).collect()
}

/// Content px per mm (150 per inch).
pub const PX_PER_MM: f64 = 150.0 / 25.4;

/// The edits that move the ink of [doc] with the text, from [old] to [new] (flow and layout),
/// keeping [clearance] content px between drawings and words, and removing the text marks whose
/// characters went; with what the next edit should remember (INTENTIONS 174).
pub fn ops(doc: &crate::doc::Doc, sheets: &[Sheet], clearance: f64, old: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame), new: (&crate::flow::TextFlow, &crate::flowlayout::FlowFrame), memory: &Memory) -> (Vec<crate::ops::Op>, Memory) {
    let (marks, pictures) = ink_of(doc);
    if marks.is_empty() {
        return (Vec::new(), Memory::default());
    }
    let ink = Ink { marks: &marks, pictures: &pictures, sheets, clearance };
    let plan = plan_edit(&ink, old, new, memory);
    let mut out: Vec<crate::ops::Op> = plan
        .moves
        .iter()
        .filter_map(|m| {
            let it = doc.items(m.page).get(m.index)?.clone();
            let moved = crate::doc::translated(&it, m.dx, m.dy);
            Some(crate::ops::Op::Replace { page: m.page, at: m.index, old: it, new: moved })
        })
        .collect();
    // Last, from the back of each page, so the indices before them still hold.
    let mut gone = plan.removed.clone();
    gone.sort_unstable_by(|a, b| b.cmp(a));
    out.extend(gone.into_iter().filter_map(|(page, at)| Some(crate::ops::Op::Remove { page, at, item: doc.items(page).get(at)?.clone() })));
    (out, plan.memory)
}

/// A text-mark drawing and the character it follows.
pub type Parented = (Drawing, Glyph);

/// The parents of the text marks of [ink] as the text lies now ([lines], [glyphs]): each mark
/// drawing's members, its box, and the character it follows (for the "Show parents" view).
pub fn parents(lines: &[Line], glyphs: &[Glyph], ink: &Ink) -> Vec<Parented> {
    drawings(lines, ink)
        .into_iter()
        .filter(|d| d.mark && !d.fixed)
        .filter_map(|d| {
            let g = *anchors(&d, glyphs).first()?;
            Some((d, *g))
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
