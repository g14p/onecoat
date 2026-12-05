// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! The flow laid out onto a note's pages: a port of the xnotes app's `core/text/FlowLayout.kt`
//! and the frame it produces (`FlowFrame.kt`), so the desktop breaks lines, numbers lists, splits
//! pages and places every word where the phone does. Text is measured with the phone's own fonts
//! ([Fonts]); [paint_page] turns a laid-out page into drawable primitives.
//!
//! Everything is in page-local content px at the document dpi (150 on the phone), origin at the
//! page's top-left; character offsets are char indices into a paragraph's plain text. Layout is
//! pure: [layout] reads the flow and the page sizes and returns an immutable [FlowFrame].
//!
//! What the phone does that this does not: no typesetter sets formulas here, so a maths run is
//! shown as its LaTeX source on a chip, exactly as the phone shows one it cannot set; lines are
//! not cached between layouts; the table column fitter (the "magic wand") and the editing queries
//! (vertical caret moves, selections) are left to the editor.

use crate::flow::{
    clamp_table_width, normalized_widths, Align, Callout, CharStyle, ListKind, Margins, Paragraph, Rgb, TableBlock, TextFlow, MAX_INDENT,
};
pub use crate::flowfonts::{bundled_families, FontFile, FontSpec, Fonts, LineMetrics, POINTS_TO_PX};
pub use crate::flowpaint::*;

/// An opaque or translucent colour: red, green, blue, alpha.
pub type Rgba = [u8; 4];

/// The text colour when neither the flow nor the theme picks one.
pub const DEFAULT_TEXT_COLOR: Rgba = [236, 236, 236, 255];
/// Table lengths are points, set at this many content px each.
pub const PX_PER_PT: f64 = 150.0 / 72.0;
/// Indent step per level, content px at 150 dpi (about 8 mm).
pub const INDENT_STEP_PX: f64 = 48.0;
/// Gutter reserved left of list paragraphs for bullet, number and checkbox markers.
pub const MARKER_GUTTER_PX: f64 = 40.0;
/// Gap between a marker's right edge and the paragraph text.
pub const MARKER_GAP: f64 = 10.0;
/// Layout never wraps narrower than this, however extreme the margins.
pub const MIN_LINE_WIDTH: f64 = 20.0;
/// A content rect is never shorter than this, however extreme the margins.
pub const MIN_CONTENT_HEIGHT: f64 = 16.0;
/// A quote's text stands this far in from its bar's left edge.
pub const QUOTE_INSET_PX: f64 = 24.0;
pub const HEADER_ALPHA: u8 = 64;
pub const BAND_ALPHA: u8 = 26;
/// Tint when neither the table nor the theme names one.
pub const DEFAULT_TINT: Rgba = [90, 140, 255, 255];
/// Rule colour when neither the table nor the host names one.
pub const DEFAULT_RULE: Rgba = [128, 128, 128, 255];
pub const CARET_WIDTH: f64 = 2.0;
pub const CHECKBOX_HIT_PAD: f64 = 6.0;

/// A callout's icon is this much of its title's ascent, and stands this far from the title.
const ICON_PER_ASCENT: f64 = 1.0;
const ICON_GAP: f64 = 8.0;
/// Room below a callout's title row before its first line.
const TITLE_GAP: f64 = 4.0;
/// A page break's label sets this much smaller than the text.
const BREAK_LABEL_SCALE: f64 = 0.75;
const EPS: f64 = 0.01;
const EDGE_EPS: f64 = 0.5;

/// An axis-aligned rectangle: its top-left corner and its size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// Grown by [d] on every side (shrunk for a negative [d]).
    pub fn outset(&self, d: f64) -> Rect {
        Rect { x: self.x - d, y: self.y - d, w: self.w + 2.0 * d, h: self.h + 2.0 * d }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
}

/// Page dimensions handed to layout, content px at the document dpi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBox {
    pub width: f64,
    pub height: f64,
}

/// An opaque colour from the flow's model.
pub fn rgba(c: Rgb) -> Rgba {
    [c[0], c[1], c[2], 255]
}

/// [c] with its alpha replaced.
pub fn with_alpha(c: Rgba, a: u8) -> Rgba {
    [c[0], c[1], c[2], a]
}

/// The concrete font a run resolves to: style overrides over the flow defaults, a heading's
/// level sizing its text. Code is mono, and so is maths, whose source should not look like the
/// prose around it.
pub fn resolve_font(flow: &TextFlow, para: &Paragraph, style: &CharStyle) -> FontSpec {
    let face = if para.code_lang.is_some() || style.code || style.math { flow.mono_face.clone() } else { style.face.clone().unwrap_or_else(|| flow.default_face.clone()) };
    FontSpec { point_size: style.size_pt.unwrap_or_else(|| para.text_size_pt(flow)), face, bold: style.bold, italic: style.italic }
}

/// One wrapped line of a paragraph: characters [start_char, end_char) of its plain text.
/// Trailing spaces hang (they are inside the span but excluded from [width](BrokenLine::width));
/// [space_count](BrokenLine::space_count) is the interior spaces justify stretches;
/// [hard_broken](BrokenLine::hard_broken) lines (broken mid-word) never justify.
#[derive(Debug, Clone, PartialEq)]
pub struct BrokenLine {
    pub start_char: usize,
    pub end_char: usize,
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    pub space_count: usize,
    pub hard_broken: bool,
}

impl BrokenLine {
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

/// How a maths run is shown: as its formula, as a box held for a formula still being set, as its
/// LaTeX because the caret is in it, or as LaTeX the typesetter refused. Without a typesetter
/// every formula is shown as [Source](MathShow::Source).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathShow {
    Formula,
    Pending,
    Source,
    Error,
}

/// A syntax-highlight colour over characters [start, end) of a code paragraph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodeSpan {
    pub start: usize,
    pub end: usize,
    pub color: Rgb,
}

/// A drawable fragment: [text](Seg::text) starts at page-local [x](Seg::x) on the line's
/// baseline, and at paragraph-local character [start](Seg::start).
#[derive(Debug, Clone, PartialEq)]
pub struct Seg {
    pub text: String,
    pub x: f64,
    pub font: FontSpec,
    pub style: CharStyle,
    pub start: usize,
    /// The paragraph-local character just past this fragment.
    pub end: usize,
}

/// A decorated span of one line (underline, strike, highlight, inline-code chip, link), page-local
/// x0..x1. [math](Deco::math) set means a formula showing its source, which gets a chip of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Deco {
    pub x0: f64,
    pub x1: f64,
    pub font: FontSpec,
    pub style: CharStyle,
    pub math: Option<MathShow>,
}

