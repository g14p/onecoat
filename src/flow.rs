// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! The flow: a note's flowing rich text (paragraphs that run across all its pages inside the
//! margins, like an .odt body), kept in the `.xnote` bundle as `flow.xml`. A port of the xnotes
//! app's model (`core/text/TextFlow.kt`, `FlowTable.kt`) and of its reader and writer
//! (`format/FlowXml.kt`), so OneCoat reads what the phone writes and writes it byte for byte.
//!
//! The file speaks the ODF text vocabulary (text:p / text:span / text:list, fo:* properties in
//! automatic styles); what ODF has no slot for (list kind, checkbox, code language, indent level,
//! heading level, quotes and callouts, margins and defaults) rides `xnotes:*` attributes. Writing is
//! deterministic; reading is forgiving: elements and attributes are matched by local name whatever
//! their prefix, unknown ones are skipped (their text still read), and malformed XML leaves the
//! flow as it was. Colours are #rrggbb. Spaces and tabs are ODF-encoded (text:s, text:tab), so
//! code indentation survives readers that collapse whitespace. Tables are ODF tables, their look
//! on `xnotes:*` attributes of table:table.

/// The bundle entry holding the flow.
pub const ENTRY_NAME: &str = "flow.xml";

/// An opaque colour: red, green, blue.
pub type Rgb = [u8; 3];

/// The base text colour notes once always wrote (a near-white); read back as automatic.
pub const DEFAULT_COLOR: Rgb = [236, 236, 236];
pub const DEFAULT_SIZE_PT: f64 = 12.0;
pub const DEFAULT_MARGIN_MM: f64 = 20.0;
pub const MAX_INDENT: i32 = 6;
pub const MAX_HEADING: i32 = 6;
/// A table spanning the whole text column.
pub const FULL_WIDTH: f64 = 1.0;
/// A table never narrows below this fraction of the text column.
pub const MIN_TABLE_WIDTH: f64 = 0.1;
/// A column never narrows below this fraction of its table.
pub const MIN_FRACTION: f64 = 0.02;

/// Indent level to fo:margin-left millimetres, for ODF readers only.
const INDENT_MM_PER_LEVEL: f64 = 10.0;
/// Relative column widths are written as integer shares of this.
const REL_WIDTH_SCALE: f64 = 10000.0;
/// Repeated rows or columns in a foreign file are expanded at most this many times.
const MAX_REPEAT: i64 = 64;
/// Heading sizes over the base size, h1 to h6.
const HEADING_SCALE: [f64; 6] = [2.0, 1.75, 1.55, 1.4, 1.25, 1.1];

/// Paragraph alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

impl Align {
    pub const ALL: [Align; 4] = [Align::Left, Align::Center, Align::Right, Align::Justify];

    /// The stable token it is written as.
    pub fn id(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
            Align::Justify => "justify",
        }
    }

    /// From its token; anything unknown is the first (Left).
    pub fn from_id(id: Option<&str>) -> Align {
        Align::ALL.into_iter().find(|v| Some(v.id()) == id).unwrap_or(Align::Left)
    }
}

/// What kind of list item a paragraph is, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ListKind {
    #[default]
    None,
    Bullet,
    Ordered,
    Check,
}

impl ListKind {
    pub const ALL: [ListKind; 4] = [ListKind::None, ListKind::Bullet, ListKind::Ordered, ListKind::Check];

    /// The stable token it is written as.
    pub fn id(self) -> &'static str {
        match self {
            ListKind::None => "none",
            ListKind::Bullet => "bullet",
            ListKind::Ordered => "ordered",
            ListKind::Check => "check",
        }
    }

    /// From its token; anything unknown is the first (None).
    pub fn from_id(id: Option<&str>) -> ListKind {
        ListKind::ALL.into_iter().find(|v| Some(v.id()) == id).unwrap_or(ListKind::None)
    }
}

/// Which grid lines a table draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Borders {
    #[default]
    All,
    Outer,
    Horizontal,
    None,
}

impl Borders {
    pub const ALL: [Borders; 4] = [Borders::All, Borders::Outer, Borders::Horizontal, Borders::None];

    /// The stable token it is written as.
    pub fn id(self) -> &'static str {
        match self {
            Borders::All => "all",
            Borders::Outer => "outer",
            Borders::Horizontal => "horizontal",
            Borders::None => "none",
        }
    }

    /// From its token; anything unknown is the first (All).
    pub fn from_id(id: Option<&str>) -> Borders {
        Borders::ALL.into_iter().find(|v| Some(v.id()) == id).unwrap_or(Borders::All)
    }
}

/// A callout's kind: GitHub's five alerts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Callout {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl Callout {
    pub const ALL: [Callout; 5] = [Callout::Note, Callout::Tip, Callout::Important, Callout::Warning, Callout::Caution];

    pub fn id(self) -> &'static str {
        match self {
            Callout::Note => "note",
            Callout::Tip => "tip",
            Callout::Important => "important",
            Callout::Warning => "warning",
            Callout::Caution => "caution",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Callout::Note => "Note",
            Callout::Tip => "Tip",
            Callout::Important => "Important",
            Callout::Warning => "Warning",
            Callout::Caution => "Caution",
        }
    }

    /// From its token, in any letter case.
    pub fn from_id(id: Option<&str>) -> Option<Callout> {
        let id = id?;
        Callout::ALL.into_iter().find(|c| c.id().eq_ignore_ascii_case(id))
    }
}

/// A quote, or with a [kind](Quote::kind) a callout, that neighbouring paragraphs share: a
/// container is the longest run of neighbouring paragraphs with the same quote, so two callouts of
/// one kind side by side stay two (they have different ids).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Quote {
    pub id: u32,
    pub kind: Option<Callout>,
}

/// A run's character style. Unset fields follow the flow's defaults ([TextFlow::default_color],
/// [TextFlow::default_face]) and an unset size the paragraph's ([Paragraph::text_size_pt]); code
/// is drawn in [TextFlow::mono_face].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CharStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub color: Option<Rgb>,
    pub highlight: Option<Rgb>,
    pub size_pt: Option<f64>,
    pub face: Option<String>,
    /// The run's text is LaTeX, drawn as the formula it sets.
    pub math: bool,
    /// A formula set as display rather than inline.
    pub math_display: bool,
    /// The address this text links to.
    pub link: Option<String>,
}

/// A heading's own text: bold, its size left to the level.
pub fn heading_style() -> CharStyle {
    CharStyle { bold: true, ..Default::default() }
}

/// A stretch of same-styled text in a paragraph.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub text: String,
    pub style: CharStyle,
}

