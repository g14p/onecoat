// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! One laid-out page of the flow as a list of drawable primitives: a port of the xnotes app's
//! `core/text/FlowPainter.kt` that, instead of drawing, says what to draw, in order, in
//! page-local content px. A renderer fills the rectangles, sets each glyph run in its font
//! ([Fonts::resolve](crate::flowfonts::Fonts::resolve) names the file) from its x on its
//! baseline, and draws the few shapes (bullets, checkboxes, callout icons) itself.
//!
//! Draw order is the phone's: page-break marks (screen only), table fills and rules, code block
//! backgrounds, quote bars, callout titles, then per line its highlight and chip backgrounds, its
//! list marker, its words, and last its rules, underlines and strikes over the words.

use crate::flow::{Borders, Callout, CharStyle, ListKind};
use crate::flowfonts::FontSpec;
use crate::flowlayout::{with_alpha, CalloutTitle, FlowFrame, MathShow, PageFlow, PlacedLine, Rect, Rgba, TableFrag, MARKER_GAP};

/// A link's look unless its text picks a colour: this blue, underlined.
pub const LINK_COLOR: Rgba = [100, 160, 255, 255];
/// Code block and chip backgrounds: a translucent grey, legible on light and dark paper.
pub const CODE_BG: Rgba = [128, 128, 128, 42];
pub const CHIP_BG: Rgba = [128, 128, 128, 56];
/// Chips behind a formula showing its source, and behind (and under) one that would not set.
pub const MATH_BG: Rgba = [88, 140, 216, 44];
pub const MATH_ERROR_BG: Rgba = [214, 74, 68, 52];
pub const MATH_ERROR_RULE: Rgba = [214, 74, 68, 190];
/// How far a code block's background reaches past its text.
pub const CODE_PAD: f64 = 6.0;
/// How far an inline chip reaches past its text.
pub const CHIP_PAD: f64 = 3.0;

/// A quote's bar: this wide, and for a plain quote the text colour toned down this far.
const QUOTE_BAR: f64 = 4.0;
const QUOTE_ALPHA: u8 = 90;
/// How much of a callout icon stands above its title's baseline.
const ICON_RISE: f64 = 0.9;
const BREAK_ALPHA: u8 = 110;
const BREAK_LINE: f64 = 1.5;
const BREAK_DASH: f64 = 8.0;
const BREAK_GAP: f64 = 6.0;
const BREAK_LABEL_PAD: f64 = 10.0;
/// A horizontal rule: a fraction of a line thick, in the text colour toned down.
const RULE_THICKNESS_PER_LINE: f64 = 10.0;
const RULE_ALPHA: u8 = 90;

/// What a filled rectangle is, for a renderer that wants to tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    Highlight,
    /// Behind inline code.
    CodeChip,
    /// Behind a run of code lines.
    CodeBlock,
    /// Behind a formula showing its source.
    MathChip,
    MathErrorChip,
    MathErrorRule,
    Underline,
    Strike,
    /// A horizontal rule paragraph.
    Rule,
    QuoteBar,
    TableHeader,
    TableBand,
    TableRule,
    /// A dash of a page break's mark (screen only).
    BreakDash,
}

/// Text to set: [text] in [font] from [x] on [baseline], in [color].
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphRun {
    pub text: String,
    pub x: f64,
    pub baseline: f64,
    pub font: FontSpec,
    pub color: Rgba,
}

/// One thing to draw.
#[derive(Debug, Clone, PartialEq)]
pub enum Prim {
    /// A filled rectangle.
    Rect { rect: Rect, color: Rgba, what: Fill },
    Text(GlyphRun),
    /// A filled circle.
    Bullet { cx: f64, cy: f64, radius: f64, color: Rgba },
    /// A box outlined [stroke] wide (centred on the rect's edge), and when checked filled inside
    /// with the box inset by a quarter of its width.
    Checkbox { rect: Rect, stroke: f64, checked: bool, color: Rgba },
    /// A callout's icon (the phone's `CalloutIcons`), drawn in a [size] square from (x, y).
    CalloutIcon { kind: Callout, x: f64, y: f64, size: f64, color: Rgba },
}

