//! Editing the flow, as the phone's `FlowEditor.kt` does: insert, delete and replace text
//! ('\n' splits paragraphs), restyle characters and paragraphs, tick checkboxes. Runs stay
//! normalized after every edit (no empty runs, neighbours of equal style merged, no hand-set
//! size in a heading). Offsets count characters. Undo is the caller's: it keeps the flow as it
//! was before an edit.

use crate::flow::{CharStyle, ListKind, Paragraph, Run, TextFlow, MAX_HEADING, MAX_INDENT};

/// A place in the flow: before character [offset] of paragraph [para].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct FlowPos {
    pub para: usize,
    pub offset: usize,
}

impl FlowPos {
    pub fn new(para: usize, offset: usize) -> FlowPos {
        FlowPos { para, offset }
    }
}

/// [a] and [b] in order.
pub fn ordered(a: FlowPos, b: FlowPos) -> (FlowPos, FlowPos) {
    if a <= b { (a, b) } else { (b, a) }
}

/// [pos] moved inside the flow.
pub fn clamp(flow: &TextFlow, pos: FlowPos) -> FlowPos {
    if flow.paragraphs.is_empty() {
        return FlowPos::default();
    }
    let para = pos.para.min(flow.paragraphs.len() - 1);
    FlowPos { para, offset: pos.offset.min(flow.paragraphs[para].len()) }
}