/// The bullet, number or checkbox of a list paragraph's first line; [rect](Marker::rect) is the
/// gutter box. An ordered item carries its measured label, drawn at
/// [text_x](Marker::text_x) on the line's baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub kind: ListKind,
    pub checked: bool,
    pub ordinal: i32,
    pub rect: Rect,
    pub text: Option<String>,
    pub text_x: f64,
    pub font: FontSpec,
}

/// One laid-out line: chars [start_char, end_char) of paragraph [para_index], placed at
/// page-local coordinates. [xs](PlacedLine::xs) holds every character boundary's x (justify
/// already distributed), so caret mapping and hit testing are exact lookups.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedLine {
    pub para_index: usize,
    pub start_char: usize,
    pub end_char: usize,
    pub top: f64,
    pub baseline: f64,
    pub bottom: f64,
    pub xs: Vec<f64>,
    pub segs: Vec<Seg>,
    pub decos: Vec<Deco>,
    pub marker: Option<Marker>,
    pub code_line: bool,
    pub code_left: f64,
    pub code_right: f64,
    /// The font of the line's first run, or the empty paragraph's.
    pub font: FontSpec,
    /// A horizontal rule, drawn across code_left..code_right.
    pub rule: bool,
    /// Which quote or callout of the flow this line sits in, counted in order, or -1.
    pub quote_id: i32,
    /// Where that container's bar stands.
    pub quote_bar: f64,
    /// The callout's kind, None for a plain quote.
    pub callout: Option<Callout>,
}

impl PlacedLine {
    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }

    /// The metrics holding this line open, or None when nothing is typed on it yet.
    pub fn held(&self) -> Option<LineMetrics> {
        (self.start_char < self.end_char).then_some(LineMetrics { ascent: self.baseline - self.top, descent: self.bottom - self.baseline })
    }

    /// Page-local x of the caret before paragraph-local character [offset], clamped to the line.
    pub fn caret_x(&self, offset: usize) -> f64 {
        let k = offset.saturating_sub(self.start_char).min(self.xs.len() - 1);
        self.xs[k]
    }

    /// The paragraph-local offset whose boundary is nearest page-local [x].
    pub fn offset_at(&self, x: f64) -> usize {
        let mut best = 0;
        let mut best_d = f64::MAX;
        for (k, &bx) in self.xs.iter().enumerate() {
            let d = (x - bx).abs();
            if d < best_d {
                best_d = d;
                best = k;
            }
        }
        self.start_char + best
    }
}

/// One row of a table placed on a page; a row split across pages has a slice on each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowFrag {
    pub row: usize,
    pub top: f64,
    pub bottom: f64,
}

/// The part of a table laid onto one page: column edges, the row slices there, and the look with
/// its colours resolved. [table](TableFrag::table) indexes [TextFlow::tables].
#[derive(Debug, Clone, PartialEq)]
pub struct TableFrag {
    pub table: usize,
    pub ordinal: usize,
    pub col_xs: Vec<f64>,
    pub rows: Vec<RowFrag>,
    pub line_color: Rgba,
    pub line_width: f64,
    pub borders: crate::flow::Borders,
    pub header_fill: Option<Rgba>,
    pub band_fill: Option<Rgba>,
}

impl TableFrag {
    pub fn left(&self) -> f64 {
        self.col_xs[0]
    }

    pub fn right(&self) -> f64 {
        *self.col_xs.last().unwrap_or(&0.0)
    }

    pub fn top(&self) -> f64 {
        self.rows.first().map_or(0.0, |r| r.top)
    }

    pub fn bottom(&self) -> f64 {
        self.rows.last().map_or(0.0, |r| r.bottom)
    }

    pub fn rect(&self) -> Rect {
        Rect::new(self.left(), self.top(), self.right() - self.left(), self.bottom() - self.top())
    }

    /// The column under page-local [x], clamped to the table.
    pub fn col_at(&self, x: f64) -> usize {
        let n = self.col_xs.len() - 1;
        (0..n).find(|&c| x < self.col_xs[c + 1]).unwrap_or(n.saturating_sub(1))
    }
}

/// Where a page break sits, for the screen only: a dashed line centred on [y](BreakMark::y) from
/// left to right, broken around its label, set at label_x on baseline in font.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakMark {
    pub y: f64,
    pub left: f64,
    pub right: f64,
    pub label: String,
    pub label_x: f64,
    pub label_w: f64,
    pub baseline: f64,
    pub font: FontSpec,
}

/// A callout's title row above its first line: the kind's icon in an icon_size square at x, then
/// the label in font on baseline. quote_id ties it to its lines, para is the paragraph it heads.
#[derive(Debug, Clone, PartialEq)]
pub struct CalloutTitle {
    pub quote_id: i32,
    pub kind: Callout,
    pub para: usize,
    pub top: f64,
    pub bottom: f64,
    pub x: f64,
    pub baseline: f64,
    pub icon_size: f64,
    pub label: String,
    pub label_x: f64,
    pub font: FontSpec,
}

/// The flow laid onto one page: its content rect, lines, table slices, page breaks and callout
/// titles.
#[derive(Debug, Clone, PartialEq)]
pub struct PageFlow {
    pub content_rect: Rect,
    pub lines: Vec<PlacedLine>,
    pub tables: Vec<TableFrag>,
    pub breaks: Vec<BreakMark>,
    pub callouts: Vec<CalloutTitle>,
}

/// What a text-tool tap landed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowHit {
    Caret { para: usize, offset: usize },
    Checkbox { para: usize },
    /// Below the end of the flow: the tap asks for empty lines to be filled in.
    BeyondEnd,
}

/// What the host lends layout: where the flow starts and stops, the theme's colours, and the
/// labels it shows, so they can follow the theme and be translated.
pub struct LayoutOptions {
    /// Layout stops past this page, for a caller painting only that far.
    pub through_page: usize,
    /// The page the flow starts on (past a note's cover).
    pub first_page: usize,
    /// The box a page added now would get; text past the last page measures on it.
    pub added_page: Option<PageBox>,
    /// Text colour when the flow sets no default.
    pub auto_color: Option<Rgba>,
    /// Tints a table's header and bands unless the table picks a colour.
    pub accent_color: Option<Rgba>,
    /// The grey of a table's rules unless the table picks a colour.
    pub rule_color: Option<Rgba>,
    /// The code theme's block background (None: a neutral grey).
    pub code_background: Option<Rgba>,
    pub page_break_label: String,
    pub callout_label: fn(Callout) -> String,
    /// Syntax-highlight colours of a code paragraph (by index), start-sorted, or None.
    #[allow(clippy::type_complexity)]
    pub code_spans: Option<Box<dyn Fn(usize, &Paragraph) -> Option<Vec<CodeSpan>> + Send + Sync>>,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        LayoutOptions {
            through_page: usize::MAX,
            first_page: 0,
            added_page: None,
            auto_color: None,
            accent_color: None,
            rule_color: None,
            code_background: None,
            page_break_label: "Page break".into(),
            callout_label: |c| c.title().to_string(),
            code_spans: None,
        }
    }
}