fn fill(out: &mut Vec<Prim>, rect: Rect, color: Rgba, what: Fill) {
    out.push(Prim::Rect { rect, color, what });
}

/// The primitives drawing page [page_index] of [frame], in draw order. With a [region] only what
/// reaches into it; [chrome] adds what only the screen shows, the page-break marks.
pub fn paint_page(frame: &FlowFrame, page_index: usize, region: Option<Rect>, chrome: bool) -> Vec<Prim> {
    let mut out = vec![];
    let Some(page) = frame.pages.get(page_index) else { return out };
    let (r_top, r_bottom) = region.map_or((f64::MIN, f64::MAX), |r| (r.y, r.bottom()));
    if chrome {
        for b in &page.breaks {
            let reach = b.font.point_size;
            if b.y >= r_top - reach && b.y <= r_bottom + reach {
                let color = with_alpha(frame.default_color, BREAK_ALPHA);
                let mut dashes = |from: f64, to: f64| {
                    let mut x = from;
                    while x < to {
                        fill(&mut out, Rect::new(x, b.y - BREAK_LINE / 2.0, BREAK_DASH.min(to - x), BREAK_LINE), color, Fill::BreakDash);
                        x += BREAK_DASH + BREAK_GAP;
                    }
                };
                dashes(b.left, b.label_x - BREAK_LABEL_PAD);
                dashes(b.label_x + b.label_w + BREAK_LABEL_PAD, b.right);
                out.push(Prim::Text(GlyphRun { text: b.label.clone(), x: b.label_x, baseline: b.baseline, font: b.font.clone(), color }));
            }
        }
    }
    for table in &page.tables {
        if table.bottom() < r_top || table.top() > r_bottom {
            continue;
        }
        table_fills(&mut out, table);
        table_rules(&mut out, table);
    }
    code_blocks(&mut out, frame, &page.lines, r_top, r_bottom);
    quote_bars(&mut out, frame, page);
    for t in &page.callouts {
        if t.bottom < r_top || t.top > r_bottom {
            continue;
        }
        callout_title(&mut out, frame, t);
    }
    for line in &page.lines {
        if line.bottom < r_top || line.top > r_bottom {
            continue;
        }
        paint_line(&mut out, frame, line);
    }
    out
}

/// One bar down each run of lines a quote or callout holds on this page, its title row included.
fn quote_bars(out: &mut Vec<Prim>, frame: &FlowFrame, page: &PageFlow) {
    let lines = &page.lines;
    let mut i = 0;
    while i < lines.len() {
        let id = lines[i].quote_id;
        if id < 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < lines.len() && lines[j + 1].quote_id == id {
            j += 1;
        }
        let title = page.callouts.iter().find(|t| t.quote_id == id);
        let top = lines[i].top.min(title.map_or(lines[i].top, |t| t.top));
        let color = match lines[i].callout {
            None => with_alpha(frame.default_color, QUOTE_ALPHA),
            Some(kind) => callout_color(kind, frame),
        };
        fill(out, Rect::new(lines[i].quote_bar, top, QUOTE_BAR, lines[j].bottom - top), color, Fill::QuoteBar);
        i = j + 1;
    }
}

/// A callout's icon and title, in its colour.
fn callout_title(out: &mut Vec<Prim>, frame: &FlowFrame, t: &CalloutTitle) {
    let color = callout_color(t.kind, frame);
    let s = t.icon_size;
    out.push(Prim::CalloutIcon { kind: t.kind, x: t.x, y: t.baseline - s * ICON_RISE, size: s, color });
    out.push(Prim::Text(GlyphRun { text: t.label.clone(), x: t.label_x, baseline: t.baseline, font: t.font.clone(), color }));
}