/// One paragraph of the flow (one line of a code block).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Paragraph {
    pub runs: Vec<Run>,
    pub align: Align,
    /// 0..=[MAX_INDENT].
    pub indent: i32,
    pub list: ListKind,
    pub checked: bool,
    /// A code line; "" is plain, unhighlighted code.
    pub code_lang: Option<String>,
    /// Cell text of [TextFlow::tables]\[this\].
    pub table: Option<usize>,
    /// The first paragraph of a table cell.
    pub cell_start: bool,
    /// 1..=[MAX_HEADING] marks a heading; 0 is body text.
    pub heading_level: i32,
    /// A horizontal rule: an empty line drawn as a hairline.
    pub rule: bool,
    /// A page break before this paragraph.
    pub break_before: bool,
    /// With [break_before](Paragraph::break_before), the page it starts on at the earliest.
    pub break_to_page: Option<i32>,
    /// The number an ordered item restarts its list at.
    pub list_start: Option<i32>,
    /// The quote or callout this paragraph sits in; code lines, rules and cells never do.
    pub quote: Option<Quote>,
}

impl Paragraph {
    pub fn plain_text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }

    pub fn len(&self) -> usize {
        self.runs.iter().map(|r| r.text.chars().count()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|r| r.text.is_empty())
    }

    /// The size text with none of its own sets at: the flow's base, scaled for a heading.
    pub fn text_size_pt(&self, flow: &TextFlow) -> f64 {
        if self.heading_level > 0 { heading_size_pt(self.heading_level, flow.default_size_pt) } else { flow.default_size_pt }
    }

    /// Every paragraph-level property at its default (runs not considered).
    pub fn is_default_style(&self) -> bool {
        self.align == Align::Left
            && self.indent == 0
            && self.list == ListKind::None
            && !self.checked
            && self.code_lang.is_none()
            && self.table.is_none()
            && self.heading_level == 0
            && !self.rule
            && !self.break_before
            && self.list_start.is_none()
            && self.quote.is_none()
    }
}

/// The size heading [level] sets at over [base_pt].
pub fn heading_size_pt(level: i32, base_pt: f64) -> f64 {
    base_pt * HEADING_SCALE[(level - 1).clamp(0, 5) as usize]
}

/// A table's look. Lengths in points; an unset colour follows the theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableStyle {
    pub padding_pt: f64,
    pub line_color: Option<Rgb>,
    pub line_width_pt: f64,
    pub borders: Borders,
    pub header_row: bool,
    pub banded: bool,
    pub tint: Option<Rgb>,
}

impl Default for TableStyle {
    fn default() -> Self {
        TableStyle { padding_pt: 4.0, line_color: None, line_width_pt: 0.75, borders: Borders::All, header_row: false, banded: false, tint: None }
    }
}

impl TableStyle {
    /// Its lengths clamped to the supported ranges.
    pub fn clamped(self) -> TableStyle {
        TableStyle { padding_pt: self.padding_pt.clamp(0.0, 24.0), line_width_pt: self.line_width_pt.clamp(0.25, 6.0), ..self }
    }
}

/// A table in the flow. Its cell text is ordinary paragraphs tagged with it, each cell opening on a
/// [Paragraph::cell_start] paragraph, cells in row-major order; the table holds only its geometry
/// and look.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowTable {
    /// Column widths as fractions of the table width (summing to 1).
    pub widths: Vec<f64>,
    /// Per-row minimum heights in points (0: as tall as the text).
    pub min_heights: Vec<f64>,
    pub style: TableStyle,
    /// The table's own width, a fraction of the text column.
    pub width: f64,
}

impl FlowTable {
    pub fn cols(&self) -> usize {
        self.widths.len()
    }

    pub fn min_height_pt(&self, row: usize) -> f64 {
        self.min_heights.get(row).copied().unwrap_or(0.0)
    }
}

/// [width] clamped to the supported range; anything unreadable is the full width.
pub fn clamp_table_width(width: f64) -> f64 {
    if width.is_finite() { width.clamp(MIN_TABLE_WIDTH, FULL_WIDTH) } else { FULL_WIDTH }
}

/// [widths] scaled to sum to 1 with none below [MIN_FRACTION]; valid widths come back as they are.
pub fn normalized_widths(widths: &[f64]) -> Vec<f64> {
    const EPS: f64 = 1e-9;
    if widths.is_empty() {
        return vec![];
    }
    let n = widths.len();
    let floor = MIN_FRACTION.min(1.0 / n as f64);
    if widths.iter().all(|w| w.is_finite() && *w >= floor - EPS) && (widths.iter().sum::<f64>() - 1.0).abs() < EPS {
        return widths.to_vec();
    }
    let mut w: Vec<f64> = widths.iter().map(|&v| if v.is_finite() && v > 0.0 { v } else { 0.0 }).collect();
    let total: f64 = w.iter().sum();
    w = if total <= 0.0 { vec![1.0 / n as f64; n] } else { w.iter().map(|v| v / total).collect() };
    for _ in 0..n {
        let low: Vec<bool> = w.iter().map(|&v| v < floor).collect();
        if !low.iter().any(|&l| l) {
            return w;
        }
        let spare = 1.0 - floor * low.iter().filter(|&&l| l).count() as f64;
        let rest: f64 = w.iter().zip(&low).filter(|(_, l)| !**l).map(|(v, _)| v).sum();
        w = w.iter().zip(&low).map(|(&v, &l)| if l { floor } else { v * spare / rest }).collect();
    }
    w
}

/// Page margins of the flow, millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub left_mm: f64,
    pub top_mm: f64,
    pub right_mm: f64,
    pub bottom_mm: f64,
}

impl Default for Margins {
    fn default() -> Self {
        Margins { left_mm: DEFAULT_MARGIN_MM, top_mm: DEFAULT_MARGIN_MM, right_mm: DEFAULT_MARGIN_MM, bottom_mm: DEFAULT_MARGIN_MM }
    }
}

/// A note's flowing rich text: its paragraphs, its tables, and the defaults paragraphs inherit.
#[derive(Debug, Clone, PartialEq)]
pub struct TextFlow {
    pub paragraphs: Vec<Paragraph>,
    /// The tables paragraphs point into ([Paragraph::table]).
    pub tables: Vec<FlowTable>,
    pub margins: Margins,
    /// A font face id: "sans", "serif", "mono", "hand" or a family name.
    pub default_face: String,
    pub default_size_pt: f64,
    /// An explicit base text colour; None follows the theme.
    pub default_color: Option<Rgb>,
    /// The face code is drawn in.
    pub mono_face: String,
}

impl Default for TextFlow {
    fn default() -> Self {
        TextFlow {
            paragraphs: vec![],
            tables: vec![],
            margins: Margins::default(),
            default_face: "sans".into(),
            default_size_pt: DEFAULT_SIZE_PT,
            default_color: None,
            mono_face: "mono".into(),
        }
    }
}

impl TextFlow {
    /// Nothing worth keeping: no text, no styled remnants.
    pub fn is_empty(&self) -> bool {
        self.paragraphs.is_empty() || (self.paragraphs.len() == 1 && self.paragraphs[0].is_empty() && self.paragraphs[0].is_default_style())
    }

