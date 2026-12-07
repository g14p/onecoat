// SPDX-License-Identifier: GPL-3.0-or-later
//! The flow as Markdown and back, for the developer's Markdown + vim editing (profile.md).
//!
//! The Markdown is only a way of editing: it lives in the editor while typing, and the note keeps
//! its flow (`flow.xml`), as on the phone. The rules follow the phone's Markdown reader
//! (`MarkdownParser.kt`, "Paste as Markdown"), with one difference: **each line is one paragraph**
//! of the flow, as in the flow itself (the phone joins wrapped lines).
//!
//! | Flow | Markdown |
//! |---|---|
//! | heading 1–6 | `# `…`###### ` |
//! | bold, italic, strikethrough, code | `**…**`, `*…*`, `~~…~~`, `` `…` `` |
//! | underline | `<u>…</u>` |
//! | text colour | `<span style="color:#rrggbb">…</span>` |
//! | highlight | `==…==` (the phone's yellow), else `<mark style="background:#rrggbb">…</mark>` |
//! | font, size | `<span style="font-family:…;font-size:12pt">…</span>` |
//! | link | `[text](address)` |
//! | maths | `$…$`, `$$…$$` |
//! | bullet, numbered, checkbox | `- `, `1. `, `- [ ] ` / `- [x] ` |
//! | indent (nesting) | two spaces per level, before the marker |
//! | quote, callout | `> `, a `> [!NOTE]` line first |
//! | code lines | a fenced block, `` ```lang `` |
//! | rule | `---` |
//! | page break | a `\pagebreak` line before the paragraph |
//! | table | GitHub pipe table; a cell's paragraphs joined with `<br>` |
//!
//! What Markdown cannot say (alignment, a break's target page, a table's widths and look, the
//! flow's margins and defaults) is kept: [from_markdown] keeps every paragraph whose line did not
//! change exactly as it was, and a changed line keeps its paragraph's alignment and a font or size
//! the whole paragraph had.

use crate::flow::{Align, CharStyle, Callout, FlowTable, ListKind, Paragraph, Quote, Rgb, Run, TableStyle, TextFlow, FULL_WIDTH, MAX_HEADING, MAX_INDENT};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The phone's highlight colour, written as `==…==`.
pub const DEFAULT_HIGHLIGHT: Rgb = [255, 235, 59];

/// OneNote's standard font colours (Office's "Standard Colors"), for Ctrl+C then 1, 2, … 9, 0.
pub const ONENOTE_TEXT_COLORS: [Rgb; 10] = [
    [0xc0, 0x00, 0x00], // dark red
    [0xff, 0x00, 0x00], // red
    [0xff, 0xc0, 0x00], // orange
    [0xff, 0xff, 0x00], // yellow
    [0x92, 0xd0, 0x50], // light green
    [0x00, 0xb0, 0x50], // green
    [0x00, 0xb0, 0xf0], // light blue
    [0x00, 0x70, 0xc0], // blue
    [0x00, 0x20, 0x60], // dark blue
    [0x70, 0x30, 0xa0], // purple
];

/// OneNote's text highlight colours, in its menu's order, for Ctrl+H then 1, 2, … 9, 0.
pub const ONENOTE_HIGHLIGHT_COLORS: [Rgb; 10] = [
    [0xff, 0xff, 0x00], // yellow
    [0x00, 0xff, 0x00], // bright green
    [0x00, 0xff, 0xff], // turquoise
    [0xff, 0x00, 0xff], // pink
    [0x00, 0x00, 0xff], // blue
    [0xff, 0x00, 0x00], // red
    [0x00, 0x00, 0x80], // dark blue
    [0x00, 0x80, 0x80], // teal
    [0x00, 0x80, 0x00], // green
    [0x80, 0x00, 0x80], // violet
];