// --- per-paragraph measurement ---

/// Advances and per-run fonts and metrics for one paragraph.
struct Shape {
    text: Vec<char>,
    adv: Vec<f64>,
    run_ends: Vec<usize>,
    run_metrics: Vec<LineMetrics>,
    run_fonts: Vec<FontSpec>,
    empty_font: FontSpec,
    empty_metrics: LineMetrics,
    math_show: Vec<Option<MathShow>>,
}

/// [bold] forces bold on every run (a table's header row).
fn shape_of(fonts: &Fonts, flow: &TextFlow, para: &Paragraph, bold: bool) -> Shape {
    let mut text = Vec::new();
    let mut adv = Vec::new();
    let mut run_ends = Vec::with_capacity(para.runs.len());
    let mut run_metrics = Vec::with_capacity(para.runs.len());
    let mut run_fonts = Vec::with_capacity(para.runs.len());
    let mut math_show = Vec::with_capacity(para.runs.len());
    for run in &para.runs {
        let style = if bold { CharStyle { bold: true, ..run.style.clone() } } else { run.style.clone() };
        let font = resolve_font(flow, para, &style);
        // No typesetter here: a formula shows its LaTeX, measured as the text it is.
        math_show.push(run.style.math.then_some(MathShow::Source));
        text.extend(run.text.chars());
        adv.extend(fonts.advances(&run.text, &font));
        run_metrics.push(fonts.metrics(&font));
        run_ends.push(text.len());
        run_fonts.push(font);
    }
    // An empty heading still stands as tall as the text it is waiting for.
    let mut empty_style = if para.heading_level > 0 { crate::flow::heading_style() } else { CharStyle::default() };
    empty_style.bold |= bold;
    let empty_font = resolve_font(flow, para, &empty_style);
    let empty_metrics = fonts.metrics(&empty_font);
    Shape { text, adv, run_ends, run_metrics, run_fonts, empty_font, empty_metrics, math_show }
}

// --- line breaking ---

/// Greedy word wrap of [para] at [avail_width]: break opportunities sit after space runs; a word
/// wider than the line hard-breaks per character (always placing at least one so layout
/// progresses). [from_char] re-breaks a paragraph's remainder when it continues onto a page of
/// another width.
pub fn break_lines(fonts: &Fonts, flow: &TextFlow, para: &Paragraph, avail_width: f64, from_char: usize, bold: bool) -> Vec<BrokenLine> {
    break_shape(&shape_of(fonts, flow, para, bold), avail_width.max(MIN_LINE_WIDTH), from_char)
}

fn break_shape(shape: &Shape, avail: f64, from_char: usize) -> Vec<BrokenLine> {
    let text = &shape.text;
    let len = text.len();
    let start0 = from_char.min(len);
    if start0 >= len {
        return vec![line_of(shape, start0, len, 0.0, 0, false)];
    }
    let mut out = Vec::new();
    let mut i = start0;
    while i < len {
        let mut w = 0.0;
        let mut w_at_last_content = 0.0;
        let mut spaces_before_last_content = 0;
        let mut spaces_seen = 0;
        let mut last_break: Option<usize> = None;
        let mut last_break_width = 0.0;
        let mut last_break_spaces = 0;
        let mut j = i;
        let mut emitted = false;
        while j < len {
            let c = text[j];
            let a = shape.adv[j];
            if c == ' ' {
                // Spaces hang: they widen the running total but never overflow a line.
                spaces_seen += 1;
                w += a;
                j += 1;
                continue;
            }
            // A non-space after spaces marks a break opportunity at its start.
            if j > i && text[j - 1] == ' ' {
                last_break = Some(j);
                last_break_width = w_at_last_content;
                last_break_spaces = spaces_before_last_content;
            }
            if w + a > avail && j > i {
                match last_break {
                    Some(b) if b > i => {
                        out.push(line_of(shape, i, b, last_break_width, last_break_spaces, false));
                        i = b;
                    }
                    _ => {
                        out.push(line_of(shape, i, j, w, spaces_seen, true));
                        i = j;
                    }
                }
                emitted = true;
                break;
            }
            w += a;
            w_at_last_content = w;
            spaces_before_last_content = spaces_seen;
            j += 1;
        }
        if !emitted {
            out.push(line_of(shape, i, len, w_at_last_content, spaces_before_last_content, false));
            i = len;
        }
    }
    out
}

fn line_of(shape: &Shape, start: usize, end: usize, width: f64, space_count: usize, hard_broken: bool) -> BrokenLine {
    let (mut ascent, mut descent) = (0.0f64, 0.0f64);
    if start < end {
        let mut run_start = 0;
        for (r, &run_end) in shape.run_ends.iter().enumerate() {
            if run_end > start && run_start < end {
                let m = shape.run_metrics[r];
                ascent = ascent.max(m.ascent);
                descent = descent.max(m.descent);
            }
            run_start = run_end;
        }
    }
    if start >= end || (ascent == 0.0 && descent == 0.0) {
        ascent = shape.empty_metrics.ascent;
        descent = shape.empty_metrics.descent;
    }
    BrokenLine { start_char: start, end_char: end, width, ascent, descent, space_count, hard_broken }
}

// --- pagination ---

/// The empty-line slot height at the flow's default font (for filling in empty lines).
pub fn default_slot_height(flow: &TextFlow, fonts: &Fonts) -> f64 {
    fonts.metrics(&FontSpec::new(flow.default_size_pt, &flow.default_face, false, false)).height()
}

/// The content rect of a page [b]: the page inside the flow's margins, never narrower than
/// [MIN_LINE_WIDTH] nor shorter than [MIN_CONTENT_HEIGHT].
pub fn content_rect_of(b: PageBox, m: &Margins, dpi: u32) -> Rect {
    let px = |mm: f64| mm / 25.4 * dpi as f64;
    let (l, t, r, bm) = (px(m.left_mm), px(m.top_mm), px(m.right_mm), px(m.bottom_mm));
    let (mut left, mut w) = (l, b.width - l - r);
    if w < MIN_LINE_WIDTH {
        w = MIN_LINE_WIDTH.min(b.width);
        left = ((b.width - w) / 2.0).max(0.0);
    }
    let (mut top, mut h) = (t, b.height - t - bm);
    if h < MIN_CONTENT_HEIGHT {
        h = MIN_CONTENT_HEIGHT.min(b.height);
        top = ((b.height - h) / 2.0).max(0.0);
    }
    Rect::new(left, top, w, h)
}