/// GitHub's alert colours, the darker set on light paper and the lighter on dark, told apart by
/// the text colour the frame resolved: light text means dark paper.
pub fn callout_color(kind: Callout, frame: &FlowFrame) -> Rgba {
    let c = frame.default_color;
    let dark_paper = 0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64 > 128.0;
    let (dark, light) = match kind {
        Callout::Note => ([68, 147, 248, 255], [9, 105, 218, 255]),
        Callout::Tip => ([63, 185, 80, 255], [26, 127, 55, 255]),
        Callout::Important => ([171, 125, 248, 255], [130, 80, 223, 255]),
        Callout::Warning => ([210, 153, 34, 255], [154, 103, 0, 255]),
        Callout::Caution => ([248, 81, 73, 255], [209, 36, 47, 255]),
    };
    if dark_paper {
        dark
    } else {
        light
    }
}

/// One background per run of code lines, not per line: abutting translucent rects leave seams.
fn code_blocks(out: &mut Vec<Prim>, frame: &FlowFrame, lines: &[PlacedLine], r_top: f64, r_bottom: f64) {
    let mut i = 0;
    while i < lines.len() {
        if !lines[i].code_line {
            i += 1;
            continue;
        }
        let top = lines[i].top;
        let (mut left, mut right) = (lines[i].code_left, lines[i].code_right);
        while i + 1 < lines.len() && lines[i + 1].code_line {
            i += 1;
            left = left.min(lines[i].code_left);
            right = right.max(lines[i].code_right);
        }
        let bottom = lines[i].bottom;
        if bottom >= r_top && top <= r_bottom {
            fill(out, Rect::new(left - CODE_PAD, top, right - left + 2.0 * CODE_PAD, bottom - top), frame.code_bg.unwrap_or(CODE_BG), Fill::CodeBlock);
        }
        i += 1;
    }
}

/// The header row and banded rows (bands count from the first body row).
fn table_fills(out: &mut Vec<Prim>, t: &TableFrag) {
    let header = t.header_fill.is_some();
    for row in &t.rows {
        let body = row.row as i64 - i64::from(header);
        let (color, what) = if header && row.row == 0 {
            (t.header_fill, Fill::TableHeader)
        } else if body >= 0 && body % 2 == 1 {
            (t.band_fill, Fill::TableBand)
        } else {
            (None, Fill::TableBand)
        };
        if let Some(c) = color {
            fill(out, Rect::new(t.left(), row.top, t.right() - t.left(), row.bottom - row.top), c, what);
        }
    }
}

/// Rules as filled rects centred on the grid edges. Horizontals run the full width; verticals
/// stop short of them, so a translucent rule never doubles up at a crossing.
fn table_rules(out: &mut Vec<Prim>, t: &TableFrag) {
    if t.borders == Borders::None {
        return;
    }
    let w = t.line_width;
    let half = w / 2.0;
    let h = |out: &mut Vec<Prim>, y: f64| fill(out, Rect::new(t.left() - half, y - half, t.right() - t.left() + w, w), t.line_color, Fill::TableRule);
    let v = |out: &mut Vec<Prim>, x: f64| {
        let mut y = t.top() + half;
        for row in &t.rows {
            let end = row.bottom - half;
            if end > y {
                fill(out, Rect::new(x - half, y, w, end - y), t.line_color, Fill::TableRule);
            }
            y = row.bottom + half;
        }
    };
    h(out, t.top());
    match t.borders {
        Borders::Outer => {
            h(out, t.bottom());
            v(out, t.left());
            v(out, t.right());
        }
        Borders::Horizontal => {
            for row in &t.rows {
                h(out, row.bottom);
            }
        }
        _ => {
            for row in &t.rows {
                h(out, row.bottom);
            }
            for &x in &t.col_xs {
                v(out, x);
            }
        }
    }
}