/// `#rrggbb`.
pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.trim().strip_prefix('#')?;
    let v = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some([v(0)?, v(2)?, v(4)?]),
        3 => {
            let d = |i: usize| u8::from_str_radix(s.get(i..i + 1)?, 16).ok().map(|x| x * 17);
            Some([d(0)?, d(1)?, d(2)?])
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------------------------

/// One line of the Markdown and the paragraph it stands for (none for a fence, a callout's title,
/// a page break or a table's separator; a table row stands for its first cell).
#[derive(Debug, Clone, PartialEq)]
struct Line {
    text: String,
    para: Option<usize>,
}

/// The flow as Markdown, lines joined by '\n' (no newline at the end).
pub fn to_markdown(flow: &TextFlow) -> String {
    write_lines(flow).into_iter().map(|l| l.text).collect::<Vec<_>>().join("\n")
}

/// The paragraph each line of [to_markdown] stands for.
pub fn line_paragraphs(flow: &TextFlow) -> Vec<Option<usize>> {
    write_lines(flow).into_iter().map(|l| l.para).collect()
}

fn write_lines(flow: &TextFlow) -> Vec<Line> {
    let ps = &flow.paragraphs;
    let mut out = Vec::new();
    let mut counters = [0i32; MAX_INDENT as usize + 2];
    let mut prev_quote: Option<Quote> = None;
    let mut i = 0;
    while i < ps.len() {
        let p = &ps[i];
        if let Some(t) = p.table {
            let mut j = i;
            while j + 1 < ps.len() && ps[j + 1].table == Some(t) {
                j += 1;
            }
            if p.break_before {
                out.push(Line { text: "\\pagebreak".into(), para: None });
            }
            write_table(flow, i, j, &mut out);
            counters.fill(0);
            prev_quote = None;
            i = j + 1;
            continue;
        }
        let quote_prefix = if p.quote.is_some() { "> " } else { "" };
        if p.quote != prev_quote {
            if let Some(Quote { kind: Some(k), .. }) = p.quote {
                out.push(Line { text: format!("> [!{}]", k.id().to_uppercase()), para: None });
            }
        }
        prev_quote = p.quote;
        if p.break_before {
            out.push(Line { text: format!("{quote_prefix}\\pagebreak"), para: None });
        }
        let pad = "  ".repeat(p.indent.clamp(0, MAX_INDENT) as usize);
        if let Some(lang) = &p.code_lang {
            let mut j = i;
            while j + 1 < ps.len() && ps[j + 1].code_lang.as_ref() == Some(lang) && ps[j + 1].indent == p.indent && !ps[j + 1].break_before && ps[j + 1].table.is_none() && ps[j + 1].quote == p.quote {
                j += 1;
            }
            let body: Vec<String> = (i..=j).map(|k| ps[k].plain_text()).collect();
            let ticks = "`".repeat(3.max(body.iter().map(|b| longest_run(b, '`') + 1).max().unwrap_or(0)));
            out.push(Line { text: format!("{quote_prefix}{pad}{ticks}{lang}"), para: None });
            for (k, b) in (i..=j).zip(body) {
                out.push(Line { text: format!("{quote_prefix}{pad}{b}"), para: Some(k) });
            }
            out.push(Line { text: format!("{quote_prefix}{pad}{ticks}"), para: None });
            counters.fill(0);
            i = j + 1;
            continue;
        }
        let level = p.indent.clamp(0, MAX_INDENT) as usize;
        let marker = match p.list {
            ListKind::None => {
                counters[level..].fill(0);
                String::new()
            }
            ListKind::Bullet => {
                counters[level..].fill(0);
                "- ".into()
            }
            ListKind::Check => {
                counters[level..].fill(0);
                if p.checked { "- [x] ".into() } else { "- [ ] ".into() }
            }
            ListKind::Ordered => {
                counters[level] = p.list_start.unwrap_or(counters[level] + 1);
                counters[level + 1..].fill(0);
                format!("{}. ", counters[level])
            }
        };
        let text = if p.rule {
            "---".to_string()
        } else {
            let heading = if p.heading_level > 0 { format!("{} ", "#".repeat(p.heading_level.clamp(1, MAX_HEADING) as usize)) } else { String::new() };
            let base = base_style(p);
            format!("{heading}{}", write_inline(&p.runs, &base, false))
        };
        let line = format!("{quote_prefix}{pad}{marker}{text}");
        out.push(Line { text: line, para: Some(i) });
        i += 1;
    }
    out
}

fn longest_run(s: &str, c: char) -> usize {
    let (mut best, mut n) = (0, 0);
    for ch in s.chars() {
        n = if ch == c { n + 1 } else { 0 };
        best = best.max(n);
    }
    best
}

fn base_style(p: &Paragraph) -> CharStyle {
    if p.heading_level > 0 { crate::flow::heading_style() } else { CharStyle::default() }
}

fn write_table(flow: &TextFlow, first: usize, last: usize, out: &mut Vec<Line>) {
    let ps = &flow.paragraphs;
    // The cells in order: each opens on a cell_start paragraph.
    let mut cells: Vec<(usize, usize)> = Vec::new();
    for (k, p) in ps.iter().enumerate().take(last + 1).skip(first) {
        if p.cell_start || cells.is_empty() {
            cells.push((k, k));
        } else if let Some(c) = cells.last_mut() {
            c.1 = k;
        }
    }
    let cols = ps[first].table.and_then(|t| flow.tables.get(t)).map_or(1, |t| t.cols().max(1));
    let cell_text = |(a, b): (usize, usize)| -> String {
        (a..=b).map(|k| write_inline(&ps[k].runs, &CharStyle::default(), true)).collect::<Vec<_>>().join("<br>")
    };
    for (r, row) in cells.chunks(cols).enumerate() {
        let mut texts: Vec<String> = row.iter().map(|&c| cell_text(c)).collect();
        while texts.len() < cols {
            texts.push(String::new());
        }
        let line = format!("| {} |", texts.iter().map(|t| if t.is_empty() { " ".to_string() } else { t.clone() }).collect::<Vec<_>>().join(" | ")).replace("|  |", "| |");
        out.push(Line { text: line, para: Some(row[0].0) });
        if r == 0 {
            let sep: Vec<&str> = (0..cols)
                .map(|c| match row.get(c).map(|&(a, _)| ps[a].align) {
                    Some(Align::Center) => ":---:",
                    Some(Align::Right) => "---:",
                    _ => "---",
                })
                .collect();
            out.push(Line { text: format!("| {} |", sep.join(" | ")), para: None });
        }
    }
}

/// A marker around text, outermost first in [marks_of]'s order.
#[derive(Debug, Clone, PartialEq)]
enum Mark {
    Link(String),
    /// Font, size, or weight against a bold heading.
    Font(String),
    Color(Rgb),
    Highlight(Rgb),
    Underline,
    Strike,
    Bold,
    Italic,
}

fn marks_of(s: &CharStyle, base: &CharStyle) -> Vec<Mark> {
    let mut m = Vec::new();
    if let Some(l) = &s.link {
        m.push(Mark::Link(l.clone()));
    }
    let mut css = Vec::new();
    if let Some(f) = &s.face {
        css.push(format!("font-family:{f}"));
    }
    if let Some(pt) = s.size_pt {
        css.push(format!("font-size:{}pt", fmt_num(pt)));
    }
    if base.bold && !s.bold {
        css.push("font-weight:normal".into());
    }
    if !css.is_empty() {
        m.push(Mark::Font(css.join(";")));
    }
    if let Some(c) = s.color {
        m.push(Mark::Color(c));
    }
    if let Some(h) = s.highlight {
        m.push(Mark::Highlight(h));
    }
    if s.underline {
        m.push(Mark::Underline);
    }
    if s.strike {
        m.push(Mark::Strike);
    }
    if s.bold && !base.bold {
        m.push(Mark::Bold);
    }
    if s.italic {
        m.push(Mark::Italic);
    }
    m
}

fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") }
}

fn open(m: &Mark, html: bool) -> String {
    match m {
        Mark::Link(_) => "[".into(),
        Mark::Font(css) => format!("<span style=\"{css}\">"),
        Mark::Color(c) => format!("<span style=\"color:{}\">", hex(*c)),
        Mark::Highlight(h) if *h == DEFAULT_HIGHLIGHT && !html => "==".into(),
        Mark::Highlight(h) => format!("<mark style=\"background:{}\">", hex(*h)),
        Mark::Underline => "<u>".into(),
        Mark::Strike => (if html { "<s>" } else { "~~" }).into(),
        Mark::Bold => (if html { "<b>" } else { "**" }).into(),
        Mark::Italic => (if html { "<i>" } else { "*" }).into(),
    }
}