/// The end of the flow.
pub fn end_pos(flow: &TextFlow) -> FlowPos {
    flow.paragraphs.last().map_or(FlowPos::default(), |p| FlowPos::new(flow.paragraphs.len() - 1, p.len()))
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// The byte index of char [k] in [s].
fn byte_at(s: &str, k: usize) -> usize {
    s.char_indices().nth(k).map_or(s.len(), |(b, _)| b)
}

fn runs_of(text: &str, style: &CharStyle) -> Vec<Run> {
    if text.is_empty() { vec![] } else { vec![Run { text: text.into(), style: style.clone() }] }
}

fn style_of_char_at(para: &Paragraph, index: usize) -> Option<CharStyle> {
    let mut seen = 0;
    for run in &para.runs {
        let end = seen + chars(&run.text);
        if index < end {
            return Some(run.style.clone());
        }
        seen = end;
    }
    para.runs.last().map(|r| r.style.clone())
}

/// The style new text takes at [offset]: the character before it, except that a formula carries
/// over only from strictly inside it and a link only grows from inside it; an empty heading types
/// as a heading's own text.
fn style_for_insert(para: &Paragraph, offset: usize) -> CharStyle {
    let mut base = style_of_char_at(para, offset.saturating_sub(1)).unwrap_or_else(|| if para.heading_level > 0 { crate::flow::heading_style() } else { CharStyle::default() });
    if base.link.is_some() {
        let inside = offset > 0 && offset < para.len() && style_of_char_at(para, offset).and_then(|s| s.link) == base.link;
        if !inside {
            base.link = None;
        }
    }
    if !base.math {
        return base;
    }
    let mut seen = 0;
    for run in &para.runs {
        let end = seen + chars(&run.text);
        if run.style.math && offset > seen && offset < end {
            return base;
        }
        seen = end;
    }
    base.math = false;
    base
}

/// Merge neighbouring runs of equal style and drop empty ones. Text sized by hand in a heading
/// makes it body text, the rest keeping the size it showed.
pub fn normalize(flow_size_pt: f64, para: &mut Paragraph) {
    para.runs.retain(|r| !r.text.is_empty());
    if para.heading_level > 0 && para.runs.iter().any(|r| r.style.size_pt.is_some()) {
        let size = crate::flow::heading_size_pt(para.heading_level, flow_size_pt);
        for r in &mut para.runs {
            if r.style.size_pt.is_none() {
                r.style.size_pt = Some(size);
            }
        }
        para.heading_level = 0;
    }
    let mut i = 0;
    while i + 1 < para.runs.len() {
        if para.runs[i].style == para.runs[i + 1].style {
            let b = para.runs.remove(i + 1);
            para.runs[i].text.push_str(&b.text);
        } else {
            i += 1;
        }
    }
}

fn delete_within(size: f64, para: &mut Paragraph, from: usize, to: usize) {
    if to <= from {
        return;
    }
    let mut seen = 0;
    for run in &mut para.runs {
        let n = chars(&run.text);
        let (start, end) = (seen, seen + n);
        seen = end;
        let (a, b) = (from.max(start), to.min(end));
        if b > a {
            let (ba, bb) = (byte_at(&run.text, a - start), byte_at(&run.text, b - start));
            run.text.replace_range(ba..bb, "");
        }
    }
    normalize(size, para);
}

fn insert_within(size: f64, para: &mut Paragraph, offset: usize, text: &str, style: &CharStyle) {
    if text.is_empty() {
        return;
    }
    let mut seen = 0;
    for i in 0..para.runs.len() {
        let n = chars(&para.runs[i].text);
        let end = seen + n;
        if offset <= end {
            let local = offset - seen;
            let run = &mut para.runs[i];
            if run.style == *style {
                let b = byte_at(&run.text, local);
                run.text.insert_str(b, text);
            } else if local == 0 {
                para.runs.insert(i, Run { text: text.into(), style: style.clone() });
            } else if local == n {
                para.runs.insert(i + 1, Run { text: text.into(), style: style.clone() });
            } else {
                let b = byte_at(&run.text, local);
                let tail = run.text.split_off(b);
                let tail_style = run.style.clone();
                para.runs.insert(i + 1, Run { text: text.into(), style: style.clone() });
                para.runs.insert(i + 2, Run { text: tail, style: tail_style });
            }
            normalize(size, para);
            return;
        }
        seen = end;
    }
    para.runs.push(Run { text: text.into(), style: style.clone() });
    normalize(size, para);
}

/// Copies of [para]'s runs before (or from) [offset].
fn runs_split(para: &Paragraph, offset: usize, before: bool) -> Vec<Run> {
    let mut out = vec![];
    let mut seen = 0;
    for run in &para.runs {
        let n = chars(&run.text);
        let end = seen + n;
        if before {
            if end <= offset {
                out.push(run.clone());
            } else if seen < offset {
                out.push(Run { text: run.text[..byte_at(&run.text, offset - seen)].into(), style: run.style.clone() });
            }
        } else if seen >= offset {
            out.push(run.clone());
        } else if end > offset {
            out.push(Run { text: run.text[byte_at(&run.text, offset - seen)..].into(), style: run.style.clone() });
        }
        seen = end;
    }
    out
}

/// Replace what lies between [a] and [b] with [text] ('\n' starts a new paragraph); new text takes
/// [style], else the style a caret at the start would type with. New paragraphs carry on the first
/// one's properties, with a checkbox unticked, and a heading only into the remainder it was split
/// into. Returns the caret after the new text.
pub fn replace_range(flow: &mut TextFlow, a: FlowPos, b: FlowPos, text: &str, style: Option<&CharStyle>) -> FlowPos {
    splice(flow, a, b, text, style, false)
}

/// Delete between [a] and [b], the joined paragraph keeping the *end* paragraph's properties: a
/// forward delete at the end of a line pulls the next line, list item or checkbox up as it is.
pub fn delete_adopting_end(flow: &mut TextFlow, a: FlowPos, b: FlowPos) -> FlowPos {
    splice(flow, a, b, "", None, true)
}

fn splice(flow: &mut TextFlow, a: FlowPos, b: FlowPos, text: &str, style: Option<&CharStyle>, adopt_end: bool) -> FlowPos {
    let size = flow.default_size_pt;
    if flow.paragraphs.is_empty() {
        if text.is_empty() {
            return FlowPos::default();
        }
        let lines: Vec<&str> = text.split('\n').collect();
        let st = style.cloned().unwrap_or_default();
        flow.paragraphs = lines.iter().map(|l| Paragraph { runs: runs_of(l, &st), ..Paragraph::default() }).collect();
        return FlowPos::new(lines.len() - 1, chars(lines[lines.len() - 1]));
    }
    let (start, end) = ordered(clamp(flow, a), clamp(flow, b));
    if start == end && text.is_empty() {
        return start;
    }
    if start.para == end.para && !text.contains('\n') {
        let para = &mut flow.paragraphs[start.para];
        let st = style.cloned().unwrap_or_else(|| style_for_insert(para, start.offset));
        delete_within(size, para, start.offset, end.offset);
        insert_within(size, para, start.offset, text, &st);
        if para.rule && !para.is_empty() {
            para.rule = false;
        }
        return FlowPos::new(start.para, start.offset + chars(text));
    }
    let first = &flow.paragraphs[start.para];
    let props = if adopt_end { flow.paragraphs[end.para].clone() } else { first.clone() };
    let st = style.cloned().unwrap_or_else(|| style_for_insert(first, start.offset));
    let head = runs_split(first, start.offset, true);
    let tail = runs_split(&flow.paragraphs[end.para], end.offset, false);
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len() - 1;
    let new: Vec<Paragraph> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let mut runs = vec![];
            if i == 0 {
                runs.extend(head.iter().cloned());
            }
            runs.extend(runs_of(line, &st));
            if i == last {
                runs.extend(tail.iter().cloned());
            }
            let empty = runs.is_empty();
            let mut p = Paragraph {
                runs,
                align: props.align,
                indent: props.indent,
                list: props.list,
                checked: i == 0 && props.checked,
                code_lang: props.code_lang.clone(),
                table: props.table,
                cell_start: i == 0 && props.cell_start,
                heading_level: if i == 0 || (i == last && !tail.is_empty()) { props.heading_level } else { 0 },
                rule: i == 0 && props.rule && empty,
                break_before: i == 0 && props.break_before,
                break_to_page: if i == 0 && props.break_before { props.break_to_page } else { None },
                list_start: if i == 0 { props.list_start } else { None },
                quote: props.quote,
            };
            normalize(size, &mut p);
            p
        })
        .collect();
    flow.paragraphs.splice(start.para..=end.para, new);
    let caret_off = if lines.len() == 1 { start.offset } else { 0 } + chars(lines[last]);
    FlowPos::new(start.para + last, caret_off)
}