fn paint_line(out: &mut Vec<Prim>, frame: &FlowFrame, line: &PlacedLine) {
    let height = line.height();
    for deco in &line.decos {
        if let Some(h) = deco.style.highlight {
            fill(out, Rect::new(deco.x0, line.top, deco.x1 - deco.x0, height), [h[0], h[1], h[2], 255], Fill::Highlight);
        }
        if deco.style.code && !line.code_line {
            fill(out, Rect::new(deco.x0 - CHIP_PAD, line.top, deco.x1 - deco.x0 + 2.0 * CHIP_PAD, height), frame.code_bg.unwrap_or(CHIP_BG), Fill::CodeChip);
        }
        // A formula showing its LaTeX: the chip tells it from text that lost its formula.
        if let Some(show) = deco.math {
            let (color, what) = if show == MathShow::Error { (MATH_ERROR_BG, Fill::MathErrorChip) } else { (MATH_BG, Fill::MathChip) };
            fill(out, Rect::new(deco.x0 - CHIP_PAD, line.top, deco.x1 - deco.x0 + 2.0 * CHIP_PAD, height), color, what);
        }
    }
    if let Some(m) = &line.marker {
        let color = frame.default_color;
        let ascent = line.baseline - line.top;
        match m.kind {
            ListKind::Bullet => {
                let radius = (ascent * 0.16).clamp(2.0, 6.0);
                out.push(Prim::Bullet { cx: m.rect.right() - MARKER_GAP - radius, cy: line.baseline - ascent * 0.32, radius, color });
            }
            ListKind::Ordered => {
                if let Some(text) = &m.text {
                    out.push(Prim::Text(GlyphRun { text: text.clone(), x: m.text_x, baseline: line.baseline, font: m.font.clone(), color }));
                }
            }
            ListKind::Check => {
                let side = (ascent * 0.85).clamp(8.0, 26.0);
                let rect = Rect::new(m.rect.right() - MARKER_GAP - side, line.baseline - side, side, side);
                out.push(Prim::Checkbox { rect, stroke: (side / 9.0).max(1.2), checked: m.checked, color });
            }
            ListKind::None => {}
        }
    }
    for seg in &line.segs {
        out.push(Prim::Text(GlyphRun { text: seg.text.clone(), x: seg.x, baseline: line.baseline, font: seg.font.clone(), color: ink_of(&seg.style, frame) }));
    }
    if line.rule {
        let t = (height / RULE_THICKNESS_PER_LINE).max(1.0);
        let mid = (line.top + line.bottom) / 2.0;
        fill(out, Rect::new(line.code_left, mid - t / 2.0, line.code_right - line.code_left, t), with_alpha(frame.default_color, RULE_ALPHA), Fill::Rule);
    }
    let ascent = line.baseline - line.top;
    let descent = line.bottom - line.baseline;
    let thickness = (height / 14.0).max(1.0);
    for deco in &line.decos {
        let color = ink_of(&deco.style, frame);
        let w = deco.x1 - deco.x0;
        if deco.style.underline || deco.style.link.is_some() {
            fill(out, Rect::new(deco.x0, line.baseline + descent * 0.35, w, thickness), color, Fill::Underline);
        }
        if deco.style.strike {
            fill(out, Rect::new(deco.x0, line.baseline - ascent * 0.30, w, thickness), color, Fill::Strike);
        }
        // LaTeX that would not set is ruled underneath, so it reads as broken from afar.
        if deco.math == Some(MathShow::Error) {
            fill(out, Rect::new(deco.x0 - CHIP_PAD, line.bottom - thickness, w + 2.0 * CHIP_PAD, thickness), MATH_ERROR_RULE, Fill::MathErrorRule);
        }
    }
}

/// What [style]'s text draws in: its own colour, else a link's, else the flow's.
pub fn ink_of(style: &CharStyle, frame: &FlowFrame) -> Rgba {
    match (style.color, &style.link) {
        (Some(c), _) => [c[0], c[1], c[2], 255],
        (None, Some(_)) => LINK_COLOR,
        (None, None) => frame.default_color,
    }
}