fn close(m: &Mark, html: bool) -> String {
    match m {
        Mark::Link(url) => {
            if url.contains(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == '<' || c == '>') {
                format!("](<{}>)", url.replace('<', "%3C").replace('>', "%3E"))
            } else {
                format!("]({url})")
            }
        }
        Mark::Font(_) | Mark::Color(_) => "</span>".into(),
        Mark::Highlight(h) if *h == DEFAULT_HIGHLIGHT && !html => "==".into(),
        Mark::Highlight(_) => "</mark>".into(),
        Mark::Underline => "</u>".into(),
        Mark::Strike => (if html { "</s>" } else { "~~" }).into(),
        Mark::Bold => (if html { "</b>" } else { "**" }).into(),
        Mark::Italic => (if html { "</i>" } else { "*" }).into(),
    }
}

/// [runs] as inline Markdown over [base]. Markdown's own markers first; where they would not
/// read back the same (a marker next to punctuation can fail to close), HTML tags instead.
fn write_inline(runs: &[Run], base: &CharStyle, table: bool) -> String {
    let want = merged(runs);
    let md = write_inline_as(&want, base, table, false);
    if merged(&read_cell(&md, base, table)) == want {
        return md;
    }
    write_inline_as(&want, base, table, true)
}

fn read_cell(md: &str, base: &CharStyle, table: bool) -> Vec<Run> {
    read_inline(md, base, table).into_iter().next().unwrap_or_default()
}

fn merged(runs: &[Run]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for r in runs {
        if r.text.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(l) if l.style == r.style => l.text.push_str(&r.text),
            _ => out.push(r.clone()),
        }
    }
    out
}

fn write_inline_as(runs: &[Run], base: &CharStyle, table: bool, html: bool) -> String {
    let mut out = String::new();
    let mut stack: Vec<Mark> = Vec::new();
    let mut pending = String::new();
    for run in runs {
        let atomic = run.style.code || run.style.math;
        let (lead, core, trail) = if atomic {
            ("", run.text.as_str(), "")
        } else {
            let t = run.text.as_str();
            let core = t.trim_matches(|c: char| c == ' ' || c == '\t');
            if core.is_empty() {
                pending.push_str(t);
                continue;
            }
            let a = t.len() - t.trim_start_matches([' ', '\t']).len();
            (&t[..a], core, &t[a + core.len()..])
        };
        let marks = marks_of(&run.style, base);
        let common = stack.iter().zip(&marks).take_while(|(a, b)| a == b).count();
        while stack.len() > common {
            let m = stack.pop().unwrap();
            out.push_str(&close(&m, html));
        }
        out.push_str(&pending);
        out.push_str(lead);
        pending.clear();
        for m in &marks[common..] {
            out.push_str(&open(m, html));
            stack.push(m.clone());
        }
        if run.style.code {
            out.push_str(&code_span(core));
        } else if run.style.math {
            out.push_str(if run.style.math_display { "$$" } else { "$" });
            out.push_str(core);
            out.push_str(if run.style.math_display { "$$" } else { "$" });
        } else {
            out.push_str(&escape(core, table));
        }
        pending.push_str(trail);
    }
    while let Some(m) = stack.pop() {
        out.push_str(&close(&m, html));
    }
    out.push_str(&pending);
    protect_edges(&escape_line_start(&out))
}

fn code_span(text: &str) -> String {
    let ticks = "`".repeat(longest_run(text, '`') + 1);
    let pad = text.starts_with('`') || text.ends_with('`') || (text.len() > 1 && text.starts_with(' ') && text.ends_with(' ') && !text.trim().is_empty());
    if pad { format!("{ticks} {text} {ticks}") } else { format!("{ticks}{text}{ticks}") }
}