pub fn insert_text(flow: &mut TextFlow, pos: FlowPos, text: &str, style: Option<&CharStyle>) -> FlowPos {
    replace_range(flow, pos, pos, text, style)
}

pub fn delete_range(flow: &mut TextFlow, a: FlowPos, b: FlowPos) -> FlowPos {
    replace_range(flow, a, b, "", None)
}

/// Make sure a run boundary is at [offset].
fn split_at(para: &mut Paragraph, offset: usize) {
    let mut seen = 0;
    for i in 0..para.runs.len() {
        let n = chars(&para.runs[i].text);
        if offset > seen && offset < seen + n {
            let run = &mut para.runs[i];
            let b = byte_at(&run.text, offset - seen);
            let tail = run.text.split_off(b);
            let st = run.style.clone();
            para.runs.insert(i + 1, Run { text: tail, style: st });
            return;
        }
        seen += n;
    }
}

/// The paragraphs between [a] and [b], each with the stretch of it they cover.
fn spans(flow: &TextFlow, a: FlowPos, b: FlowPos) -> Vec<(usize, usize, usize)> {
    let (s, e) = ordered(clamp(flow, a), clamp(flow, b));
    (s.para..=e.para).map(|p| (p, if p == s.para { s.offset } else { 0 }, if p == e.para { e.offset } else { flow.paragraphs[p].len() })).collect()
}

/// Restyle the characters between [a] and [b]; whether anything changed.
pub fn set_char_style(flow: &mut TextFlow, a: FlowPos, b: FlowPos, mutate: impl Fn(&CharStyle) -> CharStyle) -> bool {
    if a == b || flow.paragraphs.is_empty() {
        return false;
    }
    let size = flow.default_size_pt;
    let mut changed = false;
    for (pi, from, to) in spans(flow, a, b) {
        if to <= from {
            continue;
        }
        let para = &mut flow.paragraphs[pi];
        let before = para.clone();
        split_at(para, to);
        split_at(para, from);
        let mut seen = 0;
        for run in &mut para.runs {
            let end = seen + chars(&run.text);
            if seen >= from && end <= to {
                run.style = mutate(&run.style);
            }
            seen = end;
        }
        normalize(size, para);
        changed |= *para != before;
    }
    changed
}

/// Change the properties of the paragraphs between [a] and [b]; whether anything changed.
pub fn set_para_style(flow: &mut TextFlow, a: FlowPos, b: FlowPos, mutate: impl Fn(&mut Paragraph)) -> bool {
    if flow.paragraphs.is_empty() {
        return false;
    }
    let mut changed = false;
    for (pi, _, _) in spans(flow, a, b) {
        let para = &mut flow.paragraphs[pi];
        let before = para.clone();
        mutate(para);
        para.indent = para.indent.clamp(0, MAX_INDENT);
        para.heading_level = para.heading_level.clamp(0, MAX_HEADING);
        if para.list != ListKind::Ordered {
            para.list_start = None;
        }
        // A quote holds prose, headings and lists; code and rules step out of it.
        if para.code_lang.is_some() || para.rule {
            para.quote = None;
        }
        if para.table.is_some() {
            // Cells hold rich text only.
            para.list = ListKind::None;
            para.checked = false;
            para.code_lang = None;
            para.indent = 0;
            para.heading_level = 0;
            para.rule = false;
            para.break_before = false;
            para.quote = None;
        }
        changed |= *para != before;
    }
    changed
}