    /// The whole flow as plain text, paragraphs joined by '\n'.
    pub fn plain_text(&self) -> String {
        self.paragraphs.iter().map(Paragraph::plain_text).collect::<Vec<_>>().join("\n")
    }
}

/// One table's paragraphs [first, last] in the flow, its cells in row-major order.
#[derive(Debug, Clone, PartialEq)]
pub struct TableBlock {
    /// Into [TextFlow::tables].
    pub table: usize,
    /// Which table of the flow, counting from 0.
    pub ordinal: usize,
    pub first: usize,
    pub last: usize,
    pub cols: usize,
    cell_first: Vec<usize>,
    cell_last: Vec<usize>,
}

impl TableBlock {
    pub fn cell_count(&self) -> usize {
        self.cell_first.len()
    }

    pub fn rows(&self) -> usize {
        self.cell_count().div_ceil(self.cols)
    }

    pub fn has_cell(&self, row: usize, col: usize) -> bool {
        col < self.cols && row * self.cols + col < self.cell_count()
    }

    pub fn cell_first_para(&self, row: usize, col: usize) -> usize {
        self.cell_first[row * self.cols + col]
    }

    pub fn cell_last_para(&self, row: usize, col: usize) -> usize {
        self.cell_last[row * self.cols + col]
    }
}

fn table_blocks_of(paragraphs: &[Paragraph], cols_of: impl Fn(usize) -> usize) -> Vec<TableBlock> {
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < paragraphs.len() {
        let Some(t) = paragraphs[i].table else {
            i += 1;
            continue;
        };
        let start = i;
        let (mut firsts, mut lasts) = (Vec::new(), Vec::new());
        while i < paragraphs.len() && paragraphs[i].table == Some(t) {
            if i == start || paragraphs[i].cell_start {
                if !firsts.is_empty() {
                    lasts.push(i - 1);
                }
                firsts.push(i);
            }
            i += 1;
        }
        lasts.push(i - 1);
        blocks.push(TableBlock { table: t, ordinal: blocks.len(), first: start, last: i - 1, cols: cols_of(t).max(1), cell_first: firsts, cell_last: lasts });
    }
    blocks
}

impl TextFlow {
    /// The table blocks of the flow: runs of neighbouring paragraphs of one table.
    pub fn table_blocks(&self) -> Vec<TableBlock> {
        table_blocks_of(&self.paragraphs, |t| self.tables.get(t).map_or(1, FlowTable::cols))
    }
}

/// Bring the flow's tables into shape (as the app does after reading): a body paragraph before
/// and after every table, the first paragraph of each opening a cell, the last row filled out,
/// no list, code, indent or checkbox in a cell, widths valid, one table per block. True when
/// anything changed.
pub fn normalize_tables(flow: &mut TextFlow) -> bool {
    if flow.paragraphs.iter().all(|p| p.table.is_none()) {
        return false;
    }
    let src = std::mem::take(&mut flow.paragraphs);
    let mut out: Vec<Paragraph> = Vec::with_capacity(src.len() + 4);
    let mut seen = vec![false; flow.tables.len()];
    let mut changed = false;
    let mut it = src.into_iter().peekable();
    while let Some(p) = it.next() {
        let Some(t0) = p.table.filter(|&t| t < flow.tables.len()) else {
            if p.table.is_some() {
                changed = true; // a dangling table reference: body text
            }
            out.push(Paragraph { table: None, cell_start: false, ..p });
            continue;
        };
        let mut block = vec![p];
        while it.peek().is_some_and(|q| q.table == Some(t0)) {
            block.extend(it.next());
        }
        let table = if seen[t0] {
            flow.tables.push(flow.tables[t0].clone());
            seen.push(true);
            changed = true;
            flow.tables.len() - 1
        } else {
            seen[t0] = true;
            t0
        };
        let tb = &mut flow.tables[table];
        if tb.widths.is_empty() {
            tb.widths = vec![1.0];
            changed = true;
        }
        let widths = normalized_widths(&tb.widths);
        if widths != tb.widths {
            tb.widths = widths;
            changed = true;
        }
        let width = clamp_table_width(tb.width);
        if width != tb.width {
            tb.width = width;
            changed = true;
        }
        if out.last().is_none_or(|q| q.table.is_some()) {
            out.push(Paragraph::default());
            changed = true;
        }
        let mut cells = 0;
        for (k, mut c) in block.into_iter().enumerate() {
            if c.table != Some(table) {
                c.table = Some(table);
                changed = true;
            }
            if k == 0 && !c.cell_start {
                c.cell_start = true;
                changed = true;
            }
            if c.cell_start {
                cells += 1;
            }
            if c.list != ListKind::None || c.code_lang.is_some() || c.indent != 0 || c.checked {
                c.list = ListKind::None;
                c.code_lang = None;
                c.indent = 0;
                c.checked = false;
                changed = true;
            }
            out.push(c);
        }
        let cols = flow.tables[table].cols();
        while cells % cols != 0 {
            out.push(Paragraph { table: Some(table), cell_start: true, ..Default::default() });
            cells += 1;
            changed = true;
        }
        let rows = cells / cols;
        let tb = &mut flow.tables[table];
        if tb.min_heights.len() != rows {
            tb.min_heights = (0..rows).map(|r| tb.min_heights.get(r).copied().unwrap_or(0.0)).collect();
            changed = true;
        }
        if it.peek().is_none_or(|q| q.table.is_some()) {
            out.push(Paragraph::default());
            changed = true;
        }
    }
    flow.paragraphs = out;
    changed
}

// --- write ---

/// What a paragraph's automatic style holds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ParaProps {
    align: Align,
    indent: i32,
    break_before: bool,
}

const PLAIN: ParaProps = ParaProps { align: Align::Left, indent: 0, break_before: false };

impl ParaProps {
    fn of(p: &Paragraph) -> ParaProps {
        ParaProps { align: p.align, indent: p.indent, break_before: p.break_before }
    }
}

/// Named styles in the order first met.
struct Named<T>(Vec<(T, String)>);

impl<T: PartialEq + Clone> Named<T> {
    fn get(&self, v: &T) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == v).map(|(_, n)| n.as_str())
    }

    fn add(&mut self, v: &T, prefix: &str) {
        if self.get(v).is_none() {
            let name = format!("{prefix}{}", self.0.len() + 1);
            self.0.push((v.clone(), name));
        }
    }
}