struct Ctx<'a> {
    fonts: &'a Fonts,
    flow: &'a TextFlow,
    opts: &'a LayoutOptions,
    rects: Vec<Rect>,
    spare: Rect,
    pages: Vec<PageFlow>,
}

impl Ctx<'_> {
    fn rect_at(&self, p: usize) -> Rect {
        self.rects.get(p).copied().unwrap_or(self.spare)
    }

    fn add_line(&mut self, page: usize, line: PlacedLine) {
        if let Some(p) = self.pages.get_mut(page) {
            p.lines.push(line);
        }
    }
}

/// Lay the whole flow onto [page_boxes]: break each paragraph at its page's content width, fill
/// pages top to bottom, re-break a paragraph's remainder when it continues onto a page of another
/// width, and count how many pages the tail overflowed past the real ones (measured on
/// [LayoutOptions::added_page], else the last page). [dpi] turns the flow's margins into px.
pub fn layout(flow: &TextFlow, page_boxes: &[PageBox], dpi: u32, fonts: &Fonts, opts: &LayoutOptions) -> FlowFrame {
    let default_color = flow.default_color.map(rgba).or(opts.auto_color).unwrap_or(DEFAULT_TEXT_COLOR);
    let tables = flow.table_blocks();
    let mut table_of = vec![None; flow.paragraphs.len()];
    for (b, block) in tables.iter().enumerate() {
        table_of[block.first..=block.last].fill(Some(b));
    }
    let mut frame = FlowFrame { pages: vec![], extra_pages_needed: 0, default_color, code_bg: opts.code_background, first_page: 0, tables, table_of };
    if page_boxes.is_empty() {
        return frame;
    }
    let rects: Vec<Rect> = page_boxes.iter().map(|b| content_rect_of(*b, &flow.margins, dpi)).collect();
    let spare = opts.added_page.map_or(rects[rects.len() - 1], |b| content_rect_of(b, &flow.margins, dpi));
    let pages = rects.iter().map(|r| PageFlow { content_rect: *r, lines: vec![], tables: vec![], breaks: vec![], callouts: vec![] }).collect();
    let mut cx = Ctx { fonts, flow, opts, rects, spare, pages };
    let last_page = page_boxes.len() - 1;
    let mut quote_id = -1;
    let mut page = opts.first_page.min(last_page);
    let mut y = cx.rects[page].y;
    // Numbering counts per indent level, so a nested list or a paragraph continuing an item does
    // not restart the list it sits in; anything at a level ends the lists at and below it there.
    let mut counters = [0i32; MAX_INDENT as usize + 1];
    let mut skip_to = 0;
    for (para_index, para) in flow.paragraphs.iter().enumerate() {
        if page > opts.through_page {
            break;
        }
        if para_index < skip_to {
            continue;
        }
        if let Some(b) = frame.table_of[para_index] {
            let block = &frame.tables[b];
            let mut cur = Cursor { page, y };
            layout_table(&mut cx, block, &mut cur);
            page = cur.page;
            y = cur.y;
            counters = [0; MAX_INDENT as usize + 1];
            skip_to = block.last + 1;
            continue;
        }
        if para.break_before {
            let here = cx.rect_at(page);
            // Already at the top of a page, the break has nothing to push: its mark goes in the
            // margin above, so it can still be seen and taken out.
            let below = y > here.y + EPS;
            let mark = break_mark(&cx, here, y, below);
            if let Some(p) = cx.pages.get_mut(page) {
                p.breaks.push(mark);
            }
            if below {
                page += 1;
                y = cx.rect_at(page).y;
            }
            // A break to a page further on skips the pages between; one already passed is a plain break.
            if let Some(to) = para.break_to_page.filter(|&t| t >= 0).map(|t| t as usize) {
                if to > page && to <= last_page {
                    page = to;
                    y = cx.rects[page].y;
                }
            }
            if page > opts.through_page {
                break;
            }
        }
        let quote = para.quote;
        if let Some(q) = quote {
            let prev = para_index.checked_sub(1).and_then(|i| flow.paragraphs[i].quote);
            if prev != Some(q) {
                quote_id += 1;
                if let Some(kind) = q.kind {
                    // The title keeps with the first line under it, as a heading would.
                    let font = FontSpec::new(flow.default_size_pt, &flow.default_face, true, false);
                    let m = fonts.metrics(&font);
                    let title_h = m.height() + TITLE_GAP;
                    let mut here = cx.rect_at(page);
                    let first = break_lines(fonts, flow, para, (here.w - indent_of(para)).max(MIN_LINE_WIDTH), 0, false);
                    if y + title_h + first[0].height() > here.bottom() + EPS && y > here.y + EPS {
                        page += 1;
                        here = cx.rect_at(page);
                        y = here.y;
                    }
                    if page > opts.through_page {
                        break;
                    }
                    let x = here.x + QUOTE_INSET_PX;
                    let icon = m.ascent * ICON_PER_ASCENT;
                    let title = CalloutTitle {
                        quote_id,
                        kind,
                        para: para_index,
                        top: y,
                        bottom: y + title_h,
                        x,
                        baseline: y + m.ascent,
                        icon_size: icon,
                        label: (opts.callout_label)(kind),
                        label_x: x + icon + ICON_GAP,
                        font,
                    };
                    if let Some(p) = cx.pages.get_mut(page) {
                        p.callouts.push(title);
                    }
                    y += title_h;
                }
            }
        }
        let level = para.indent.clamp(0, MAX_INDENT) as usize;
        let ordinal = if para.list == ListKind::Ordered {
            counters[level] = para.list_start.unwrap_or(counters[level] + 1);
            counters[level + 1..].fill(0);
            counters[level]
        } else {
            counters[level..].fill(0);
            0
        };
        let indent_px = indent_of(para);
        let shape = shape_of(fonts, flow, para, false);
        let mut rect = cx.rect_at(page);
        let mut avail = (rect.w - indent_px).max(MIN_LINE_WIDTH);
        let mut lines = break_shape(&shape, avail, 0);
        let mut li = 0;
        let mut first_line = true;
        while li < lines.len() {
            let bl = lines[li].clone();
            if y + bl.height() > rect.bottom() + EPS && y > rect.y + EPS {
                page += 1;
                rect = cx.rect_at(page);
                y = rect.y;
                let width_now = (rect.w - indent_px).max(MIN_LINE_WIDTH);
                if width_now != avail {
                    avail = width_now;
                    lines = break_shape(&shape, avail, bl.start_char);
                    li = 0;
                    continue;
                }
            }
            let placed = place_line(
                &cx,
                para,
                para_index,
                &shape,
                &bl,
                rect,
                indent_px,
                avail,
                y,
                LineSpot { last_of_para: li + 1 == lines.len(), first_of_para: first_line && bl.start_char == 0, ordinal, quote_id: if quote.is_some() { quote_id } else { -1 } },
            );
            cx.add_line(page, placed);
            y += bl.height();
            first_line = false;
            li += 1;
        }
    }
    frame.extra_pages_needed = page.saturating_sub(last_page);
    frame.first_page = opts.first_page.min(last_page);
    frame.pages = cx.pages;
    frame
}