/// Text with what Markdown would read as markup escaped.
fn escape(s: &str, table: bool) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    for (i, &c) in cs.iter().enumerate() {
        let prev = if i > 0 { Some(cs[i - 1]) } else { None };
        let next = cs.get(i + 1).copied();
        let alnum = |o: Option<char>| o.is_some_and(char::is_alphanumeric);
        let esc = match c {
            '\\' | '`' | '*' | '[' | ']' | '<' | '$' => true,
            '_' => !(alnum(prev) && alnum(next)),
            '~' | '=' => prev == Some(c) || next == Some(c),
            '&' => next.is_some_and(|n| n == '#' || n.is_ascii_alphabetic()),
            '|' => table,
            _ => false,
        };
        if esc {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A line's content that would start a block (a heading, list, quote, …) escaped.
fn escape_line_start(s: &str) -> String {
    let b = s.as_bytes();
    match b.first() {
        Some(b'#' | b'>' | b'-' | b'+' | b'|') => format!("\\{s}"),
        Some(c) if c.is_ascii_digit() => {
            let digits = s.bytes().take_while(u8::is_ascii_digit).count();
            match b.get(digits) {
                Some(b'.' | b')') => format!("{}\\{}", &s[..digits], &s[digits..]),
                _ => s.to_string(),
            }
        }
        _ => s.to_string(),
    }
}

/// Whitespace at either end kept: Markdown drops it, an entity it keeps.
fn protect_edges(s: &str) -> String {
    let ent = |c: char| format!("&#{};", c as u32);
    let mut out = s.to_string();
    if let Some(c) = out.chars().next().filter(|c| *c == ' ' || *c == '\t') {
        out.replace_range(..c.len_utf8(), &ent(c));
    }
    if let Some(c) = out.chars().last().filter(|c| *c == ' ' || *c == '\t') {
        if !out.ends_with(";") || out.len() > 5 {
            let at = out.len() - c.len_utf8();
            if !out[..at].ends_with('\\') {
                out.replace_range(at.., &ent(c));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------------

/// Stands in for an unescaped `==` while pulldown-cmark reads a line.
const MARK: char = '\u{E000}';

/// Inline Markdown over [base]: the runs, one list per `<br>` in a table cell (elsewhere `<br>` is
/// text).
fn read_inline(src: &str, base: &CharStyle, table: bool) -> Vec<Vec<Run>> {
    let src = guard_block_start(src);
    let src = mark_highlights(&src);
    let mut lines: Vec<Vec<Run>> = vec![Vec::new()];
    // The style stack: what opened it (None: Markdown; Some(tag): an HTML tag) and the style.
    let mut stack: Vec<(Option<String>, CharStyle)> = vec![(None, base.clone())];
    let mut highlit = false;
    let cur = |stack: &Vec<(Option<String>, CharStyle)>| stack.last().map(|s| s.1.clone()).unwrap_or_default();
    let push = |lines: &mut Vec<Vec<Run>>, text: &str, style: CharStyle| {
        if text.is_empty() {
            return;
        }
        let runs = lines.last_mut().unwrap();
        match runs.last_mut() {
            Some(l) if l.style == style => l.text.push_str(text),
            _ => runs.push(Run { text: text.into(), style }),
        }
    };
    let opts = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_MATH;
    for ev in Parser::new_ext(&src, opts) {
        match ev {
            Event::Text(t) => {
                for (k, part) in t.split(MARK).enumerate() {
                    if k > 0 {
                        highlit = !highlit;
                    }
                    let mut s = cur(&stack);
                    if highlit {
                        s.highlight = Some(DEFAULT_HIGHLIGHT);
                    }
                    push(&mut lines, part, s);
                }
            }
            Event::Code(t) => {
                let mut s = cur(&stack);
                s.code = true;
                if highlit {
                    s.highlight = Some(DEFAULT_HIGHLIGHT);
                }
                push(&mut lines, &t.replace(MARK, "=="), s);
            }
            Event::InlineMath(t) => {
                let mut s = cur(&stack);
                s.math = true;
                push(&mut lines, &t.replace(MARK, "=="), s);
            }
            Event::DisplayMath(t) => {
                let mut s = cur(&stack);
                s.math = true;
                s.math_display = true;
                push(&mut lines, &t.replace(MARK, "=="), s);
            }
            Event::Start(tag) => {
                let mut s = cur(&stack);
                match tag {
                    Tag::Strong => s.bold = true,
                    Tag::Emphasis => s.italic = true,
                    Tag::Strikethrough => s.strike = true,
                    Tag::Link { dest_url, .. } => s.link = Some(dest_url.to_string()),
                    _ => {}
                }
                stack.push((None, s));
            }
            Event::End(TagEnd::Paragraph) => {}
            Event::End(_) => {
                while let Some((by, _)) = stack.pop() {
                    if by.is_none() || stack.is_empty() {
                        break;
                    }
                }
                if stack.is_empty() {
                    stack.push((None, base.clone()));
                }
            }
            Event::InlineHtml(h) | Event::Html(h) => {
                let tag = h.trim();
                if table && is_br(tag) {
                    lines.push(Vec::new());
                } else if let Some(name) = closing_tag(tag) {
                    if let Some(at) = stack.iter().rposition(|(by, _)| by.as_deref() == Some(name.as_str())) {
                        stack.truncate(at.max(1));
                    } else {
                        push(&mut lines, &h, cur(&stack));
                    }
                } else if let Some((name, s)) = opening_tag(tag, &cur(&stack)) {
                    stack.push((Some(name), s));
                } else {
                    push(&mut lines, &h.replace(MARK, "=="), cur(&stack));
                }
            }
            Event::SoftBreak | Event::HardBreak => push(&mut lines, " ", cur(&stack)),
            _ => {}
        }
    }
    lines
}

/// pulldown-cmark reads a whole document; a line's content that would start a block there is
/// escaped (the block markers were already taken off by [read_line]).
fn guard_block_start(s: &str) -> String {
    let b = s.as_bytes();
    let spaced = |i: usize| b.get(i).is_none_or(|c| *c == b' ' || *c == b'\t');
    let hashes = b.iter().take_while(|c| **c == b'#').count();
    let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    let thematic = {
        let t = s.trim();
        t.len() >= 3 && (t.chars().all(|c| c == '-' || c == ' ') || t.chars().all(|c| c == '*' || c == ' ') || t.chars().all(|c| c == '_' || c == ' ')) && t.chars().filter(|c| *c != ' ').count() >= 3
    };
    if (matches!(b.first(), Some(b'-' | b'+' | b'*')) && spaced(1)) || (hashes > 0 && hashes <= 6 && spaced(hashes)) || b.first() == Some(&b'>') || s.starts_with("```") || s.starts_with("~~~") || thematic {
        format!("\\{s}")
    } else if digits > 0 && digits <= 9 && matches!(b.get(digits), Some(b'.' | b')')) && spaced(digits + 1) {
        format!("{}\\{}", &s[..digits], &s[digits..])
    } else {
        s.to_string()
    }
}

/// Each `==` that opens or closes a highlight replaced by [MARK]: not escaped, and opening before
/// text or closing after it, with a partner.
fn mark_highlights(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    // Where `==` pairs stand, skipping escapes and code spans.
    let mut at: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '\\' => i += 2,
            '`' => {
                let n = cs[i..].iter().take_while(|c| **c == '`').count();
                let fence: String = "`".repeat(n);
                let rest: String = cs[i + n..].iter().collect();
                match rest.find(&fence) {
                    Some(k) => i += n + rest[..k].chars().count() + n,
                    None => i += n,
                }
            }
            '=' if cs.get(i + 1) == Some(&'=') && cs.get(i + 2) != Some(&'=') && (i == 0 || cs[i - 1] != '=') => {
                at.push(i);
                i += 2;
            }
            _ => i += 1,
        }
    }
    let mut take = vec![false; cs.len()];
    let mut open: Option<usize> = None;
    for &p in &at {
        let before_ws = p == 0 || cs[p - 1].is_whitespace();
        let after_ws = cs.get(p + 2).is_none_or(|c| c.is_whitespace());
        match open {
            None if !after_ws => open = Some(p),
            Some(o) if !before_ws => {
                take[o] = true;
                take[p] = true;
                open = None;
            }
            Some(_) if !after_ws => open = Some(p),
            _ => {}
        }
    }
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        if take[i] {
            out.push(MARK);
            i += 2;
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

fn is_br(tag: &str) -> bool {
    let t = tag.to_ascii_lowercase().replace(' ', "");
    t == "<br>" || t == "<br/>"
}

fn closing_tag(tag: &str) -> Option<String> {
    let name = tag.strip_prefix("</")?.strip_suffix('>')?.trim().to_ascii_lowercase();
    matches!(name.as_str(), "span" | "mark" | "u" | "b" | "strong" | "i" | "em" | "s" | "del" | "strike" | "ins").then_some(name)
}

/// An opening tag this reader knows, and the style inside it.
fn opening_tag(tag: &str, cur: &CharStyle) -> Option<(String, CharStyle)> {
    let inner = tag.strip_prefix('<')?.strip_suffix('>')?.trim();
    let (name, attrs) = match inner.find(char::is_whitespace) {
        Some(k) => (&inner[..k], inner[k..].trim()),
        None => (inner, ""),
    };
    let name = name.to_ascii_lowercase();
    let mut s = cur.clone();
    let css = attr(attrs, "style").unwrap_or_default();
    match name.as_str() {
        "u" | "ins" => s.underline = true,
        "b" | "strong" => s.bold = true,
        "i" | "em" => s.italic = true,
        "s" | "del" | "strike" => s.strike = true,
        "mark" => s.highlight = Some(DEFAULT_HIGHLIGHT),
        "span" => {}
        _ => return None,
    }
    if !attrs.is_empty() && attr(attrs, "style").is_none() {
        return None;
    }
    for decl in css.split(';') {
        let Some((k, v)) = decl.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        match k.as_str() {
            "color" => s.color = parse_hex(v),
            "background" | "background-color" => s.highlight = parse_hex(v),
            "font-family" => s.face = Some(v.trim_matches(['"', '\'']).to_string()).filter(|f| !f.is_empty()),
            "font-size" => s.size_pt = v.trim_end_matches("pt").trim().parse::<f64>().ok().filter(|p| p.is_finite() && *p > 0.0),
            "font-weight" => s.bold = v != "normal" && v != "400",
            "font-style" => s.italic = v == "italic",
            "text-decoration" => {
                s.underline |= v.contains("underline");
                s.strike |= v.contains("line-through");
            }
            _ => {}
        }
    }
    Some((name, s))
}

fn attr(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let k = lower.find(&format!("{name}="))?;
    let rest = &attrs[k + name.len() + 1..];
    let q = rest.chars().next()?;
    if q == '"' || q == '\'' {
        let body = &rest[1..];
        Some(body[..body.find(q)?].to_string())
    } else {
        Some(rest.split_whitespace().next()?.to_string())
    }
}

/// A paragraph read from a line, and the line it came from.
#[derive(Debug, Clone)]
struct Fresh {
    para: Paragraph,
    line: usize,
    /// Its fresh table (an index into the fresh tables) and that table's first and last line.
    table: Option<(usize, usize, usize)>,
}

struct Reader {
    out: Vec<Fresh>,
    tables: Vec<(FlowTable, usize)>,
    pending_break: bool,
    quote: Option<Quote>,
    next_quote: u32,
    counters: [i32; MAX_INDENT as usize + 2],
}

fn indent_of(s: &str) -> (i32, &str) {
    let n = s.bytes().take_while(|c| *c == b' ').count();
    (((n / 2) as i32).min(MAX_INDENT), &s[n..])
}

fn is_fence(s: &str) -> Option<(char, usize, String)> {
    let c = s.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = s.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return None;
    }
    let info = s[n..].trim();
    if c == '`' && info.contains('`') {
        return None;
    }
    let lang: String = info.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '-')).collect();
    Some((c, n, normalize_lang(&lang.to_ascii_lowercase())))
}

/// Common fence names to the grammar ids the phone uses (MarkdownParser.LANG_ALIASES).
pub fn normalize_lang(id: &str) -> String {
    let to = match id {
        "js" | "jsx" => "javascript",
        "py" => "python",
        "kt" | "kts" => "kotlin",
        "sh" | "shell" | "zsh" => "bash",
        "c++" | "cc" | "cxx" | "hpp" => "cpp",
        "ts" | "mts" | "cts" => "typescript",
        "golang" => "go",
        "rs" => "rust",
        "htm" | "xhtml" => "html",
        "assembly" | "nasm" | "gas" | "x86asm" | "armasm" | "mipsasm" => "asm",
        "yml" => "yaml",
        "patch" => "diff",
        "docker" | "containerfile" => "dockerfile",
        "svg" | "xsd" | "xsl" | "xslt" | "plist" => "xml",
        other => other,
    };
    to.to_string()
}

fn is_separator(line: &str) -> bool {
    let t = line.trim();
    if !t.contains('-') || !t.starts_with('|') {
        return false;
    }
    split_row(t).iter().all(|c| {
        let c = c.trim();
        !c.is_empty() && c.trim_matches(':').chars().all(|x| x == '-') && c.contains('-')
    })
}

/// A table row's cells, split at `|` that are not escaped.
fn split_row(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let mut cells = vec![String::new()];
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                cells.last_mut().unwrap().push(c);
                if let Some(n) = chars.next() {
                    cells.last_mut().unwrap().push(n);
                }
            }
            '|' => cells.push(String::new()),
            _ => cells.last_mut().unwrap().push(c),
        }
    }
    if cells.last().is_some_and(|c| c.trim().is_empty()) && t.trim_end().ends_with('|') && !t.trim_end().ends_with("\\|") {
        cells.pop();
    }
    cells
}