/// A double as Kotlin writes it ("20.0", "62.5", "1.0E7"), so the files match the phone's.
fn num(v: f64) -> String {
    if !v.is_finite() {
        return if v.is_nan() { "NaN".into() } else if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let a = v.abs();
    if a == 0.0 || (1e-3..1e7).contains(&a) {
        let s = format!("{v}");
        if s.contains('.') { s } else { format!("{s}.0") }
    } else {
        let s = format!("{v:e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = if m.contains('.') { m.to_string() } else { format!("{m}.0") };
        format!("{m}E{e}")
    }
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// Markup escaped and spaces and tabs ODF-encoded (lone interior spaces stay as they are).
fn encode_text(out: &mut String, text: &str) {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\t' => out.push_str("<text:tab/>"),
            ' ' => {
                let mut j = i;
                while j < chars.len() && chars[j] == ' ' {
                    j += 1;
                }
                let n = j - i;
                if i == 0 || j == chars.len() {
                    out.push_str(&format!("<text:s text:c=\"{n}\"/>"));
                } else if n == 1 {
                    out.push(' ');
                } else {
                    out.push_str(&format!(" <text:s text:c=\"{}\"/>", n - 1));
                }
                i = j;
                continue;
            }
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
        i += 1;
    }
}

/// The text style written for [style]: a heading's text spells out the size its level sets, for
/// older readers; a link is no style but the text:a around it.
fn written_style(flow: &TextFlow, para: &Paragraph, style: &CharStyle) -> CharStyle {
    let mut s = CharStyle { link: None, ..style.clone() };
    if para.heading_level > 0 && s.size_pt.is_none() {
        s.size_pt = Some(para.text_size_pt(flow));
    }
    s
}

/// The flow as `flow.xml`, exactly as the xnotes app writes it.
pub fn write(flow: &TextFlow) -> Vec<u8> {
    let mut chars = Named(vec![]);
    let mut paras = Named(vec![]);
    for p in &flow.paragraphs {
        let props = ParaProps::of(p);
        if props != PLAIN {
            paras.add(&props, "P");
        }
        for r in &p.runs {
            let s = written_style(flow, p, &r.style);
            if s != CharStyle::default() {
                chars.add(&s, "T");
            }
        }
    }
    let tables = flow.table_blocks();
    // Each quoted paragraph's container, numbered from 1 in order.
    let mut quotes = vec![None; flow.paragraphs.len()];
    let mut n = 0;
    for (i, p) in flow.paragraphs.iter().enumerate() {
        let Some(q) = p.quote else { continue };
        if i == 0 || flow.paragraphs[i - 1].quote != Some(q) {
            n += 1;
        }
        quotes[i] = Some(n);
    }
    let w = Writer { flow, chars: &chars, paras: &paras, quotes: &quotes };

    let mut o = String::new();
    o.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content");
    o.push_str(" xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\"");
    o.push_str(" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\"");
    if !tables.is_empty() {
        o.push_str(" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\"");
    }
    if flow.paragraphs.iter().any(|p| p.runs.iter().any(|r| r.style.link.is_some())) {
        o.push_str(" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
    }
    o.push_str(" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\"");
    o.push_str(" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\"");
    o.push_str(" xmlns:xnotes=\"urn:xnotes:flow:1.0\"");
    o.push_str(" office:version=\"1.2\"");
    let m = flow.margins;
    o.push_str(&format!(
        " xnotes:margin-left-mm=\"{}\" xnotes:margin-top-mm=\"{}\" xnotes:margin-right-mm=\"{}\" xnotes:margin-bottom-mm=\"{}\"",
        num(m.left_mm),
        num(m.top_mm),
        num(m.right_mm),
        num(m.bottom_mm)
    ));
    o.push_str(&format!(" xnotes:default-face=\"{}\"", escape_attr(&flow.default_face)));
    o.push_str(&format!(" xnotes:default-size-pt=\"{}\"", num(flow.default_size_pt)));
    if let Some(c) = flow.default_color {
        o.push_str(&format!(" xnotes:default-color=\"{}\"", hex(c)));
    }
    if flow.mono_face != "mono" {
        o.push_str(&format!(" xnotes:mono-face=\"{}\"", escape_attr(&flow.mono_face)));
    }
    o.push_str(">\n <office:automatic-styles>\n");
    for (s, name) in &chars.0 {
        text_style(&mut o, name, s);
    }
    for (p, name) in &paras.0 {
        o.push_str(&format!("  <style:style style:name=\"{name}\" style:family=\"paragraph\">\n   <style:paragraph-properties"));
        if p.align != Align::Left {
            o.push_str(&format!(" fo:text-align=\"{}\"", p.align.id()));
        }
        if p.indent != 0 {
            o.push_str(&format!(" fo:margin-left=\"{}mm\" xnotes:indent=\"{}\"", num(p.indent as f64 * INDENT_MM_PER_LEVEL), p.indent));
        }
        if p.break_before {
            o.push_str(" fo:break-before=\"page\"");
        }
        o.push_str("/>\n  </style:style>\n");
    }
    for b in &tables {
        w.table_styles(&mut o, b);
    }
    o.push_str(" </office:automatic-styles>\n <office:body>\n  <office:text>\n");
    let ps = &flow.paragraphs;
    let (mut i, mut next_table) = (0, 0);
    while i < ps.len() {
        if let Some(b) = tables.get(next_table).filter(|b| b.first == i) {
            w.table(&mut o, b);
            next_table += 1;
            i = b.last + 1;
            continue;
        }
        let kind = ps[i].list;
        if kind == ListKind::None {
            w.paragraph(&mut o, &ps[i], i, "   ");
            i += 1;
        } else {
            o.push_str(&format!("   <text:list xnotes:list=\"{}\">\n", kind.id()));
            while i < ps.len() && ps[i].list == kind {
                match ps[i].list_start {
                    None => o.push_str("    <text:list-item>\n"),
                    Some(s) => o.push_str(&format!("    <text:list-item text:start-value=\"{s}\">\n")),
                }
                w.paragraph(&mut o, &ps[i], i, "     ");
                o.push_str("    </text:list-item>\n");
                i += 1;
            }
            o.push_str("   </text:list>\n");
        }
    }
    o.push_str("  </office:text>\n </office:body>\n</office:document-content>\n");
    o.into_bytes()
}

fn text_style(o: &mut String, name: &str, s: &CharStyle) {
    o.push_str(&format!("  <style:style style:name=\"{name}\" style:family=\"text\">\n   <style:text-properties"));
    if s.bold {
        o.push_str(" fo:font-weight=\"bold\"");
    }
    if s.italic {
        o.push_str(" fo:font-style=\"italic\"");
    }
    if s.underline {
        o.push_str(" style:text-underline-style=\"solid\"");
    }
    if s.strike {
        o.push_str(" style:text-line-through-style=\"solid\"");
    }
    if s.code {
        o.push_str(" xnotes:code=\"true\"");
    }
    if s.math {
        o.push_str(" xnotes:math=\"true\"");
    }
    if s.math_display {
        o.push_str(" xnotes:math-display=\"true\"");
    }
    if let Some(f) = &s.face {
        o.push_str(&format!(" style:font-name=\"{}\"", escape_attr(f)));
    }
    if let Some(c) = s.color {
        o.push_str(&format!(" fo:color=\"{}\"", hex(c)));
    }
    if let Some(c) = s.highlight {
        o.push_str(&format!(" fo:background-color=\"{}\"", hex(c)));
    }
    if let Some(z) = s.size_pt {
        o.push_str(&format!(" fo:font-size=\"{}pt\"", num(z)));
    }
    o.push_str("/>\n  </style:style>\n");
}

struct Writer<'a> {
    flow: &'a TextFlow,
    chars: &'a Named<CharStyle>,
    paras: &'a Named<ParaProps>,
    quotes: &'a [Option<u32>],
}

impl Writer<'_> {
    fn table_styles(&self, o: &mut String, b: &TableBlock) {
        let name = format!("Table{}", b.ordinal + 1);
        let t = &self.flow.tables[b.table];
        if t.width < FULL_WIDTH {
            o.push_str(&format!("  <style:style style:name=\"{name}\" style:family=\"table\">\n"));
            o.push_str(&format!("   <style:table-properties style:rel-width=\"{}%\" table:align=\"left\"/>\n", num((t.width * 100.0 * 100.0).round() / 100.0)));
            o.push_str("  </style:style>\n");
        }
        for (c, w) in t.widths.iter().enumerate() {
            o.push_str(&format!("  <style:style style:name=\"{name}.C{}\" style:family=\"table-column\">\n", c + 1));
            o.push_str(&format!("   <style:table-column-properties style:rel-column-width=\"{}*\"/>\n", (w * REL_WIDTH_SCALE).round() as i64));
            o.push_str("  </style:style>\n");
        }
        for r in 0..b.rows() {
            let h = t.min_height_pt(r);
            if h <= 0.0 {
                continue;
            }
            o.push_str(&format!("  <style:style style:name=\"{name}.R{}\" style:family=\"table-row\">\n", r + 1));
            o.push_str(&format!("   <style:table-row-properties style:min-row-height=\"{}pt\"/>\n", num(h)));
            o.push_str("  </style:style>\n");
        }
    }

    fn table(&self, o: &mut String, b: &TableBlock) {
        let name = format!("Table{}", b.ordinal + 1);
        let t = &self.flow.tables[b.table];
        let st = &t.style;
        o.push_str(&format!("   <table:table table:name=\"{name}\""));
        if t.width < FULL_WIDTH {
            o.push_str(&format!(" table:style-name=\"{name}\""));
        }
        o.push_str(&format!(" xnotes:padding-pt=\"{}\" xnotes:line-width-pt=\"{}\" xnotes:borders=\"{}\"", num(st.padding_pt), num(st.line_width_pt), st.borders.id()));
        if let Some(c) = st.line_color {
            o.push_str(&format!(" xnotes:line-color=\"{}\"", hex(c)));
        }
        if st.header_row {
            o.push_str(" xnotes:header=\"true\"");
        }
        if st.banded {
            o.push_str(" xnotes:banded=\"true\"");
        }
        if let Some(c) = st.tint {
            o.push_str(&format!(" xnotes:tint=\"{}\"", hex(c)));
        }
        o.push_str(">\n");
        for c in 0..b.cols {
            o.push_str(&format!("    <table:table-column table:style-name=\"{name}.C{}\"/>\n", c + 1));
        }
        for r in 0..b.rows() {
            let header = st.header_row && r == 0;
            if header {
                o.push_str("    <table:table-header-rows>\n");
            }
            o.push_str("    <table:table-row");
            if t.min_height_pt(r) > 0.0 {
                o.push_str(&format!(" table:style-name=\"{name}.R{}\"", r + 1));
            }
            o.push_str(">\n");
            for c in 0..b.cols {
                o.push_str("     <table:table-cell office:value-type=\"string\">\n");
                if b.has_cell(r, c) {
                    for p in b.cell_first_para(r, c)..=b.cell_last_para(r, c) {
                        self.paragraph(o, &self.flow.paragraphs[p], p, "      ");
                    }
                } else {
                    o.push_str("      <text:p></text:p>\n");
                }
                o.push_str("     </table:table-cell>\n");
            }
            o.push_str("    </table:table-row>\n");
            if header {
                o.push_str("    </table:table-header-rows>\n");
            }
        }
        o.push_str("   </table:table>\n");
    }

    fn paragraph(&self, o: &mut String, para: &Paragraph, index: usize, pad: &str) {
        o.push_str(pad);
        o.push_str("<text:p");
        if let Some(n) = self.paras.get(&ParaProps::of(para)) {
            o.push_str(&format!(" text:style-name=\"{n}\""));
        }
        if para.list != ListKind::None {
            o.push_str(&format!(" xnotes:list=\"{}\"", para.list.id()));
        }
        if para.checked {
            o.push_str(" xnotes:checked=\"true\"");
        }
        if para.heading_level > 0 {
            o.push_str(&format!(" xnotes:heading=\"{}\"", para.heading_level));
        }
        if let Some(l) = &para.code_lang {
            o.push_str(&format!(" xnotes:code-lang=\"{}\"", escape_attr(l)));
        }
        if para.rule {
            o.push_str(" xnotes:rule=\"true\"");
        }
        if para.break_before {
            if let Some(pg) = para.break_to_page {
                o.push_str(&format!(" xnotes:break-page=\"{pg}\""));
            }
        }
        if let Some(Some(q)) = self.quotes.get(index) {
            o.push_str(&format!(" xnotes:quote=\"{q}\""));
        }
        if let Some(k) = para.quote.and_then(|q| q.kind) {
            o.push_str(&format!(" xnotes:callout=\"{}\"", k.id()));
        }
        o.push('>');
        // A link is ODF's own text:a around the spans it covers, however they are styled.
        let mut link: Option<&str> = None;
        for r in &para.runs {
            if r.style.link.as_deref() != link {
                if link.is_some() {
                    o.push_str("</text:a>");
                }
                link = r.style.link.as_deref();
                if let Some(l) = link {
                    o.push_str(&format!("<text:a xlink:type=\"simple\" xlink:href=\"{}\">", escape_attr(l)));
                }
            }
            match self.chars.get(&written_style(self.flow, para, &r.style)) {
                None => encode_text(o, &r.text),
                Some(n) => {
                    o.push_str(&format!("<text:span text:style-name=\"{n}\">"));
                    encode_text(o, &r.text);
                    o.push_str("</text:span>");
                }
            }
        }
        if link.is_some() {
            o.push_str("</text:a>");
        }
        o.push_str("</text:p>\n");
    }
}

// --- read ---

/// The flow in [bytes]; malformed XML gives an empty flow.
/// The elements (local names) OneCoat writes, and so reads back whole.
const KNOWN: [&str; 22] = [
    "document-content", "automatic-styles", "body", "text", "style", "paragraph-properties", "text-properties",
    "table-properties", "table-column-properties", "table-row-properties", "p", "span", "s", "tab", "a", "list",
    "list-item", "table", "table-column", "table-header-rows", "table-row", "table-cell",
];

/// The elements in [bytes] OneCoat does not write (local names, each once, in document order):
/// reading skips them, so writing the flow back would lose them. Such a flow is shown, never
/// rewritten (md/sync_concept.md §11). Nothing for XML that is not well-formed (it is not read).
pub fn foreign(bytes: &[u8]) -> Vec<String> {
    let Some(root) = xml::parse(bytes) else { return vec![] };
    let mut out: Vec<String> = vec![];
    fn walk(e: &xml::Element, out: &mut Vec<String>) {
        if !KNOWN.contains(&e.local()) && !out.iter().any(|n| n == e.local()) {
            out.push(e.local().to_string());
        }
        for c in e.elements() {
            walk(c, out);
        }
    }
    walk(&root, &mut out);
    out
}

pub fn read(bytes: &[u8]) -> TextFlow {
    let mut flow = TextFlow::default();
    read_into(&mut flow, bytes);
    flow
}

/// Fill [flow] from [bytes]. False (and [flow] untouched) when they are not well-formed XML.
pub fn read_into(flow: &mut TextFlow, bytes: &[u8]) -> bool {
    let Some(root) = xml::parse(bytes) else { return false };
    *flow = TextFlow::default();
    let num_at = |k: &str, d: f64| root.attr(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
    flow.margins = Margins {
        left_mm: num_at("margin-left-mm", DEFAULT_MARGIN_MM),
        top_mm: num_at("margin-top-mm", DEFAULT_MARGIN_MM),
        right_mm: num_at("margin-right-mm", DEFAULT_MARGIN_MM),
        bottom_mm: num_at("margin-bottom-mm", DEFAULT_MARGIN_MM),
    };
    if let Some(f) = root.attr("default-face") {
        flow.default_face = face_from_id(f);
    }
    flow.default_size_pt = num_at("default-size-pt", DEFAULT_SIZE_PT);
    // Older files always wrote the (then ignored) built-in near-white: read it as automatic.
    flow.default_color = parse_hex(root.attr("default-color")).filter(|c| *c != DEFAULT_COLOR);
    if let Some(f) = root.attr("mono-face") {
        flow.mono_face = face_from_id(f);
    }

    let mut st = Styles::default();
    for (_, el) in root.descendants("style") {
        let Some(name) = el.attr("name") else { continue };
        let first = |local: &str| el.descendants(local).into_iter().next().map(|(_, e)| e);
        match el.attr("family") {
            Some("text") => {
                if let Some(p) = first("text-properties") {
                    st.chars.push((name.into(), char_style(p)));
                }
            }
            Some("paragraph") => {
                if let Some(p) = first("paragraph-properties") {
                    st.paras.push((name.into(), para_props(p)));
                }
            }
            Some("table") => {
                if let Some(w) = first("table-properties").and_then(|p| parse_percent(p.attr("rel-width"))) {
                    st.table_widths.push((name.into(), w));
                }
            }
            Some("table-column") => {
                if let Some(w) = first("table-column-properties").and_then(|p| p.attr("rel-column-width")).and_then(|v| v.strip_suffix('*').unwrap_or(v).parse::<f64>().ok()) {
                    st.col_widths.push((name.into(), w));
                }
            }
            Some("table-row") => {
                if let Some(h) = first("table-row-properties").and_then(|p| parse_length_pt(p.attr("min-row-height"))) {
                    st.row_heights.push((name.into(), h));
                }
            }
            _ => {}
        }
    }
    let body = root.descendants("body").into_iter().next().map_or(&root, |(_, e)| e);
    let mut refs: Vec<Option<(String, Option<Callout>)>> = Vec::new();
    read_blocks(body, &st, flow, &mut refs);
    join_quotes(&mut flow.paragraphs, &refs);
    normalize_tables(flow);
    true
}

/// A face from its id; an empty one is the monospace face, as in the app.
fn face_from_id(id: &str) -> String {
    if id.is_empty() { "mono".into() } else { id.into() }
}

#[derive(Default)]
struct Styles {
    chars: Vec<(String, CharStyle)>,
    paras: Vec<(String, ParaProps)>,
    table_widths: Vec<(String, f64)>,
    col_widths: Vec<(String, f64)>,
    row_heights: Vec<(String, f64)>,
}

fn lookup<'a, T>(v: &'a [(String, T)], name: Option<&str>) -> Option<&'a T> {
    let name = name?;
    // Later definitions of a name win, as in a map filled in order.
    v.iter().rev().find(|(n, _)| n == name).map(|(_, t)| t)
}