/// How far [para]'s text stands in from the column: its quote's bar, its indent and its marker.
fn indent_of(para: &Paragraph) -> f64 {
    (if para.quote.is_some() { QUOTE_INSET_PX } else { 0.0 }) + para.indent as f64 * INDENT_STEP_PX + if para.list != ListKind::None { MARKER_GUTTER_PX } else { 0.0 }
}

/// The mark for a break whose page's text ends at [y]: just [below] it, or else just above it.
fn break_mark(cx: &Ctx, rect: Rect, y: f64, below: bool) -> BreakMark {
    let font = FontSpec::new(cx.flow.default_size_pt * BREAK_LABEL_SCALE, &cx.flow.default_face, false, false);
    let m = cx.fonts.metrics(&font);
    let centre = if below { y + m.height() / 2.0 } else { y - m.height() / 2.0 };
    let label = cx.opts.page_break_label.clone();
    let w: f64 = cx.fonts.advances(&label, &font).iter().sum();
    let x = rect.x + (rect.w - w) / 2.0;
    BreakMark { y: centre, left: rect.x, right: rect.right(), label, label_x: x, label_w: w, baseline: centre + (m.ascent - m.descent) / 2.0, font }
}

struct Cursor {
    page: usize,
    y: f64,
}

/// One wrapped line of a cell: [bl] of paragraph [para].
struct CellLine {
    para: usize,
    bl: BrokenLine,
    first_of_para: bool,
    last_of_para: bool,
}

/// A table being laid out: the page rect and column edges it is on, and the rows placed there.
struct TableRun<'b> {
    block: &'b TableBlock,
    widths: Vec<f64>,
    frac: f64,
    pad: f64,
    rect: Rect,
    col_xs: Vec<f64>,
    rows_here: Vec<RowFrag>,
    frag: TableFrag,
}

impl TableRun<'_> {
    fn flush(&mut self, cx: &mut Ctx, page: usize) {
        if self.rows_here.is_empty() {
            return;
        }
        let rows = std::mem::take(&mut self.rows_here);
        if let Some(p) = cx.pages.get_mut(page) {
            p.tables.push(TableFrag { col_xs: self.col_xs.clone(), rows, ..self.frag.clone() });
        }
    }

    fn new_page(&mut self, cx: &mut Ctx, cur: &mut Cursor) {
        self.flush(cx, cur.page);
        cur.page += 1;
        self.rect = cx.rect_at(cur.page);
        cur.y = self.rect.y;
        self.col_xs = col_edges(self.rect, &self.widths, self.frac);
    }

    fn inner_w(&self, c: usize) -> f64 {
        (self.col_xs[c + 1] - self.col_xs[c] - 2.0 * self.pad).max(MIN_LINE_WIDTH)
    }

    fn cell_lines(&self, cx: &Ctx, row: usize, col: usize, bold: bool, from: Option<(usize, usize)>) -> Vec<CellLine> {
        let b = self.block;
        if !b.has_cell(row, col) {
            return vec![];
        }
        let mut out = vec![];
        let first = b.cell_first_para(row, col).max(from.map_or(0, |f| f.0));
        for p in first..=b.cell_last_para(row, col) {
            let para = &cx.flow.paragraphs[p];
            let from_char = match from {
                Some((fp, fc)) if fp == p => fc,
                _ => 0,
            };
            let broken = break_lines(cx.fonts, cx.flow, para, self.inner_w(col), from_char, bold);
            let n = broken.len();
            for (k, bl) in broken.into_iter().enumerate() {
                out.push(CellLine { para: p, first_of_para: k == 0 && bl.start_char == 0, last_of_para: k + 1 == n, bl });
            }
        }
        out
    }

    fn contents(&self, cx: &Ctx, row: usize, bold: bool) -> Vec<Vec<CellLine>> {
        (0..self.block.cols).map(|c| self.cell_lines(cx, row, c, bold, None)).collect()
    }

    fn place(&self, cx: &mut Ctx, page: usize, line: &CellLine, col: usize, y: f64, bold: bool) {
        let para = &cx.flow.paragraphs[line.para];
        let rect = Rect::new(self.col_xs[col] + self.pad, y, self.inner_w(col), line.bl.height());
        let shape = shape_of(cx.fonts, cx.flow, para, bold);
        let spot = LineSpot { last_of_para: line.last_of_para, first_of_para: line.first_of_para, ordinal: 0, quote_id: -1 };
        let placed = place_line(cx, para, line.para, &shape, &line.bl, rect, 0.0, rect.w, y, spot);
        cx.add_line(page, placed);
    }
}