/// Tick or untick checkbox item [para]; whether it is one.
pub fn toggle_checked(flow: &mut TextFlow, para: usize) -> bool {
    match flow.paragraphs.get_mut(para) {
        Some(p) if p.list == ListKind::Check => {
            p.checked = !p.checked;
            true
        }
        _ => false,
    }
}

/// The style a caret at [pos] types with.
pub fn char_style_at(flow: &TextFlow, pos: FlowPos) -> CharStyle {
    match flow.paragraphs.get(pos.para) {
        Some(p) => style_for_insert(p, pos.offset.min(p.len())),
        None => CharStyle::default(),
    }
}

/// The style of the first character between [a] and [b] (what the format menu shows as set).
pub fn style_at_range_start(flow: &TextFlow, a: FlowPos, b: FlowPos) -> CharStyle {
    let (s, _) = ordered(a, b);
    match flow.paragraphs.get(s.para) {
        Some(p) if p.is_empty() => style_for_insert(p, 0),
        Some(p) => style_of_char_at(p, s.offset.min(p.len() - 1)).unwrap_or_default(),
        None => CharStyle::default(),
    }
}

/// The text between [a] and [b], paragraphs joined by '\n'.
pub fn text_between(flow: &TextFlow, a: FlowPos, b: FlowPos) -> String {
    let mut out = vec![];
    for (pi, from, to) in spans(flow, a, b) {
        out.push(flow.paragraphs[pi].plain_text().chars().skip(from).take(to.saturating_sub(from)).collect::<String>());
    }
    out.join("\n")
}

/// The caret one character to the left or right of [pos], across paragraph ends.
pub fn step(flow: &TextFlow, pos: FlowPos, right: bool) -> FlowPos {
    let pos = clamp(flow, pos);
    if right {
        if pos.offset < flow.paragraphs.get(pos.para).map_or(0, Paragraph::len) {
            FlowPos::new(pos.para, pos.offset + 1)
        } else if pos.para + 1 < flow.paragraphs.len() {
            FlowPos::new(pos.para + 1, 0)
        } else {
            pos
        }
    } else if pos.offset > 0 {
        FlowPos::new(pos.para, pos.offset - 1)
    } else if pos.para > 0 {
        FlowPos::new(pos.para - 1, flow.paragraphs[pos.para - 1].len())
    } else {
        pos
    }
}

/// The start or end of the word at [pos] (a word is letters, digits and '_').
pub fn word_edge(flow: &TextFlow, pos: FlowPos, right: bool) -> FlowPos {
    let pos = clamp(flow, pos);
    let Some(p) = flow.paragraphs.get(pos.para) else { return pos };
    let cs: Vec<char> = p.plain_text().chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut k = pos.offset;
    if right {
        if k == cs.len() {
            return step(flow, pos, true);
        }
        while k < cs.len() && !word(cs[k]) {
            k += 1;
        }
        while k < cs.len() && word(cs[k]) {
            k += 1;
        }
    } else {
        if k == 0 {
            return step(flow, pos, false);
        }
        while k > 0 && !word(cs[k - 1]) {
            k -= 1;
        }
        while k > 0 && word(cs[k - 1]) {
            k -= 1;
        }
    }
    FlowPos::new(pos.para, k)
}

/// Where a change from [old] to [new] ends in [new] (an undo or redo, or a change from another
/// device): the caret goes there. None when nothing changed.
pub fn changed_end(old: &TextFlow, new: &TextFlow) -> Option<FlowPos> {
    let a: Vec<Vec<char>> = old.paragraphs.iter().map(|p| p.plain_text().chars().collect()).collect();
    let b: Vec<Vec<char>> = new.paragraphs.iter().map(|p| p.plain_text().chars().collect()).collect();
    if a == b && old.paragraphs == new.paragraphs {
        return None;
    }
    // The text both end with, counted from the end in characters (a line break counts as one).
    let flat = |v: &[Vec<char>]| -> Vec<char> {
        let mut out = vec![];
        for (i, l) in v.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.extend(l);
        }
        out
    };
    let (fa, fb) = (flat(&a), flat(&b));
    let head = fa.iter().zip(&fb).take_while(|(x, y)| x == y).count();
    let max_tail = fa.len().min(fb.len()) - head;
    let tail = fa.iter().rev().zip(fb.iter().rev()).take(max_tail).take_while(|(x, y)| x == y).count();
    // The end of the change in [new], as a flat index, back to (paragraph, offset).
    let mut k = fb.len() - tail;
    for (i, l) in b.iter().enumerate() {
        if k <= l.len() {
            return Some(FlowPos::new(i, k));
        }
        k -= l.len() + 1;
    }
    Some(end_pos(new))
}