/// Neighbouring paragraphs with one quote number share one container, of the kind the first names.
fn join_quotes(paras: &mut [Paragraph], refs: &[Option<(String, Option<Callout>)>]) {
    let mut id: Option<&str> = None;
    let mut quote: Option<Quote> = None;
    let mut next = 0;
    for (p, r) in paras.iter_mut().zip(refs) {
        let Some((rid, kind)) = r.as_ref().filter(|_| p.code_lang.is_none() && !p.rule && p.table.is_none()) else {
            id = None;
            quote = None;
            continue;
        };
        if Some(rid.as_str()) != id {
            id = Some(rid);
            next += 1;
            quote = Some(Quote { id: next, kind: *kind });
        }
        p.quote = quote;
    }
}

/// Paragraphs in document order (nested ones after their parent); tables become grids.
fn read_blocks(parent: &xml::Element, st: &Styles, flow: &mut TextFlow, refs: &mut Vec<Option<(String, Option<Callout>)>>) {
    for child in parent.elements() {
        match child.local() {
            "p" => {
                let para = paragraph(child, Some(parent), st);
                flow.paragraphs.push(para);
                refs.push(child.attr("quote").map(|q| (q.to_string(), Callout::from_id(child.attr("callout")))));
                read_blocks(child, st, flow, refs);
            }
            "table" => {
                let before = flow.paragraphs.len();
                read_table(child, st, flow);
                refs.resize(refs.len() + flow.paragraphs.len() - before, None);
            }
            _ => read_blocks(child, st, flow, refs),
        }
    }
}