/// Lay [block] out as a grid from the cursor: rows stack down the page and move whole to the next
/// page when they do not fit; only a row taller than a whole page splits, each cell continuing
/// line by line. The table takes its own fraction of each page's content width from the left
/// edge, and the columns their fractions of that.
fn layout_table(cx: &mut Ctx, block: &TableBlock, cur: &mut Cursor) {
    let flow = cx.flow;
    let table = &flow.tables[block.table];
    let style = table.style;
    let pad = style.padding_pt * PX_PER_PT;
    let line_w = style.line_width_pt * PX_PER_PT;
    let cols = block.cols;
    let widths = Some(normalized_widths(&table.widths)).filter(|w| w.len() == cols).unwrap_or_else(|| vec![1.0 / cols as f64; cols]);
    let frac = clamp_table_width(table.width);
    let tint = style.tint.map(rgba).or(cx.opts.accent_color).unwrap_or(DEFAULT_TINT);
    let rect = cx.rect_at(cur.page);
    let col_xs = col_edges(rect, &widths, frac);
    let frag = TableFrag {
        table: block.table,
        ordinal: block.ordinal,
        col_xs: vec![],
        rows: vec![],
        line_color: style.line_color.map(rgba).or(cx.opts.rule_color).unwrap_or(DEFAULT_RULE),
        line_width: line_w,
        borders: style.borders,
        header_fill: style.header_row.then(|| with_alpha(tint, HEADER_ALPHA)),
        band_fill: style.banded.then(|| with_alpha(tint, BAND_ALPHA)),
    };
    let mut t = TableRun { block, widths, frac, pad, rect, col_xs, rows_here: vec![], frag };

    // Half the rule above and below keeps the border off the neighbouring lines.
    cur.y += line_w / 2.0;
    for row in 0..block.rows() {
        let bold = style.header_row && row == 0;
        let min_h = table.min_height_pt(row) * PX_PER_PT;
        let height_of = |content: &[Vec<CellLine>]| min_h.max(content.iter().map(|cell| cell.iter().map(|l| l.bl.height()).sum::<f64>()).fold(f64::MIN, f64::max) + 2.0 * pad);
        let mut content = t.contents(cx, row, bold);
        let mut row_h = height_of(&content);
        if cur.y + row_h > t.rect.bottom() + EPS && cur.y > t.rect.y + line_w + EPS {
            let old_w = t.rect.w;
            t.new_page(cx, cur);
            if t.rect.w != old_w {
                content = t.contents(cx, row, bold);
                row_h = height_of(&content);
            }
        }
        if cur.y + row_h <= t.rect.bottom() + EPS {
            for (c, lines) in content.iter().enumerate() {
                let mut y = cur.y + pad;
                for line in lines {
                    t.place(cx, cur.page, line, c, y, bold);
                    y += line.bl.height();
                }
            }
            t.rows_here.push(RowFrag { row, top: cur.y, bottom: cur.y + row_h });
            cur.y += row_h;
            continue;
        }
        // Taller than a whole page: split it, every cell continuing where it stopped.
        let mut next = vec![0usize; cols];
        loop {
            let mut used: f64 = 0.0;
            for c in 0..cols {
                let mut y = cur.y + pad;
                let lines = &content[c];
                while next[c] < lines.len() {
                    let h = lines[next[c]].bl.height();
                    if y + h > t.rect.bottom() - pad + EPS && y > cur.y + pad + EPS {
                        break;
                    }
                    t.place(cx, cur.page, &lines[next[c]], c, y, bold);
                    y += h;
                    next[c] += 1;
                }
                used = used.max(y - cur.y + pad);
            }
            if (0..cols).all(|c| next[c] >= content[c].len()) {
                let bottom = cur.y + used.max(min_h.min(t.rect.bottom() - cur.y));
                t.rows_here.push(RowFrag { row, top: cur.y, bottom });
                cur.y = bottom;
                break;
            }
            t.rows_here.push(RowFrag { row, top: cur.y, bottom: t.rect.bottom() });
            let old_w = t.rect.w;
            t.new_page(cx, cur);
            if t.rect.w != old_w {
                content = (0..cols)
                    .map(|c| match content[c].get(next[c]) {
                        Some(rest) => {
                            let from = (rest.para, rest.bl.start_char);
                            t.cell_lines(cx, row, c, bold, Some(from))
                        }
                        None => vec![],
                    })
                    .collect();
                next.fill(0);
            }
        }
    }
    t.flush(cx, cur.page);
    cur.y += line_w / 2.0;
}

fn col_edges(rect: Rect, widths: &[f64], frac: f64) -> Vec<f64> {
    let table_w = rect.w * frac;
    let mut xs = Vec::with_capacity(widths.len() + 1);
    xs.push(rect.x);
    let mut acc = 0.0;
    for w in &widths[..widths.len().saturating_sub(1)] {
        acc += w;
        xs.push(rect.x + table_w * acc);
    }
    xs.push(rect.x + table_w);
    xs
}

/// Where a line sits in its paragraph and list.
struct LineSpot {
    last_of_para: bool,
    first_of_para: bool,
    ordinal: i32,
    quote_id: i32,
}

#[allow(clippy::too_many_arguments)]
fn place_line(cx: &Ctx, para: &Paragraph, para_index: usize, shape: &Shape, bl: &BrokenLine, content: Rect, indent_px: f64, avail: f64, y: f64, spot: LineSpot) -> PlacedLine {
    let n = bl.end_char - bl.start_char;
    let justify = para.align == Align::Justify && !spot.last_of_para && !bl.hard_broken && bl.space_count > 0;
    let extra_per_space = if justify { ((avail - bl.width) / bl.space_count as f64).max(0.0) } else { 0.0 };
    let align_offset = match para.align {
        Align::Center => ((avail - bl.width) / 2.0).max(0.0),
        Align::Right => (avail - bl.width).max(0.0),
        _ => 0.0,
    };
    let left = content.x + indent_px + align_offset;
    let mut xs = vec![0.0; n + 1];
    xs[0] = left;
    let mut stretched = 0;
    for k in 0..n {
        let ci = bl.start_char + k;
        let mut a = shape.adv[ci];
        if extra_per_space > 0.0 && shape.text[ci] == ' ' && stretched < bl.space_count {
            a += extra_per_space;
            stretched += 1;
        }
        xs[k + 1] = xs[k] + a;
    }
    let x_at = |c: usize| xs[c - bl.start_char];
    let mut segs = vec![];
    let mut decos = vec![];
    let spans = match (&para.code_lang, &cx.opts.code_spans) {
        (Some(_), Some(f)) => f(para_index, para),
        _ => None,
    };
    let mut run_start = 0;
    for (r, run) in para.runs.iter().enumerate() {
        let run_end = shape.run_ends[r];
        let from = bl.start_char.max(run_start);
        let to = bl.end_char.min(run_end);
        if to > from {
            let font = &shape.run_fonts[r];
            let style = &run.style;
            if style.underline || style.strike || style.highlight.is_some() || style.code || style.link.is_some() {
                decos.push(Deco { x0: x_at(from), x1: x_at(to), font: font.clone(), style: style.clone(), math: None });
            }
            // A formula showing its source: chip it so it cannot read as prose.
            if let Some(show) = shape.math_show[r] {
                decos.push(Deco { x0: x_at(from), x1: x_at(to), font: font.clone(), style: style.clone(), math: Some(show) });
            }
            // Words draw one run fragment at a time; spaces are gaps the xs already carry.
            let mut s = from;
            while s < to {
                if shape.text[s] == ' ' {
                    s += 1;
                    continue;
                }
                let mut e = s;
                while e < to && shape.text[e] != ' ' {
                    e += 1;
                }
                match &spans {
                    None => segs.push(Seg { text: shape.text[s..e].iter().collect(), x: x_at(s), font: font.clone(), style: style.clone(), start: s, end: e }),
                    Some(spans) => emit_highlighted(shape, spans, s, e, &xs, bl.start_char, font, style, &mut segs),
                }
                s = e;
            }
        }
        run_start = run_end;
    }
    let marker = (spot.first_of_para && para.list != ListKind::None).then(|| {
        let gutter_left = content.x + if para.quote.is_some() { QUOTE_INSET_PX } else { 0.0 } + para.indent as f64 * INDENT_STEP_PX;
        let gutter = Rect::new(gutter_left, y, MARKER_GUTTER_PX, bl.height());
        let font = FontSpec::new(cx.flow.default_size_pt, &cx.flow.default_face, false, false);
        let (text, text_x) = if para.list == ListKind::Ordered {
            let label = format!("{}.", spot.ordinal);
            let w: f64 = cx.fonts.advances(&label, &font).iter().sum();
            (Some(label), gutter.right() - MARKER_GAP - w)
        } else {
            (None, 0.0)
        };
        Marker { kind: para.list, checked: para.checked, ordinal: spot.ordinal, rect: gutter, text, text_x, font }
    });
    PlacedLine {
        para_index,
        start_char: bl.start_char,
        end_char: bl.end_char,
        top: y,
        baseline: y + bl.ascent,
        bottom: y + bl.height(),
        xs,
        segs,
        decos,
        marker,
        code_line: para.code_lang.is_some(),
        code_left: content.x + indent_px,
        code_right: content.right(),
        font: line_font(shape, bl.start_char),
        rule: para.rule,
        quote_id: spot.quote_id,
        quote_bar: content.x,
        callout: para.quote.and_then(|q| q.kind),
    }
}