fn sep_align(cell: &str) -> Align {
    let c = cell.trim();
    match (c.starts_with(':'), c.ends_with(':')) {
        (true, true) => Align::Center,
        (false, true) => Align::Right,
        _ => Align::Left,
    }
}

impl Reader {
    fn emit(&mut self, mut p: Paragraph, line: usize, table: Option<(usize, usize, usize)>) {
        if self.pending_break {
            p.break_before = true;
            self.pending_break = false;
        }
        if table.is_none() && p.code_lang.is_none() && !p.rule {
            p.quote = self.quote;
        }
        self.out.push(Fresh { para: p, line, table });
    }

    fn read(md: &str, first_quote: u32) -> Reader {
        let lines: Vec<&str> = md.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
        let mut r = Reader { out: Vec::new(), tables: Vec::new(), pending_break: false, quote: None, next_quote: first_quote, counters: [0; MAX_INDENT as usize + 2] };
        let mut fence: Option<(char, usize, String, i32, bool)> = None;
        let mut in_quote = false;
        let mut i = 0;
        while i < lines.len() {
            let raw = lines[i];
            // A quote's lines start with ">".
            let (quoted, body) = match raw.strip_prefix('>') {
                Some(rest) => (true, rest.strip_prefix(' ').unwrap_or(rest)),
                None => (false, raw),
            };
            if let Some((c, n, lang, indent, fq)) = fence.clone() {
                let (_, unindented) = indent_of(body);
                let close = unindented.trim_end();
                if fq == quoted && close.chars().all(|x| x == c) && close.chars().count() >= n {
                    fence = None;
                } else {
                    let strip = (indent as usize * 2).min(body.bytes().take_while(|b| *b == b' ').count());
                    let text = &body[strip..];
                    let para = Paragraph { runs: run_of(text), indent, code_lang: Some(lang), ..Default::default() };
                    r.emit(para, i, None);
                }
                i += 1;
                continue;
            }
            if quoted {
                if !in_quote {
                    r.quote = Some(Quote { id: r.next_quote, kind: None });
                    r.next_quote += 1;
                    in_quote = true;
                }
                let t = body.trim();
                if let Some(kind) = t.strip_prefix("[!").and_then(|k| k.strip_suffix(']')).and_then(|k| Callout::from_id(Some(k))) {
                    r.quote = Some(Quote { id: r.next_quote, kind: Some(kind) });
                    r.next_quote += 1;
                    i += 1;
                    continue;
                }
            } else {
                in_quote = false;
                r.quote = None;
            }
            let t = body.trim();
            if t == "\\pagebreak" || t == "\\newpage" {
                r.pending_break = true;
                i += 1;
                continue;
            }
            let (indent, rest) = indent_of(body);
            if let Some((c, n, lang)) = is_fence(rest) {
                fence = Some((c, n, lang, indent, quoted));
                r.counters.fill(0);
                i += 1;
                continue;
            }
            if !quoted && rest.starts_with('|') && lines.get(i + 1).is_some_and(|l| is_separator(l)) {
                let first = i;
                let header = split_row(rest);
                let aligns: Vec<Align> = split_row(lines[i + 1]).iter().map(|c| sep_align(c)).collect();
                let cols = header.len().max(1);
                let mut rows = vec![(i, header)];
                let mut j = i + 2;
                while j < lines.len() && lines[j].trim_start().starts_with('|') && !is_separator(lines[j]) {
                    rows.push((j, split_row(lines[j])));
                    j += 1;
                }
                let last = j - 1;
                let index = r.tables.len();
                let table = FlowTable { widths: vec![1.0 / cols as f64; cols], min_heights: vec![0.0; rows.len()], style: TableStyle { header_row: true, ..Default::default() }, width: FULL_WIDTH };
                r.tables.push((table, first));
                if r.pending_break {
                    // A table cannot carry a break: it stands on an empty line before it.
                    r.emit(Paragraph::default(), first, None);
                }
                for (line, cells) in rows {
                    for c in 0..cols {
                        let src = cells.get(c).map(|s| s.trim()).unwrap_or("");
                        let parts = read_inline(src, &CharStyle::default(), true);
                        for (k, runs) in parts.into_iter().enumerate() {
                            let para = Paragraph { runs, align: aligns.get(c).copied().unwrap_or_default(), table: Some(index), cell_start: k == 0, ..Default::default() };
                            r.emit(para, line, Some((index, first, last)));
                        }
                    }
                }
                r.counters.fill(0);
                i = j;
                continue;
            }
            let para = r.read_line(rest, indent);
            r.emit(para, i, None);
            i += 1;
        }
        if r.pending_break {
            r.emit(Paragraph::default(), lines.len().saturating_sub(1), None);
        }
        r
    }