fn repeats(e: &xml::Element, name: &str) -> usize {
    e.attr(name).and_then(|v| v.parse::<i64>().ok()).unwrap_or(1).clamp(1, MAX_REPEAT) as usize
}

fn read_table(el: &xml::Element, st: &Styles, flow: &mut TextFlow) {
    let mut widths: Vec<f64> = Vec::new();
    let mut rows: Vec<Vec<Vec<Paragraph>>> = Vec::new();
    let mut heights: Vec<f64> = Vec::new();
    fn collect(parent: &xml::Element, st: &Styles, widths: &mut Vec<f64>, rows: &mut Vec<Vec<Vec<Paragraph>>>, heights: &mut Vec<f64>) {
        for child in parent.elements() {
            match child.local() {
                "table-column" => {
                    let w = lookup(&st.col_widths, child.attr("style-name")).copied().unwrap_or(0.0);
                    widths.extend(std::iter::repeat_n(w, repeats(child, "number-columns-repeated")));
                }
                "table-row" => {
                    let mut cells: Vec<Vec<Paragraph>> = Vec::new();
                    for cell in child.elements().filter(|c| matches!(c.local(), "table-cell" | "covered-table-cell")) {
                        let mut paras: Vec<Paragraph> = cell.descendants("p").into_iter().map(|(parent, p)| paragraph(p, Some(parent), st)).collect();
                        if paras.is_empty() {
                            paras.push(Paragraph::default());
                        }
                        for _ in 0..repeats(cell, "number-columns-repeated") {
                            cells.push(paras.clone());
                        }
                    }
                    let h = lookup(&st.row_heights, child.attr("style-name")).copied().unwrap_or(0.0);
                    for _ in 0..repeats(child, "number-rows-repeated") {
                        rows.push(cells.clone());
                        heights.push(h);
                    }
                }
                _ => collect(child, st, widths, rows, heights),
            }
        }
    }
    collect(el, st, &mut widths, &mut rows, &mut heights);
    if rows.is_empty() {
        return;
    }
    let cols = widths.len().max(rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
    let header = match el.attr("header") {
        Some(v) => v == "true",
        None => !el.descendants("table-header-rows").is_empty(),
    };
    let d = TableStyle::default();
    let f = |k: &str, d: f64| el.attr(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
    let table = FlowTable {
        widths: if widths.len() == cols && widths.iter().all(|w| *w > 0.0) { normalized_widths(&widths) } else { vec![1.0 / cols as f64; cols] },
        min_heights: heights,
        style: TableStyle {
            padding_pt: f("padding-pt", d.padding_pt),
            line_color: parse_hex(el.attr("line-color")),
            line_width_pt: f("line-width-pt", d.line_width_pt),
            borders: Borders::from_id(el.attr("borders")),
            header_row: header,
            banded: el.attr("banded") == Some("true"),
            tint: parse_hex(el.attr("tint")),
        }
        .clamped(),
        width: clamp_table_width(lookup(&st.table_widths, el.attr("style-name")).copied().unwrap_or(FULL_WIDTH)),
    };
    let t = flow.tables.len();
    flow.tables.push(table);
    for row in rows {
        for c in 0..cols {
            let paras = row.get(c).cloned().unwrap_or_else(|| vec![Paragraph::default()]);
            for (i, mut p) in paras.into_iter().enumerate() {
                p.table = Some(t);
                p.cell_start = i == 0;
                flow.paragraphs.push(p);
            }
        }
    }
}

/// An ODF length ("12pt", "4.2mm", "0.5in", "1cm", "16px") in points.
fn parse_length_pt(s: Option<&str>) -> Option<f64> {
    let s = s?;
    let digits = s.trim_end_matches(|c: char| c.is_alphabetic());
    let unit = &s[digits.len()..];
    let v: f64 = digits.parse().ok()?;
    Some(match unit {
        "pt" | "" => v,
        "mm" => v * 72.0 / 25.4,
        "cm" => v * 72.0 / 2.54,
        "in" => v * 72.0,
        "px" => v * 0.75,
        _ => return None,
    })
}

/// An ODF percentage ("80%") as a fraction.
fn parse_percent(s: Option<&str>) -> Option<f64> {
    let s = s?.trim();
    s.strip_suffix('%').unwrap_or(s).parse::<f64>().ok().map(|v| v / 100.0)
}

fn parse_hex(s: Option<&str>) -> Option<Rgb> {
    let s = s?.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn char_style(p: &xml::Element) -> CharStyle {
    let on = |k: &str| p.attr(k) == Some("true");
    let line = |k: &str| p.attr(k).is_some_and(|v| v != "none");
    CharStyle {
        bold: p.attr("font-weight") == Some("bold"),
        italic: p.attr("font-style") == Some("italic"),
        underline: line("text-underline-style"),
        strike: line("text-line-through-style"),
        code: on("code"),
        math: on("math"),
        math_display: on("math-display"),
        color: parse_hex(p.attr("color")),
        highlight: parse_hex(p.attr("background-color")),
        size_pt: p.attr("font-size").and_then(|v| v.strip_suffix("pt").unwrap_or(v).parse().ok()),
        face: p.attr("font-name").filter(|f| !f.is_empty()).map(String::from),
        link: None,
    }
}

fn para_props(p: &xml::Element) -> ParaProps {
    let align = match p.attr("text-align") {
        Some("center") => Align::Center,
        Some("right" | "end") => Align::Right,
        Some("justify") => Align::Justify,
        _ => Align::Left,
    };
    let indent = p
        .attr("indent")
        .and_then(|v| v.parse::<i32>().ok())
        .or_else(|| p.attr("margin-left").and_then(|v| v.strip_suffix("mm").unwrap_or(v).parse::<f64>().ok()).map(|mm| (mm / INDENT_MM_PER_LEVEL) as i32))
        .unwrap_or(0);
    ParaProps { align, indent: indent.clamp(0, MAX_INDENT), break_before: p.attr("break-before") == Some("page") }
}

fn paragraph(p: &xml::Element, parent: Option<&xml::Element>, st: &Styles) -> Paragraph {
    let props = lookup(&st.paras, p.attr("style-name")).copied().unwrap_or(PLAIN);
    let list = ListKind::from_id(p.attr("list"));
    let mut para = Paragraph {
        align: props.align,
        indent: props.indent,
        list,
        checked: p.attr("checked") == Some("true"),
        code_lang: p.attr("code-lang").map(String::from),
        heading_level: p.attr("heading").and_then(|v| v.parse::<i32>().ok()).map_or(0, |h| h.clamp(0, MAX_HEADING)),
        rule: p.attr("rule") == Some("true"),
        break_before: props.break_before,
        break_to_page: if props.break_before { p.attr("break-page").and_then(|v| v.parse::<i32>().ok()).filter(|v| *v >= 0) } else { None },
        list_start: parent.filter(|e| e.local() == "list-item").and_then(|e| e.attr("start-value")).and_then(|v| v.parse().ok()),
        ..Default::default()
    };
    if list != ListKind::Ordered {
        para.list_start = None;
    }
    collect_runs(p, &CharStyle::default(), st, &mut para.runs);
    // The size written on a heading's text is for older readers; the level sizes it here.
    if para.heading_level > 0 {
        for r in &mut para.runs {
            r.style.size_pt = None;
        }
    }
    para.runs.retain(|r| !r.text.is_empty());
    let mut merged: Vec<Run> = Vec::with_capacity(para.runs.len());
    for r in para.runs.drain(..) {
        match merged.last_mut() {
            Some(last) if last.style == r.style => last.text.push_str(&r.text),
            _ => merged.push(r),
        }
    }
    para.runs = merged;
    para
}

fn push_text(out: &mut Vec<Run>, text: &str, style: &CharStyle) {
    if text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last) if last.style == *style => last.text.push_str(text),
        _ => out.push(Run { text: text.into(), style: style.clone() }),
    }
}

fn collect_runs(node: &xml::Element, style: &CharStyle, st: &Styles, out: &mut Vec<Run>) {
    for child in &node.children {
        match child {
            xml::Node::Text(t) => push_text(out, t, style),
            xml::Node::Element(e) => match e.local() {
                "span" => {
                    let s = lookup(&st.chars, e.attr("style-name")).map(|c| CharStyle { link: style.link.clone(), ..c.clone() }).unwrap_or_else(|| style.clone());
                    collect_runs(e, &s, st, out);
                }
                "a" => {
                    let link = e.attr("href").map(str::trim).filter(|h| !h.is_empty()).map(String::from);
                    collect_runs(e, &CharStyle { link, ..style.clone() }, st, out);
                }
                "s" => push_text(out, &" ".repeat(e.attr("c").and_then(|c| c.parse::<usize>().ok()).unwrap_or(1).min(100_000)), style),
                "tab" => push_text(out, "\t", style),
                _ => collect_runs(e, style, st, out),
            },
        }
    }
}

/// Just enough XML for flow files: elements, attributes, text, CDATA, character and the five
/// predefined entity references; comments, processing instructions and the doctype are skipped.
/// Anything not well-formed (unclosed or mismatched tags, a stray '<', no root) is refused.
mod xml {
    pub enum Node {
        Element(Element),
        Text(String),
    }

    pub struct Element {
        /// The qualified name, prefix and all.
        pub name: String,
        pub attrs: Vec<(String, String)>,
        pub children: Vec<Node>,
    }

    fn local(name: &str) -> &str {
        name.rsplit(':').next().unwrap_or(name)
    }

    impl Element {
        /// The name without its namespace prefix.
        pub fn local(&self) -> &str {
            local(&self.name)
        }

        /// The first attribute with local name [name], whatever its prefix.
        pub fn attr(&self, name: &str) -> Option<&str> {
            self.attrs.iter().find(|(k, _)| local(k) == name).map(|(_, v)| v.as_str())
        }

        pub fn elements(&self) -> impl Iterator<Item = &Element> {
            self.children.iter().filter_map(|c| match c {
                Node::Element(e) => Some(e),
                Node::Text(_) => None,
            })
        }

        /// Every element below with local name [name], in document order, each with its parent.
        pub fn descendants(&self, name: &str) -> Vec<(&Element, &Element)> {
            let mut out = Vec::new();
            fn walk<'a>(e: &'a Element, name: &str, out: &mut Vec<(&'a Element, &'a Element)>) {
                for c in e.elements() {
                    if c.local() == name {
                        out.push((e, c));
                    }
                    walk(c, name, out);
                }
            }
            walk(self, name, &mut out);
            out
        }
    }

    /// The document's root element, or None when [bytes] are not well-formed.
    pub fn parse(bytes: &[u8]) -> Option<Element> {
        let s = std::str::from_utf8(bytes).ok()?;
        let s = s.strip_prefix('\u{feff}').unwrap_or(s);
        let mut p = Parser { s, i: 0 };
        let mut root = None;
        loop {
            p.skip_space();
            if p.i >= s.len() {
                break;
            }
            if p.skip_misc()? {
                continue;
            }
            if !p.rest().starts_with('<') || root.is_some() {
                return None; // text outside the root, or a second root
            }
            root = Some(p.element(0)?);
        }
        root
    }

    struct Parser<'a> {
        s: &'a str,
        i: usize,
    }

    impl<'a> Parser<'a> {
        fn rest(&self) -> &'a str {
            &self.s[self.i..]
        }

        fn skip_space(&mut self) {
            let r = self.rest();
            self.i += r.len() - r.trim_start().len();
        }

        /// Skip a comment, processing instruction or doctype here: Some(true) when one was skipped.
        fn skip_misc(&mut self) -> Option<bool> {
            let end = if self.rest().starts_with("<!--") {
                "-->"
            } else if self.rest().starts_with("<?") {
                "?>"
            } else if self.rest().starts_with("<!DOCTYPE") {
                ">"
            } else {
                return Some(false);
            };
            let at = self.rest().find(end)?;
            self.i += at + end.len();
            Some(true)
        }

        fn name(&mut self) -> Option<String> {
            let r = self.rest();
            let n = r.find(|c: char| c.is_whitespace() || matches!(c, '/' | '>' | '=' | '<' | '"' | '\'')).unwrap_or(r.len());
            if n == 0 {
                return None;
            }
            self.i += n;
            Some(r[..n].to_string())
        }

        fn element(&mut self, depth: usize) -> Option<Element> {
            if depth > 256 {
                return None;
            }
            self.i += 1; // '<'
            let name = self.name()?;
            let mut attrs = Vec::new();
            loop {
                self.skip_space();
                let r = self.rest();
                if r.starts_with("/>") {
                    self.i += 2;
                    return Some(Element { name, attrs, children: vec![] });
                }
                if r.starts_with('>') {
                    self.i += 1;
                    break;
                }
                let key = self.name()?;
                self.skip_space();
                if !self.rest().starts_with('=') {
                    return None;
                }
                self.i += 1;
                self.skip_space();
                let q = self.rest().chars().next()?;
                if q != '"' && q != '\'' {
                    return None;
                }
                self.i += 1;
                let end = self.rest().find(q)?;
                let raw = &self.rest()[..end];
                if raw.contains('<') {
                    return None;
                }
                let value = unescape(raw)?;
                self.i += end + 1;
                attrs.push((key, value));
            }
            let mut children = Vec::new();
            loop {
                let r = self.rest();
                if r.is_empty() {
                    return None; // never closed
                }
                if let Some(after) = r.strip_prefix("</") {
                    let n = after.find('>')?;
                    if after[..n].trim_end() != name {
                        return None;
                    }
                    self.i += 2 + n + 1;
                    return Some(Element { name, attrs, children });
                }
                if let Some(after) = r.strip_prefix("<![CDATA[") {
                    let n = after.find("]]>")?;
                    push_text(&mut children, &after[..n]);
                    self.i += 9 + n + 3;
                    continue;
                }
                if r.starts_with("<!--") || r.starts_with("<?") {
                    self.skip_misc()?;
                    continue;
                }
                if r.starts_with('<') {
                    children.push(Node::Element(self.element(depth + 1)?));
                    continue;
                }
                let n = r.find('<').unwrap_or(r.len());
                push_text(&mut children, &unescape(&r[..n])?);
                self.i += n;
            }
        }
    }

    fn push_text(children: &mut Vec<Node>, t: &str) {
        if t.is_empty() {
            return;
        }
        if let Some(Node::Text(last)) = children.last_mut() {
            last.push_str(t);
        } else {
            children.push(Node::Text(t.to_string()));
        }
    }

    /// Entity and character references replaced; None for a malformed one.
    fn unescape(s: &str) -> Option<String> {
        if !s.contains('&') {
            return Some(s.to_string());
        }
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(at) = rest.find('&') {
            out.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            let end = after.find(';')?;
            let ent = &after[..end];
            let c = match ent {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let code = if let Some(h) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                        u32::from_str_radix(h, 16).ok()?
                    } else {
                        ent.strip_prefix('#')?.parse().ok()?
                    };
                    char::from_u32(code)?
                }
            };
            out.push(c);
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        Some(out)
    }
}