/// The font of the run holding character [at], or the empty paragraph's when there is none.
fn line_font(shape: &Shape, at: usize) -> FontSpec {
    if shape.text.is_empty() {
        return shape.empty_font.clone();
    }
    shape.run_ends.iter().position(|&e| at < e).map_or_else(|| shape.run_fonts.last().cloned().unwrap_or_else(|| shape.empty_font.clone()), |r| shape.run_fonts[r].clone())
}

/// One word's segments, split at highlight-span boundaries with their colours. Nested captures
/// colour innermost first (an escape inside its string), as tree-sitter nests highlights.
#[allow(clippy::too_many_arguments)]
fn emit_highlighted(shape: &Shape, spans: &[CodeSpan], from: usize, to: usize, xs: &[f64], bl_start: usize, font: &FontSpec, style: &CharStyle, segs: &mut Vec<Seg>) {
    let mut i = from;
    while i < to {
        let mut covering: Option<&CodeSpan> = None;
        let mut boundary = to;
        for s in spans {
            if s.start > i {
                boundary = boundary.min(s.start);
            } else if i < s.end {
                boundary = boundary.min(s.end);
                if covering.is_none_or(|c| s.start > c.start || (s.start == c.start && s.end < c.end)) {
                    covering = Some(s);
                }
            }
        }
        let st = match covering {
            Some(c) => CharStyle { color: Some(c.color), ..style.clone() },
            None => style.clone(),
        };
        segs.push(Seg { text: shape.text[i..boundary].iter().collect(), x: xs[i - bl_start], font: font.clone(), style: st, start: i, end: boundary });
        i = boundary;
    }
}

/// An immutable snapshot of the laid-out flow. Painters read only this, never the live model;
/// its queries answer caret and hit geometry. [extra_pages_needed](FlowFrame::extra_pages_needed)
/// is how many pages the text overflowed past the real ones.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowFrame {
    pub pages: Vec<PageFlow>,
    pub extra_pages_needed: usize,
    pub default_color: Rgba,
    /// Code chip background from the code theme; None is the painter's neutral grey.
    pub code_bg: Option<Rgba>,
    /// The page the flow starts on.
    pub first_page: usize,
    /// The flow's tables as laid out, by ordinal.
    pub tables: Vec<TableBlock>,
    table_of: Vec<Option<usize>>,
}

impl FlowFrame {
    /// Every placed line in document order, page index attached.
    pub fn lines(&self) -> impl Iterator<Item = (usize, &PlacedLine)> {
        self.pages.iter().enumerate().flat_map(|(pi, p)| p.lines.iter().map(move |l| (pi, l)))
    }

    pub fn is_empty(&self) -> bool {
        self.pages.iter().all(|p| p.lines.is_empty())
    }

    /// Whether paragraph [para] sits in a table.
    pub fn in_table(&self, para: usize) -> bool {
        self.table_of.get(para).is_some_and(Option::is_some)
    }

    /// The page slices of table block [ordinal], page index attached.
    pub fn table_frags(&self, ordinal: usize) -> Vec<(usize, &TableFrag)> {
        self.pages.iter().enumerate().flat_map(|(pi, p)| p.tables.iter().filter(move |t| t.ordinal == ordinal).map(move |t| (pi, t))).collect()
    }

    /// The page-local extent of the flow on [page_index] (padded for chips and markers), or None.
    pub fn page_flow_bounds(&self, page_index: usize) -> Option<Rect> {
        let page = self.pages.get(page_index)?;
        if page.lines.is_empty() {
            return None;
        }
        let mut top = page.lines.iter().map(|l| l.top).chain(page.callouts.iter().map(|c| c.top)).fold(f64::MAX, f64::min);
        let mut bottom = page.lines.iter().map(|l| l.bottom).fold(f64::MIN, f64::max);
        let mut pad = CODE_PAD;
        for t in &page.tables {
            top = top.min(t.top() - t.line_width);
            bottom = bottom.max(t.bottom() + t.line_width);
            pad = pad.max(t.line_width);
        }
        let mut left = page.content_rect.x - pad;
        let mut right = page.content_rect.right() + pad;
        for line in &page.lines {
            left = left.min(line.xs[0] - pad);
            right = right.max(line.xs[line.xs.len() - 1] + pad);
        }
        Some(Rect::new(left, top, right - left, bottom - top))
    }

    /// (page index, bottom y) of the last placed line, or None when nothing is placed.
    pub fn last_line_end(&self) -> Option<(usize, f64)> {
        self.pages.iter().enumerate().rev().find_map(|(pi, p)| p.lines.last().map(|l| (pi, l.bottom)))
    }