    /// One line, its quote and indent already taken off.
    fn read_line(&mut self, rest: &str, indent: i32) -> Paragraph {
        let mut p = Paragraph { indent, ..Default::default() };
        let level = indent as usize;
        let mut s = rest;
        let trimmed = s.trim_end();
        if trimmed.len() >= 3 && ["-", "*", "_"].iter().any(|m| trimmed.replace(' ', "").chars().all(|c| c.to_string() == *m)) && trimmed.replace(' ', "").len() >= 3 {
            p.rule = true;
            self.counters[level..].fill(0);
            return p;
        }
        let spaced = |s: &str, at: usize| s.as_bytes().get(at).is_none_or(|c| *c == b' ');
        let b = s.as_bytes();
        if matches!(b.first(), Some(b'-' | b'+' | b'*')) && spaced(s, 1) {
            s = s[1..].trim_start_matches(' ');
            let t = s.as_bytes();
            if t.first() == Some(&b'[') && matches!(t.get(1), Some(b' ' | b'x' | b'X')) && t.get(2) == Some(&b']') && spaced(s, 3) {
                p.list = ListKind::Check;
                p.checked = t[1] != b' ';
                s = s[3..].trim_start_matches(' ');
            } else {
                p.list = ListKind::Bullet;
            }
            self.counters[level..].fill(0);
        } else {
            let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0 && digits <= 9 && matches!(b.get(digits), Some(b'.' | b')')) && spaced(s, digits + 1) {
                let n: i32 = s[..digits].parse().unwrap_or(1);
                p.list = ListKind::Ordered;
                let expected = self.counters[level] + 1;
                if n != expected {
                    p.list_start = Some(n);
                }
                self.counters[level] = n;
                self.counters[level + 1..].fill(0);
                s = s[digits + 1..].trim_start_matches(' ');
            } else {
                self.counters[level..].fill(0);
            }
        }
        let hashes = s.bytes().take_while(|c| *c == b'#').count();
        if hashes > 0 && hashes <= MAX_HEADING as usize && spaced(s, hashes) {
            p.heading_level = hashes as i32;
            s = s[hashes..].trim_start_matches(' ');
        }
        let base = base_style(&p);
        p.runs = read_inline(s, &base, false).into_iter().next().unwrap_or_default();
        p
    }
}

fn run_of(text: &str) -> Vec<Run> {
    if text.is_empty() { vec![] } else { vec![Run { text: text.into(), style: CharStyle::default() }] }
}

// ---------------------------------------------------------------------------------------------
// Merging
// ---------------------------------------------------------------------------------------------

/// Where byte [col] of Markdown [line] falls in the text of the paragraph it stands for: the
/// characters before it (what a line cut off there reads as).
pub fn offset_in_line(line: &str, col: usize) -> usize {
    const SPOT: char = '\u{E001}';
    let mut col = col.min(line.len());
    while !line.is_char_boundary(col) {
        col -= 1;
    }
    let b = line.as_bytes();
    // Inside an HTML tag or a run of markers: the spot moves to its start.
    if let Some(lt) = line[..col].rfind('<') {
        if !line[lt..col].contains('>') && line[col..].contains('>') {
            col = lt;
        }
    }
    while col > 0 && matches!(b[col - 1], b'*' | b'_' | b'~' | b'=' | b'`') && b.get(col).is_some_and(|c| *c == b[col - 1]) {
        col -= 1;
    }
    while col > 0 && col < b.len() && matches!(b[col], b'*' | b'_' | b'~' | b'=' | b'`') && b[col - 1] == b[col] {
        col -= 1;
    }
    let marked = format!("{}{SPOT}{}", &line[..col], &line[col..]);
    let read = Reader::read(&marked, 1);
    if let Some(p) = read.out.iter().map(|f| f.para.plain_text()).find(|t| t.contains(SPOT)) {
        return p[..p.find(SPOT).unwrap()].chars().count();
    }
    // The spot fell in the markers before the text (or nowhere): the text before it.
    Reader::read(&line[..col], 1).out.first().map_or(0, |f| f.para.len())
}

/// What [from_markdown] gives: the new flow, and the paragraph each Markdown line stands for.
#[derive(Debug, Clone)]
pub struct Read {
    pub flow: TextFlow,
    pub line_paragraphs: Vec<Option<usize>>,
}

/// The flow [md] describes, edited from [before]: paragraphs whose line is unchanged stay exactly as
/// they were; a changed line keeps what Markdown cannot say from the paragraph it replaced.
pub fn from_markdown(md: &str, before: &TextFlow) -> Read {
    let old_lines = write_lines(before);
    let new_lines: Vec<&str> = md.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let matched = match_lines(&old_lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), &new_lines);
    // old line -> new line, and the reverse.
    let mut new_of_old = vec![None; old_lines.len()];
    let mut old_of_new = vec![None; new_lines.len()];
    for &(o, n) in &matched {
        new_of_old[o] = Some(n);
        old_of_new[n] = Some(o);
    }
    // Fresh quotes take ids the old ones do not use; kept ones get their old id back below.
    let first_quote = before.paragraphs.iter().filter_map(|p| p.quote.map(|q| q.id)).max().unwrap_or(0) + 1;
    let reader = Reader::read(md, first_quote);
    let mut quote_ids: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    let old_ps = &before.paragraphs;

    // Old paragraphs (not in tables) whose lines found no partner, in order: changed lines
    // inherit from them, the k-th changed line in a gap from the k-th lost one there.
    let lost_in_gap = |new_line: usize| -> Vec<usize> {
        // The gap: between the matched pairs around [new_line].
        let prev = matched.iter().rev().find(|(_, n)| *n < new_line).map(|(o, _)| *o);
        let next = matched.iter().find(|(_, n)| *n > new_line).map(|(o, _)| *o);
        let from = prev.map_or(0, |o| o + 1);
        let to = next.unwrap_or(old_lines.len());
        (from..to).filter(|&o| new_of_old[o].is_none()).filter_map(|o| old_lines[o].para).filter(|&p| old_ps[p].table.is_none()).collect()
    };

    let mut out: Vec<Paragraph> = Vec::new();
    let mut tables: Vec<FlowTable> = Vec::new();
    let mut line_paragraphs: Vec<Option<usize>> = vec![None; new_lines.len()];
    let mut gap_used: std::collections::HashMap<Vec<usize>, usize> = std::collections::HashMap::new();
    let mut k = 0;
    while k < reader.out.len() {
        let f = &reader.out[k];
        if let Some((fresh_t, first, last)) = f.table {
            // The whole table: kept when every line of it is an unchanged line of one old table.
            let mut end = k;
            while end + 1 < reader.out.len() && reader.out[end + 1].table.map(|t| t.0) == Some(fresh_t) {
                end += 1;
            }
            let olds: Vec<Option<usize>> = (first..=last).map(|n| old_of_new[n]).collect();
            let old_table_paras = |o: usize| old_lines[o].para.and_then(|p| old_ps[p].table);
            let same_old = olds.iter().all(|o| o.is_some()) && {
                let ts: Vec<Option<usize>> = olds.iter().map(|o| old_table_paras(o.unwrap())).collect();
                ts[0].is_some() && ts.iter().all(|t| *t == ts[0]) && {
                    let ot = ts[0].unwrap();
                    let count = old_lines.iter().filter(|l| l.para.is_some_and(|p| old_ps[p].table == Some(ot))).count();
                    count == last - first // all rows (the separator has no paragraph)
                }
            };
            let index = tables.len();
            let start = out.len();
            if same_old {
                let ot = old_table_paras(olds[0].unwrap()).unwrap();
                tables.push(before.tables[ot].clone());
                let at = out.len();
                for p in old_ps.iter().filter(|p| p.table == Some(ot)) {
                    out.push(Paragraph { table: Some(index), ..p.clone() });
                }
                if reader.out[k].para.break_before {
                    out[at].break_before = true;
                } else {
                    out[at].break_before = false;
                    out[at].break_to_page = None;
                }
            } else {
                let mut table = reader.tables[fresh_t].0.clone();
                // Look and widths from the old table it replaces, if any.
                let old_t = olds.iter().flatten().find_map(|&o| old_table_paras(o)).or_else(|| {
                    let lost = lost_tables(&matched, &new_of_old, &old_lines, old_ps, first);
                    lost.first().copied()
                });
                if let Some(ot) = old_t.and_then(|t| before.tables.get(t)) {
                    table.style = ot.style;
                    table.width = ot.width;
                    if ot.cols() == table.cols() {
                        table.widths = ot.widths.clone();
                    }
                }
                tables.push(table);
                for f in &reader.out[k..=end] {
                    let mut p = f.para.clone();
                    p.table = Some(index);
                    crate::flowedit::normalize(before.default_size_pt, &mut p);
                    out.push(p);
                }
            }
            // Each row line points at its first cell (the separator at the table's first).
            let row_starts: Vec<usize> = (start..out.len()).filter(|&q| out[q].cell_start).collect();
            let cols = tables[index].cols().max(1);
            let mut rows = row_starts.chunks(cols).map(|c| c[0]);
            let header = rows.next().unwrap_or(start);
            line_paragraphs[first] = Some(header);
            if first < last {
                line_paragraphs[first + 1] = Some(header);
            }
            for (n, at) in (first + 2..=last).zip(rows) {
                line_paragraphs[n] = Some(at);
            }
            k = end + 1;
            continue;
        }
        let fresh = &f.para;
        let kept = old_of_new[f.line].and_then(|o| old_lines[o].para).filter(|&op| {
            let o = &old_ps[op];
            o.table.is_none() && o.code_lang == fresh.code_lang && o.quote.map(|q| q.kind) == fresh.quote.map(|q| q.kind)
        });
        let p = match kept {
            Some(op) => {
                let o = &old_ps[op];
                if let (Some(f), Some(q)) = (fresh.quote, o.quote) {
                    if !quote_ids.contains_key(&f.id) && !quote_ids.values().any(|v| *v == q.id) {
                        quote_ids.insert(f.id, q.id);
                    }
                }
                Paragraph { quote: fresh.quote, break_before: fresh.break_before, break_to_page: if fresh.break_before { o.break_to_page } else { None }, list_start: fresh.list_start, ..o.clone() }
            }
            None => {
                let mut p = fresh.clone();
                let gap = lost_in_gap(f.line);
                let used = gap_used.entry(gap.clone()).or_insert(0);
                if let Some(&op) = gap.get(*used) {
                    *used += 1;
                    inherit(&mut p, &old_ps[op]);
                }
                crate::flowedit::normalize(before.default_size_pt, &mut p);
                p
            }
        };
        if line_paragraphs[f.line].is_none() {
            line_paragraphs[f.line] = Some(out.len());
        }
        out.push(p);
        k += 1;
    }
    if out.is_empty() {
        out.push(Paragraph::default());
    }
    for p in &mut out {
        if let Some(q) = &mut p.quote {
            if let Some(id) = quote_ids.get(&q.id) {
                q.id = *id;
            }
        }
    }
    let mut flow = TextFlow { paragraphs: out, tables, ..before.clone() };
    crate::flow::normalize_tables(&mut flow);
    // Lines that stand for nothing point at the paragraph after them (or the last).
    let n = flow.paragraphs.len();
    let mut next = None;
    for lp in line_paragraphs.iter_mut().rev() {
        match lp {
            Some(p) => next = Some(*p),
            None => *lp = next.or(Some(n - 1)),
        }
    }
    Read { flow, line_paragraphs }
}