    /// The placed line a caret at ([para], [offset]) sits on; wrap boundaries resolve downward.
    pub fn placed_line_for(&self, para: usize, offset: usize) -> Option<(usize, &PlacedLine)> {
        let mut last = None;
        for (pi, line) in self.lines().filter(|(_, l)| l.para_index == para) {
            if offset >= line.start_char && offset < line.end_char {
                return Some((pi, line));
            }
            last = Some((pi, line));
        }
        last
    }

    /// Page index and page-local caret rect for ([para], [offset]), or None when not laid out.
    pub fn caret_rect(&self, para: usize, offset: usize) -> Option<(usize, Rect)> {
        let (pg, line) = self.placed_line_for(para, offset)?;
        Some((pg, Rect::new(line.caret_x(offset.min(line.end_char)), line.top, CARET_WIDTH, line.height())))
    }

    /// Resolve a text-tool tap at page-local ([x], [y]) on page [page_index].
    pub fn hit_test(&self, page_index: usize, x: f64, y: f64) -> FlowHit {
        let Some(end) = self.last_line_end() else { return FlowHit::BeyondEnd };
        if page_index > end.0 || (page_index == end.0 && y >= end.1) {
            return FlowHit::BeyondEnd;
        }
        let Some(page) = self.pages.get(page_index) else { return FlowHit::BeyondEnd };
        if page.lines.is_empty() {
            // A mid-flow page with no lines: land at the next placed line.
            return self.pages[page_index + 1..].iter().find_map(|p| p.lines.first()).map_or(FlowHit::BeyondEnd, |l| FlowHit::Caret { para: l.para_index, offset: l.start_char });
        }
        for line in &page.lines {
            if let Some(m) = &line.marker {
                if m.kind == ListKind::Check && m.rect.outset(CHECKBOX_HIT_PAD).contains(x, y) {
                    return FlowHit::Checkbox { para: line.para_index };
                }
            }
        }
        for frag in &page.tables {
            if y >= frag.top() && y <= frag.bottom() {
                return self.cell_caret_at(page, frag, x, y);
            }
        }
        let body: Vec<&PlacedLine> = page.lines.iter().filter(|l| page.tables.is_empty() || !self.in_table(l.para_index)).collect();
        let pool: Vec<&PlacedLine> = if body.is_empty() { page.lines.iter().collect() } else { body };
        let line = pool.iter().find(|l| y < l.bottom).unwrap_or(&pool[pool.len() - 1]);
        FlowHit::Caret { para: line.para_index, offset: line.offset_at(x) }
    }

    /// The caret nearest ([x], [y]) inside the cell of [frag] under it (x picks the column).
    fn cell_caret_at(&self, page: &PageFlow, frag: &TableFrag, x: f64, y: f64) -> FlowHit {
        let row_frag = frag.rows.iter().find(|r| y < r.bottom).unwrap_or(&frag.rows[frag.rows.len() - 1]);
        let b = &self.tables[frag.ordinal];
        let col = frag.col_at(x);
        if !b.has_cell(row_frag.row, col) {
            return FlowHit::Caret { para: b.first, offset: 0 };
        }
        let first = b.cell_first_para(row_frag.row, col);
        let last = b.cell_last_para(row_frag.row, col);
        let in_cell: Vec<&PlacedLine> =
            page.lines.iter().filter(|l| (first..=last).contains(&l.para_index) && l.top >= row_frag.top - EDGE_EPS && l.bottom <= row_frag.bottom + EDGE_EPS).collect();
        // The cell's text is on another page (a split row): its start is the nearest caret.
        let Some(&fallback) = in_cell.last() else { return FlowHit::Caret { para: first, offset: 0 } };
        let line = in_cell.iter().copied().find(|l| y < l.bottom).unwrap_or(fallback);
        FlowHit::Caret { para: line.para_index, offset: line.offset_at(x) }
    }

    /// The start or end of the visual line a caret at ([para], [offset]) sits on.
    pub fn line_edge(&self, para: usize, offset: usize, start: bool) -> Option<(usize, usize)> {
        let (_, line) = self.placed_line_for(para, offset)?;
        Some((line.para_index, if start { line.start_char } else { line.end_char }))
    }

    /// Where a press at ([x], [y]) on [page_index] lands in a table: the table (into
    /// [TextFlow::tables]), its row and column, or None.
    pub fn table_cell_at(&self, page_index: usize, x: f64, y: f64) -> Option<(usize, usize, usize)> {
        let page = self.pages.get(page_index)?;
        let frag = page.tables.iter().find(|t| y >= t.top() && y <= t.bottom() && x >= t.left() && x <= t.right())?;
        let row = frag.rows.iter().find(|r| y < r.bottom).unwrap_or(&frag.rows[frag.rows.len() - 1]);
        Some((frag.table, row.row, frag.col_at(x)))
    }

    /// The address of the link drawn at ([x], [y]) on [page_index], within [slop], or None.
    pub fn link_at(&self, page_index: usize, x: f64, y: f64, slop: f64) -> Option<&str> {
        let page = self.pages.get(page_index)?;
        for line in &page.lines {
            if y < line.top - slop || y > line.bottom + slop {
                continue;
            }
            for seg in &line.segs {
                if let Some(link) = &seg.style.link {
                    if x >= seg.x - slop && x <= line.caret_x(seg.end) + slop {
                        return Some(link);
                    }
                }
            }
        }
        None
    }

    /// How many empty lines of height [slot_h] must be appended so the caret can land on the line
    /// tapped at page-local [y] on [page_index] (walking through the pages between). Zero when the
    /// tap is not past the end of the flow.
    pub fn empty_lines_to_reach(&self, page_index: usize, y: f64, slot_h: f64) -> usize {
        if self.pages.is_empty() || slot_h <= 0.0 || page_index >= self.pages.len() {
            return 0;
        }
        let start = self.first_page.min(self.pages.len() - 1);
        let (end_page, end_y) = self.last_line_end().unwrap_or((start, self.pages[start].content_rect.y));
        if page_index < end_page || (page_index == end_page && y < end_y) {
            return 0;
        }
        let slots_in = |h: f64| ((h / slot_h).floor() as i64).max(1) as usize;
        if page_index == end_page {
            let want = ((y - end_y) / slot_h).floor() as usize + 1;
            return want.min(slots_in(self.pages[end_page].content_rect.bottom() - end_y));
        }
        let mut count = ((self.pages[end_page].content_rect.bottom() - end_y) / slot_h).floor().max(0.0) as usize;
        for p in end_page + 1..page_index {
            count += slots_in(self.pages[p].content_rect.h);
        }
        let rect = self.pages[page_index].content_rect;
        let want = ((y - rect.y).max(0.0) / slot_h).floor() as usize + 1;
        count + want.min(slots_in(rect.h))
    }
}