fn lost_tables(matched: &[(usize, usize)], new_of_old: &[Option<usize>], old_lines: &[Line], old_ps: &[Paragraph], new_line: usize) -> Vec<usize> {
    let prev = matched.iter().rev().find(|(_, n)| *n < new_line).map(|(o, _)| *o);
    let next = matched.iter().find(|(_, n)| *n > new_line).map(|(o, _)| *o);
    let from = prev.map_or(0, |o| o + 1);
    let to = next.unwrap_or(old_lines.len());
    let mut ts: Vec<usize> = (from..to).filter(|&o| new_of_old[o].is_none()).filter_map(|o| old_lines[o].para).filter_map(|p| old_ps[p].table).collect();
    ts.dedup();
    ts
}

/// A rewritten paragraph keeps from the one it replaced what Markdown cannot say.
fn inherit(p: &mut Paragraph, old: &Paragraph) {
    if p.table.is_none() {
        p.align = old.align;
    }
    if p.break_before {
        p.break_to_page = old.break_to_page;
    }
    // A font or size the whole old paragraph had.
    let uniform = |f: &dyn Fn(&CharStyle) -> Option<String>| -> Option<String> {
        let first = f(&old.runs.first()?.style)?;
        old.runs.iter().all(|r| f(&r.style).as_ref() == Some(&first)).then_some(first)
    };
    let face = uniform(&|s| s.face.clone());
    let size = uniform(&|s| s.size_pt.map(|v| v.to_string()));
    for r in &mut p.runs {
        if r.style.face.is_none() && !r.style.code {
            r.style.face = face.clone();
        }
        if r.style.size_pt.is_none() {
            r.style.size_pt = size.as_ref().and_then(|v| v.parse().ok());
        }
    }
}

/// Pairs (old, new) of equal lines, in order, as many as can be (longest common subsequence),
/// after taking off what both share at the start and the end.
fn match_lines(old: &[&str], new: &[&str]) -> Vec<(usize, usize)> {
    let mut head = 0;
    while head < old.len() && head < new.len() && old[head] == new[head] {
        head += 1;
    }
    let mut tail = 0;
    while tail < old.len() - head && tail < new.len() - head && old[old.len() - 1 - tail] == new[new.len() - 1 - tail] {
        tail += 1;
    }
    let (a, b) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    let mut pairs: Vec<(usize, usize)> = (0..head).map(|i| (i, i)).collect();
    if a.len() * b.len() <= 4_000_000 {
        // dp[i][j]: the longest common subsequence of a[i..] and b[j..].
        let (n, m) = (a.len(), b.len());
        let mut dp = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                dp[i * (m + 1) + j] = if a[i] == b[j] { dp[(i + 1) * (m + 1) + j + 1] + 1 } else { dp[(i + 1) * (m + 1) + j].max(dp[i * (m + 1) + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if a[i] == b[j] {
                pairs.push((head + i, head + j));
                i += 1;
                j += 1;
            } else if dp[(i + 1) * (m + 1) + j] >= dp[i * (m + 1) + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    pairs.extend((0..tail).map(|k| (old.len() - tail + k, new.len() - tail + k)));
    pairs
}
