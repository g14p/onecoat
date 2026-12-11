//! Typing into the flow: the caret and selection, what keys do, the phone's small rules for
//! lists and headings, and formatting the selection. The window feeds it clicks and keys and
//! lays the flow out again after each change; nothing here draws.

use crate::flow::{Align, CharStyle, ListKind, Paragraph, TextFlow, MAX_INDENT};
use crate::flowedit::{self as ed, ordered, FlowPos};
use crate::flowfonts::Fonts;
use crate::flowrules::{EditRules, LineScope};
use crate::flowlayout::{default_slot_height, resolve_font, FlowFrame, FlowHit, PlacedLine, Rect, INDENT_STEP_PX};

/// What a key asks of the caret or the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    /// The start or end of the line shown.
    Home,
    End,
    /// The start or end of the flow.
    Top,
    Bottom,
    Backspace,
    Delete,
    WordBackspace,
    WordDelete,
    /// Ctrl+U and Ctrl+K: delete back to the start, or on to the end, of the
    /// line shown; at that edge already, a Backspace or Delete.
    LineBackspace,
    LineDelete,
    Enter,
    /// Tab and Shift+Tab: indent a list item or line one level more or less.
    Indent,
    Outdent,
}

/// A spot clicked in empty space (past a line's end, in an empty line, below the text): what
/// writing there takes, written only once something is typed (INTENTIONS 41).
#[derive(Debug, Clone, PartialEq)]
struct Gap {
    /// Empty lines to add after the flow's end first.
    lines: usize,
    /// The paragraph indent the (empty) line takes.
    indent: Option<i32>,
    /// Spaces before the caret.
    spaces: usize,
    /// Spaces after the caret: an indent split at a click keeps the text where it was.
    after: usize,
    /// Tabs in the white space around the caret become spaces (as wide on the phone).
    detab: bool,
    /// Where the caret shows meanwhile: page and page-local rect.
    page: usize,
    rect: Rect,
    column: Column,
}

/// A column to write on in: a click's spot, or the caret's for Shift+Enter.
#[derive(Debug, Clone, PartialEq)]
struct Column {
    para: usize,
    /// Page-local x of the column.
    x: f64,
    /// Where the paragraph's text would start with no indent.
    base_left: f64,
    /// A space's width there, in [style].
    space: f64,
    style: CharStyle,
    /// Set by Shift+Enter: the next line starts in this column.
    shift: bool,
}

/// The flow being typed into: a working copy of it, the caret, and where a selection started.
#[derive(Debug, Clone)]
pub struct FlowTyping {
    pub flow: TextFlow,
    pub caret: FlowPos,
    /// The other end of the selection (the caret itself when nothing is selected).
    pub anchor: FlowPos,
    /// A style picked with nothing selected, for the next text typed.
    pub pending: Option<CharStyle>,
    /// The x the caret keeps to while moving up and down.
    goal_x: Option<f64>,
    /// The text changed since the last time it was taken ([take_changed]).
    changed: bool,
    /// A spot clicked in empty space, not written yet.
    gap: Option<Gap>,
    /// The column a click started writing in, kept on Enter.
    column: Option<Column>,
    /// The editing rules ([crate::flowrules]).
    pub rules: EditRules,
}

impl FlowTyping {
    pub fn new(flow: TextFlow) -> FlowTyping {
        FlowTyping { flow, caret: FlowPos::default(), anchor: FlowPos::default(), pending: None, goal_x: None, changed: false, gap: None, column: None, rules: EditRules::default() }
    }

    /// Whether the text or its formatting changed since asked last.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Notes a change made to `flow` from outside.
    pub fn mark_changed(&mut self) {
        self.changed = true;
    }

    /// The selection in order, or None when nothing is selected.
    pub fn selection(&self) -> Option<(FlowPos, FlowPos)> {
        (self.caret != self.anchor).then(|| ordered(self.anchor, self.caret))
    }

    pub fn selected_text(&self) -> String {
        self.selection().map_or(String::new(), |(a, b)| ed::text_between(&self.flow, a, b))
    }

    fn place(&mut self, pos: FlowPos, extend: bool) {
        self.gap = None;
        self.column = None;
        self.caret = ed::clamp(&self.flow, pos);
        if !extend {
            self.anchor = self.caret;
        }
        self.pending = None;
    }

    /// Put the caret at [pos] with nothing selected (after an undo or redo).
    pub fn set_caret(&mut self, pos: FlowPos) {
        self.place(pos, false);
    }

    pub fn select_all(&mut self) {
        self.gap = None;
        self.anchor = FlowPos::default();
        self.caret = ed::end_pos(&self.flow);
    }

    /// Select the line at [pos] (a triple click), as [rules.line_scope](EditRules::line_scope)
    /// takes it.
    pub fn select_line(&mut self, frame: &FlowFrame, pos: FlowPos) {
        self.gap = None;
        self.column = None;
        let pos = ed::clamp(&self.flow, pos);
        let (lo, hi) = self.line_bounds(frame, pos);
        self.anchor = FlowPos::new(pos.para, lo);
        self.caret = FlowPos::new(pos.para, hi);
    }

    /// The offsets in [pos]'s paragraph where its line starts and ends, the line as
    /// [rules.line_scope](EditRules::line_scope) takes it (the shown line: where Home and End go).
    pub fn line_bounds(&self, frame: &FlowFrame, pos: FlowPos) -> (usize, usize) {
        let len = self.flow.paragraphs.get(pos.para).map_or(0, Paragraph::len);
        if self.rules.line_scope == LineScope::Paragraph {
            return (0, len);
        }
        let edge = |start: bool| frame.line_edge(pos.para, pos.offset, start).filter(|(p, _)| *p == pos.para).map(|(_, o)| o.min(len));
        (edge(true).unwrap_or(0), edge(false).unwrap_or(len))
    }

    /// Select the word at [pos] (a double click).
    pub fn select_word(&mut self, pos: FlowPos) {
        self.gap = None;
        let pos = ed::clamp(&self.flow, pos);
        let cs: Vec<char> = self.flow.paragraphs.get(pos.para).map_or(String::new(), Paragraph::plain_text).chars().collect();
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let (mut a, mut b) = (pos.offset, pos.offset);
        while a > 0 && word(cs[a - 1]) {
            a -= 1;
        }
        while b < cs.len() && word(cs[b]) {
            b += 1;
        }
        self.anchor = FlowPos::new(pos.para, a);
        self.caret = FlowPos::new(pos.para, b);
    }

    /// A click at page-local ([x], [y]) on page [page] of [frame] (laid out from this flow,
    /// measured with [fonts]): places the caret (or, with [extend], moves the selection's end
    /// there) or ticks a checkbox. A click into empty space (past a line's end, into an empty
    /// line, below the text) puts the caret where clicked: the empty lines, indent and spaces
    /// that takes are written when something is typed there. Returns whether the flow changed
    /// (so it needs laying out again).
    pub fn click(&mut self, frame: &FlowFrame, fonts: &Fonts, page: usize, x: f64, y: f64, extend: bool) -> bool {
        self.goal_x = None;
        match frame.hit_test(page, x, y) {
            FlowHit::Caret { para, offset } => {
                self.place(FlowPos::new(para, offset), extend);
                if !extend {
                    self.gap = self.gap_in_line(frame, fonts, page, para, offset, x, y).or_else(|| self.gap_in_space(frame, fonts, para, offset, x));
                }
                false
            }
            FlowHit::Checkbox { para } => {
                self.gap = None;
                ed::toggle_checked(&mut self.flow, para);
                self.changed = true;
                true
            }
            FlowHit::BeyondEnd => {
                let end = ed::end_pos(&self.flow);
                self.place(end, extend);
                if !extend {
                    self.gap = self.gap_below(frame, fonts, page, x, y);
                }
                false
            }
        }
    }

    /// Where the caret shows: at a spot clicked in empty space, else None (then it is where
    /// [caret] is in the frame).
    /// The spot clicked in empty space, if the caret is at one (page, rect).
    pub fn spot(&self) -> Option<(usize, Rect)> {
        self.gap.as_ref().map(|g| (g.page, g.rect))
    }

    pub fn caret_spot(&self, _frame: &FlowFrame) -> Option<(usize, Rect)> {
        self.gap.as_ref().map(|g| (g.page, g.rect))
    }

    /// A space's width in [para] at [style].
    fn space_width(&self, fonts: &Fonts, para: &Paragraph, style: &CharStyle) -> f64 {
        let w = fonts.advances(" ", &resolve_font(&self.flow, para, style)).first().copied().unwrap_or(0.0);
        if w > 0.5 { w } else { 4.0 }
    }

    /// A click inside a line's white space (INTENTIONS 124): in the indent left of a line's text,
    /// the indent past the click becomes spaces, so the text stays put and writing goes where
    /// clicked; next to tabs, they become spaces (a tab is a space wide, as on the phone).
    fn gap_in_space(&self, frame: &FlowFrame, fonts: &Fonts, para: usize, offset: usize, x: f64) -> Option<Gap> {
        let p = self.flow.paragraphs.get(para)?;
        if frame.in_table(para) || !is_plain(p) || !matches!(p.align, Align::Left | Align::Justify) {
            return None;
        }
        let (page, line) = frame.placed_line_for(para, offset)?;
        let style = ed::char_style_at(&self.flow, FlowPos::new(para, offset));
        let space = self.space_width(fonts, p, &style);
        let text_x = line.caret_x(0);
        if offset == 0 && line.start_char == 0 && p.indent > 0 && x < text_x - space / 2.0 {
            let base_left = text_x - p.indent as f64 * INDENT_STEP_PX;
            let level = (((x - base_left) / INDENT_STEP_PX).floor() as i32).clamp(0, p.indent - 1);
            let from = base_left + level as f64 * INDENT_STEP_PX;
            let total = ((text_x - from) / space).round().max(1.0) as usize;
            let spaces = (((x - from) / space).round().max(0.0) as usize).min(total);
            let at = from + spaces as f64 * space;
            return Some(Gap { lines: 0, indent: Some(level), spaces, after: total - spaces, detab: false, page, rect: caret_rect(at, line), column: Column { para, x: at, base_left, space, style, shift: false } });
        }
        let cs: Vec<char> = p.plain_text().chars().collect();
        let near_tab = cs.get(offset.wrapping_sub(1)).is_some_and(|&c| c == '\t') || cs.get(offset).is_some_and(|&c| c == '\t');
        if !near_tab {
            return None;
        }
        let at = line.caret_x(offset);
        let base_left = text_x - p.indent as f64 * INDENT_STEP_PX;
        Some(Gap { lines: 0, indent: None, spaces: 0, after: 0, detab: true, page, rect: caret_rect(at, line), column: Column { para, x: at, base_left, space, style, shift: false } })
    }

    /// A click at x past the end of paragraph [para] (caret at [offset]): the spot, or None when
    /// the click is on the text, just past it, or the line has no free space (centred, right
    /// aligned, in a table, a rule).
    #[allow(clippy::too_many_arguments)]
    fn gap_in_line(&self, frame: &FlowFrame, fonts: &Fonts, page: usize, para: usize, offset: usize, x: f64, y: f64) -> Option<Gap> {
        let p = self.flow.paragraphs.get(para)?;
        if offset != p.len() || frame.in_table(para) || p.rule || !matches!(p.align, Align::Left | Align::Justify) {
            return None;
        }
        let (pg, line) = frame.placed_line_for(para, offset)?;
        // Only a click on that line's height: below the last line before a page break is no
        // place to write.
        if pg != page || y < line.top - self.rules.gap_line_slack_px || y > line.bottom + self.rules.gap_line_slack_px {
            return None;
        }
        let style = ed::char_style_at(&self.flow, FlowPos::new(para, offset));
        let space = self.space_width(fonts, p, &style);
        let end_x = line.caret_x(offset);
        let right = frame.pages.get(page)?.content_rect.right();
        let x = x.min(right - self.rules.margin_spaces * space);
        if x - end_x < space * self.rules.gap_min_spaces {
            return None;
        }
        let plain = is_plain(p);
        let base_left = line.caret_x(line.start_char) - p.indent as f64 * INDENT_STEP_PX;
        let (indent, from) = if p.is_empty() && plain {
            let level = (((x - base_left) / INDENT_STEP_PX).floor() as i32).clamp(p.indent, MAX_INDENT);
            (Some(level).filter(|&l| l != p.indent), base_left + level as f64 * INDENT_STEP_PX)
        } else {
            (None, end_x)
        };
        let spaces = self.rules.spaces_for(x - from, space);
        if spaces == 0 && indent.is_none() {
            return None;
        }
        let at = from + spaces as f64 * space;
        Some(Gap {
            lines: 0,
            indent,
            spaces,
            after: 0,
            detab: false,
            page,
            rect: caret_rect(at, line),
            column: Column { para, x: at, base_left, space, style, shift: false },
        })
    }

    /// A click below the flow's end, at ([x], [y]) on [page]: the empty lines down to it, and
    /// indent and spaces to x.
    fn gap_below(&self, frame: &FlowFrame, fonts: &Fonts, page: usize, x: f64, y: f64) -> Option<Gap> {
        let slot = default_slot_height(&self.flow, fonts);
        let mut lines = frame.empty_lines_to_reach(page, y, slot);
        if self.flow.paragraphs.is_empty() {
            lines = lines.max(1); // an empty flow starts with a line wherever it is clicked
        }
        if lines == 0 {
            return None;
        }
        let rect = frame.pages.get(page)?.content_rect;
        let top = match frame.last_line_end() {
            Some((end_page, end_y)) if end_page == page => end_y + (lines - 1) as f64 * slot,
            _ => rect.y + ((y - rect.y).max(0.0) / slot).floor() * slot,
        };
        let para = Paragraph::default();
        let style = CharStyle::default();
        let space = self.space_width(fonts, &para, &style);
        let base_left = rect.x;
        let x = x.min(rect.right() - self.rules.margin_spaces * space).max(base_left);
        let level = (((x - base_left) / INDENT_STEP_PX).floor() as i32).clamp(0, MAX_INDENT);
        let from = base_left + level as f64 * INDENT_STEP_PX;
        let spaces = self.rules.spaces_for(x - from, space);
        let at = from + spaces as f64 * space;
        let para_index = self.flow.paragraphs.len() + lines - 1;
        Some(Gap {
            lines,
            indent: Some(level).filter(|&l| l != 0),
            spaces,
            after: 0,
            detab: false,
            page,
            rect: Rect::new(at, top, crate::flowlayout::CARET_WIDTH, slot),
            column: Column { para: para_index, x: at, base_left, space, style, shift: false },
        })
    }

    /// Write the spot clicked into: its lines, indent and spaces.
    fn write_gap(&mut self) {
        let Some(g) = self.gap.take() else { return };
        self.flow.paragraphs.extend((0..g.lines).map(|_| Paragraph::default()));
        if g.lines > 0 {
            self.caret = ed::end_pos(&self.flow);
        }
        let c = ed::clamp(&self.flow, self.caret);
        if let (Some(level), Some(p)) = (g.indent, self.flow.paragraphs.get_mut(c.para)) {
            p.indent = level;
        }
        if g.detab {
            if let Some(p) = self.flow.paragraphs.get_mut(c.para) {
                detab_around(p, c.offset);
            }
        }
        self.caret = if g.spaces + g.after > 0 {
            let end = ed::replace_range(&mut self.flow, c, c, &" ".repeat(g.spaces + g.after), Some(&g.column.style));
            FlowPos::new(end.para, end.offset - g.after)
        } else {
            c
        };
        self.anchor = self.caret;
        self.changed = true;
        self.column = Some(Column { para: self.caret.para, ..g.column });
    }

    /// A drag to page-local ([x], [y]): the selection's end follows it (never adding lines).
    pub fn drag_to(&mut self, frame: &FlowFrame, page: usize, x: f64, y: f64) {
        self.gap = None;
        let to = match frame.hit_test(page, x, y) {
            FlowHit::Caret { para, offset } => FlowPos::new(para, offset),
            FlowHit::BeyondEnd => ed::end_pos(&self.flow),
            FlowHit::Checkbox { para } => FlowPos::new(para, 0),
        };
        self.caret = ed::clamp(&self.flow, to);
        self.goal_x = None;
        self.pending = None;
    }

    /// Whether a press at page-local ([x], [y]) is on the selected text (INTENTIONS 49): then a
    /// drag moves the selection instead of selecting anew.
    pub fn on_selection(&self, frame: &FlowFrame, page: usize, x: f64, y: f64) -> bool {
        if !self.rules.drag_moves_selection {
            return false;
        }
        let Some((a, b)) = self.selection() else { return false };
        let FlowHit::Caret { para, offset } = frame.hit_test(page, x, y) else { return false };
        let pos = FlowPos::new(para, offset);
        if pos < a || pos > b {
            return false;
        }
        // On the line's text, not in the empty space past its end.
        frame.pages.get(page).is_some_and(|p| {
            p.lines.iter().any(|l| l.para_index == para && y >= l.top && y <= l.bottom && l.xs.first().is_some_and(|&x0| x >= x0) && l.xs.last().is_some_and(|&x1| x <= x1))
        })
    }

    /// Where a drop at page-local ([x], [y]) would put the text, for the marker shown while
    /// dragging: page and caret rect; None on the selection itself.
    pub fn drop_marker(&self, frame: &FlowFrame, fonts: &Fonts, page: usize, x: f64, y: f64) -> Option<(usize, Rect)> {
        let (a, b) = self.selection()?;
        let (drop, gap) = match frame.hit_test(page, x, y) {
            FlowHit::Caret { para, offset } => (FlowPos::new(para, offset), self.gap_in_line(frame, fonts, page, para, offset, x, y)),
            FlowHit::Checkbox { para } => (FlowPos::new(para, 0), None),
            FlowHit::BeyondEnd => (ed::end_pos(&self.flow), self.gap_below(frame, fonts, page, x, y)),
        };
        match gap {
            Some(g) => Some((g.page, g.rect)),
            None if drop >= a && drop <= b => None,
            None => frame.caret_rect(drop.para, drop.offset),
        }
    }

    /// Drop the selection at page-local ([x], [y]) (INTENTIONS 49): it moves there (with [copy],
    /// a copy goes there) with its formatting, and stays selected where it landed. A drop into
    /// empty space writes it there as typing would (41). A drop onto the selection itself does
    /// nothing. Returns whether the flow changed.
    pub fn drop_selection(&mut self, frame: &FlowFrame, fonts: &Fonts, page: usize, x: f64, y: f64, copy: bool) -> bool {
        let Some((a, b)) = self.selection() else { return false };
        let (drop, gap) = match frame.hit_test(page, x, y) {
            FlowHit::Caret { para, offset } => (FlowPos::new(para, offset), self.gap_in_line(frame, fonts, page, para, offset, x, y)),
            FlowHit::Checkbox { para } => (FlowPos::new(para, 0), None),
            FlowHit::BeyondEnd => (ed::end_pos(&self.flow), self.gap_below(frame, fonts, page, x, y)),
        };
        let drop = ed::clamp(&self.flow, drop);
        if gap.is_none() && drop >= a && drop <= b {
            return false;
        }
        let mut gap = gap;
        if let (Some(g), false) = (gap.as_mut(), copy) {
            // Into the empty space of the selection's own line: the selection leaves that line,
            // so the spaces must make up for its width to land where the marker showed.
            if g.lines == 0 && a.para == b.para && b.para == drop.para {
                if let (Some((pa, ra)), Some((pb, rb))) = (frame.caret_rect(a.para, a.offset), frame.caret_rect(b.para, b.offset)) {
                    if pa == pb && ra.y == rb.y && g.column.space > 0.0 {
                        g.spaces += ((rb.x - ra.x) / g.column.space).round().max(0.0) as usize;
                    }
                }
            }
        }
        let pieces = styled_pieces(&self.flow, a, b);
        let (a_abs, b_abs, at) = (abs_of(&self.flow, a), abs_of(&self.flow, b), abs_of(&self.flow, drop));
        let total = total_len(&self.flow);
        // Write what the drop spot takes (lines, indent, spaces), then the text.
        self.gap = gap;
        self.caret = drop;
        self.anchor = drop;
        self.write_gap();
        if self.flow.paragraphs.is_empty() {
            self.flow.paragraphs.push(Paragraph::default());
        }
        let start = ed::clamp(&self.flow, self.caret);
        let mut pos = start;
        for (text, style) in &pieces {
            pos = ed::insert_text(&mut self.flow, pos, text, style.as_ref());
        }
        let (mut ins_a, mut ins_b) = (abs_of(&self.flow, start), abs_of(&self.flow, pos));
        if !copy {
            // Take the original out; it moved on if the text went in before it.
            let grown = total_len(&self.flow) - total;
            let a2 = if a_abs >= at { a_abs + grown } else { a_abs };
            let b2 = if b_abs > at { b_abs + grown } else { b_abs };
            let (from, to) = (pos_of(&self.flow, a2), pos_of(&self.flow, b2));
            ed::delete_range(&mut self.flow, from, to);
            if b2 <= ins_a {
                ins_a -= b2 - a2;
                ins_b -= b2 - a2;
            }
        }
        self.anchor = pos_of(&self.flow, ins_a);
        self.caret = pos_of(&self.flow, ins_b);
        self.column = None;
        self.goal_x = None;
        self.pending = None;
        self.changed = true;
        true
    }

    /// Type [text] over the selection, in the pending style if one was picked.
    pub fn type_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.write_gap();
        let pending = self.pending.take();
        if self.flow.paragraphs.is_empty() {
            self.flow.paragraphs.push(Paragraph::default());
        }
        let (a, b) = ordered(self.anchor, self.caret);
        self.caret = ed::replace_range(&mut self.flow, a, b, text, pending.as_ref());
        self.anchor = self.caret;
        self.goal_x = None;
        self.changed = true;
    }

    fn delete_selection(&mut self) -> bool {
        let Some((a, b)) = self.selection() else { return false };
        self.caret = ed::delete_range(&mut self.flow, a, b);
        self.anchor = self.caret;
        self.changed = true;
        true
    }

    /// Cut: the selected text, taken out.
    pub fn cut(&mut self) -> String {
        let t = self.selected_text();
        self.delete_selection();
        t
    }

    /// A key, with [shift] extending the selection for the moving keys. [frame] is the flow as
    /// laid out now (for moving up and down and to a line's ends).
    pub fn key(&mut self, frame: &FlowFrame, key: Key, shift: bool) {
        let f = &self.flow;
        let c = self.caret;
        let collapse = |t: &FlowTyping, right: bool| -> Option<FlowPos> {
            // An arrow with a selection and no Shift lands at that side of it.
            t.selection().map(|(a, b)| if right { b } else { a })
        };
        let to = match key {
            Key::Left => Some(if shift { ed::step(f, c, false) } else { collapse(self, false).unwrap_or_else(|| ed::step(f, c, false)) }),
            Key::Right => Some(if shift { ed::step(f, c, true) } else { collapse(self, true).unwrap_or_else(|| ed::step(f, c, true)) }),
            Key::WordLeft => Some(ed::word_edge(f, c, false)),
            Key::WordRight => Some(ed::word_edge(f, c, true)),
            Key::Home => Some(frame.line_edge(c.para, c.offset, true).map_or(FlowPos::new(c.para, 0), |(p, o)| FlowPos::new(p, o))),
            Key::End => Some(frame.line_edge(c.para, c.offset, false).map_or(FlowPos::new(c.para, f.paragraphs.get(c.para).map_or(0, Paragraph::len)), |(p, o)| FlowPos::new(p, o))),
            Key::Top => Some(FlowPos::default()),
            Key::Bottom => Some(ed::end_pos(f)),
            Key::Up | Key::Down => {
                self.gap = None;
                self.column = None;
                let to = self.vertical(frame, key == Key::Down);
                self.caret = to;
                if !shift {
                    self.anchor = to;
                }
                self.pending = None;
                return;
            }
            _ => None,
        };
        if let Some(to) = to {
            self.goal_x = None;
            self.place(to, shift);
            return;
        }
        self.goal_x = None;
        if key == Key::Enter {
            self.write_gap();
        } else {
            self.gap = None;
        }
        match key {
            Key::Backspace | Key::WordBackspace | Key::LineBackspace => {
                if self.delete_selection() {
                    return;
                }
                if self.flow.paragraphs.is_empty() {
                    return;
                }
                let c = ed::clamp(&self.flow, self.caret);
                if c.offset == 0 && self.unwrap_line(c.para) {
                    return;
                }
                let from = match key {
                    Key::WordBackspace => ed::word_edge(&self.flow, c, false),
                    Key::LineBackspace => match self.line_bounds(frame, c).0 {
                        // As vim's Ctrl+U: back to the line's leading white space first.
                        0 if lead_len(&self.flow.paragraphs[c.para]) < c.offset => FlowPos::new(c.para, lead_len(&self.flow.paragraphs[c.para])),
                        o if o < c.offset => FlowPos::new(c.para, o),
                        _ => ed::step(&self.flow, c, false),
                    },
                    _ => ed::step(&self.flow, c, false),
                };
                if from != c {
                    self.caret = ed::delete_range(&mut self.flow, from, c);
                    self.anchor = self.caret;
                    self.changed = true;
                }
            }
            Key::Delete | Key::WordDelete | Key::LineDelete => {
                if self.delete_selection() || self.flow.paragraphs.is_empty() {
                    return;
                }
                let c = ed::clamp(&self.flow, self.caret);
                let len = self.flow.paragraphs[c.para].len();
                if c.offset == len && c.para + 1 < self.flow.paragraphs.len() {
                    // Pulling the next line up: an empty line takes that line's kind (its list,
                    // its checkbox), as the phone does.
                    self.caret = if len == 0 { ed::delete_adopting_end(&mut self.flow, c, FlowPos::new(c.para + 1, 0)) } else { ed::delete_range(&mut self.flow, c, FlowPos::new(c.para + 1, 0)) };
                } else {
                    let to = match key {
                        Key::WordDelete => ed::word_edge(&self.flow, c, true),
                        Key::LineDelete => match self.line_bounds(frame, c).1 {
                            o if o > c.offset => FlowPos::new(c.para, o),
                            _ => ed::step(&self.flow, c, true),
                        },
                        _ => ed::step(&self.flow, c, true),
                    };
                    if to == c {
                        return;
                    }
                    self.caret = ed::delete_range(&mut self.flow, c, to);
                }
                self.anchor = self.caret;
                self.changed = true;
            }
            Key::Enter => {
                let c = ed::clamp(&self.flow, self.caret);
                if self.selection().is_none() {
                    if let Some(p) = self.flow.paragraphs.get_mut(c.para) {
                        // Enter on an empty list item or quote line ends it, a level at a time.
                        if p.is_empty() && (p.list != ListKind::None || p.quote.is_some()) {
                            if p.indent > 0 {
                                p.indent -= 1;
                            } else if p.list != ListKind::None {
                                p.list = ListKind::None;
                                p.checked = false;
                                p.list_start = None;
                            } else {
                                p.quote = None;
                            }
                            self.changed = true;
                            return;
                        }
                    }
                }
                self.type_text("\n");
                self.keep_column(c.para);
            }
            Key::Indent | Key::Outdent => {
                let (a, b) = ordered(self.anchor, self.caret);
                let d = if key == Key::Indent { 1 } else { -1 };
                if ed::set_para_style(&mut self.flow, a, b, |p| p.indent += d) {
                    self.changed = true;
                }
            }
            _ => {}
        }
    }

    /// Shift+Enter: a new line whose text starts right below the caret (spaces and indent put in
    /// as a click there would), INTENTIONS 124. Plain Enter starts the new line with the line's
    /// own indent and leading white space only.
    pub fn enter_in_column(&mut self, frame: &FlowFrame, fonts: &Fonts) {
        if self.selection().is_some() || !self.rules.enter_keeps_column {
            return self.key(frame, Key::Enter, false);
        }
        let c = ed::clamp(&self.flow, self.caret);
        let spot = self.gap.as_ref().map(|g| g.rect.x).or_else(|| frame.caret_rect(c.para, c.offset).map(|(_, r)| r.x));
        let first = frame.lines().map(|(_, l)| l).find(|l| l.para_index == c.para && l.start_char == 0).cloned();
        let k = match (spot, first, self.flow.paragraphs.get(c.para)) {
            (Some(x), Some(l), Some(p)) if is_plain(p) && !frame.in_table(c.para) => {
                let style = ed::char_style_at(&self.flow, c);
                let base_left = l.caret_x(0) - p.indent as f64 * INDENT_STEP_PX;
                Some(Column { para: c.para, x, base_left, space: self.space_width(fonts, p, &style), style, shift: true })
            }
            _ => None,
        };
        self.key(frame, Key::Enter, false);
        if let Some(k) = k {
            let from = c.para;
            // The Enter above already put in the line's own lead: the column replaces it.
            let now = self.caret;
            if now.para == from + 1 {
                let lead = lead_len(&self.flow.paragraphs[now.para]);
                self.caret = ed::delete_range(&mut self.flow, FlowPos::new(now.para, 0), FlowPos::new(now.para, lead));
                self.anchor = self.caret;
                self.column = Some(k);
                self.keep_column(from);
            }
        }
    }

    /// After Enter on paragraph [from]: a new empty line goes on in the column a click started
    /// writing in there (its indent and spaces), or, on a plain line that starts with spaces,
    /// with as many spaces.
    fn keep_column(&mut self, from: usize) {
        let c = self.caret;
        if !self.rules.enter_keeps_column || c.para != from + 1 || self.selection().is_some() {
            return;
        }
        let Some(p) = self.flow.paragraphs.get(c.para) else { return };
        if !p.is_empty() || !is_plain(p) {
            return;
        }
        // The spaces are written in the style they were measured in, so they are as wide.
        let column = self.column.take().filter(|k| k.para == from && k.shift);
        let (level, spaces, style) = match column.as_ref() {
            Some(k) => {
                let level = (((k.x - k.base_left) / INDENT_STEP_PX + 1e-6).floor() as i32).clamp(0, MAX_INDENT);
                let spaces = ((k.x - k.base_left - level as f64 * INDENT_STEP_PX) / k.space).round().max(0.0) as usize;
                (level, spaces, Some(k.style.clone()))
            }
            None => {
                let prev = &self.flow.paragraphs[from];
                if !is_plain(prev) {
                    return;
                }
                let lead: String = prev.plain_text().chars().take_while(|&ch| ch == ' ' || ch == '\t').collect();
                if lead.is_empty() && prev.indent == 0 {
                    return;
                }
                let style = (!lead.is_empty()).then(|| ed::char_style_at(&self.flow, FlowPos::new(from, 1)));
                self.flow.paragraphs[c.para].indent = prev.indent;
                if !lead.is_empty() {
                    self.caret = ed::replace_range(&mut self.flow, c, c, &lead, style.as_ref());
                    self.anchor = self.caret;
                }
                self.changed = true;
                return;
            }
        };
        self.flow.paragraphs[c.para].indent = level;
        if spaces > 0 {
            self.caret = ed::replace_range(&mut self.flow, c, c, &" ".repeat(spaces), style.as_ref());
            self.anchor = self.caret;
        }
        self.changed = true;
    }

    /// Backspace at a line's start first takes off what the line is (a list item, heading, quote
    /// or indent) before it joins the line above. Whether it did.
    fn unwrap_line(&mut self, para: usize) -> bool {
        let Some(p) = self.flow.paragraphs.get_mut(para) else { return false };
        if p.list != ListKind::None {
            p.list = ListKind::None;
            p.checked = false;
            p.list_start = None;
        } else if p.indent > 0 {
            p.indent -= 1;
        } else if p.heading_level > 0 {
            p.heading_level = 0;
            for r in &mut p.runs {
                if r.style == crate::flow::heading_style() {
                    r.style = CharStyle::default();
                }
            }
        } else if p.quote.is_some() {
            p.quote = None;
        } else {
            return false;
        }
        self.changed = true;
        true
    }

    /// The caret one shown line up or down, keeping to the x it started from.
    fn vertical(&mut self, frame: &FlowFrame, down: bool) -> FlowPos {
        let c = self.caret;
        let lines: Vec<_> = frame.lines().collect();
        let Some(k) = lines.iter().position(|(pg, l)| frame.placed_line_for(c.para, c.offset).is_some_and(|(p2, l2)| p2 == *pg && std::ptr::eq(l2, *l))) else { return c };
        let x = *self.goal_x.get_or_insert_with(|| lines[k].1.caret_x(c.offset));
        let next = if down { lines.get(k + 1) } else { k.checked_sub(1).and_then(|j| lines.get(j)) };
        match next {
            Some((_, l)) => FlowPos::new(l.para_index, l.offset_at(x).min(l.end_char)),
            None if down => ed::end_pos(&self.flow),
            None => FlowPos::default(),
        }
    }

    /// Restyle the selected characters, or with nothing selected the next text typed.
    pub fn format(&mut self, mutate: impl Fn(&CharStyle) -> CharStyle) {
        match self.selection() {
            Some((a, b)) => {
                if ed::set_char_style(&mut self.flow, a, b, mutate) {
                    self.changed = true;
                }
            }
            None => {
                let base = self.pending.clone().unwrap_or_else(|| ed::char_style_at(&self.flow, self.caret));
                self.pending = Some(mutate(&base));
            }
        }
    }

    /// The part of the shown line around the caret that a formatting shortcut takes when
    /// nothing is selected (INTENTIONS 47): the line, parted by tabs and by wide spaces (two or
    /// more, as writing anywhere leaves), without the spaces at its ends. None between parts, on
    /// an empty line, or at a spot clicked in empty space.
    pub fn part_here(&self, frame: &FlowFrame) -> Option<(FlowPos, FlowPos)> {
        if self.gap.is_some() || self.selection().is_some() {
            return None;
        }
        let c = ed::clamp(&self.flow, self.caret);
        let chars: Vec<char> = self.flow.paragraphs.get(c.para)?.plain_text().chars().collect();
        let (lo, hi) = self.line_bounds(frame, c);
        let hi = hi.min(chars.len());
        let is_sep = |i: usize| self.rules.parts_line_at(&chars, i, lo, hi);
        // Walk out from the caret to the separators on either side.
        let mut a = c.offset.clamp(lo, hi);
        while a > lo && !is_sep(a - 1) {
            a -= 1;
        }
        let mut b = c.offset.clamp(lo, hi);
        while b < hi && !is_sep(b) {
            b += 1;
        }
        while a < b && chars[a] == ' ' {
            a += 1;
        }
        while b > a && chars[b - 1] == ' ' {
            b -= 1;
        }
        (a < b).then(|| (FlowPos::new(c.para, a), FlowPos::new(c.para, b)))
    }

    /// A formatting shortcut (Ctrl+B, Ctrl+I, Ctrl+Shift+U): `get` reads the flag, `put` sets it.
    /// It formats the selection; with none, the [part](Self::part_here) around the caret when
    /// [rules.format_whole_part](EditRules::format_whole_part) (the setting) is on; else what is typed next. All of it set already: it is
    /// taken off, otherwise put on.
    pub fn format_shortcut(&mut self, frame: &FlowFrame, get: impl Fn(&CharStyle) -> bool, put: impl Fn(&CharStyle, bool) -> CharStyle) {
        let range = self.selection().or_else(|| if self.rules.format_whole_part { self.part_here(frame) } else { None });
        match range {
            Some((a, b)) => {
                let all = if a.para == b.para {
                    (a.offset..b.offset).all(|i| get(&ed::style_at_range_start(&self.flow, FlowPos::new(a.para, i), FlowPos::new(a.para, i + 1))))
                } else {
                    get(&ed::style_at_range_start(&self.flow, a, b))
                };
                if ed::set_char_style(&mut self.flow, a, b, |s| put(s, !all)) {
                    self.changed = true;
                }
            }
            None => {
                let base = self.pending.clone().unwrap_or_else(|| ed::char_style_at(&self.flow, self.caret));
                let on = get(&base);
                self.pending = Some(put(&base, !on));
            }
        }
    }

    /// Change the lines the selection (or the caret) is on.
    pub fn format_lines(&mut self, mutate: impl Fn(&mut Paragraph)) {
        self.write_gap();
        if self.flow.paragraphs.is_empty() {
            self.flow.paragraphs.push(Paragraph::default());
        }
        let (a, b) = ordered(self.anchor, self.caret);
        if ed::set_para_style(&mut self.flow, a, b, mutate) {
            self.changed = true;
        }
    }

    /// Ctrl+1/2/3: the lines of the selection (or the caret's) become headings of `level`; when
    /// they all are that already, they go back to body text.
    pub fn toggle_heading(&mut self, level: i32) {
        let (a, b) = ordered(self.anchor, self.caret);
        let all = !self.flow.paragraphs.is_empty()
            && (a.para..=b.para.min(self.flow.paragraphs.len() - 1)).all(|i| self.flow.paragraphs[i].heading_level == level);
        let n = if all { 0 } else { level };
        self.format_lines(move |p| set_heading(p, n));
    }

    /// The list shortcuts: the lines of the selection (or the caret's) become items of [kind];
    /// when they all are that already, plain lines again.
    pub fn toggle_list(&mut self, kind: crate::flow::ListKind) {
        let (a, b) = ordered(self.anchor, self.caret);
        let all = !self.flow.paragraphs.is_empty() && (a.para..=b.para.min(self.flow.paragraphs.len() - 1)).all(|i| self.flow.paragraphs[i].list == kind);
        let k = if all { crate::flow::ListKind::None } else { kind };
        self.format_lines(move |p| {
            p.list = k;
            p.checked &= k == crate::flow::ListKind::Check;
        });
    }

    /// The style the format menu shows as set: the selection's first character's, else what the
    /// caret would type with.
    pub fn style_here(&self) -> CharStyle {
        match self.selection() {
            Some((a, b)) => ed::style_at_range_start(&self.flow, a, b),
            None => self.pending.clone().unwrap_or_else(|| ed::char_style_at(&self.flow, self.caret)),
        }
    }

    /// The line the caret is on.
    pub fn line_here(&self) -> Option<&Paragraph> {
        self.flow.paragraphs.get(self.caret.para)
    }
}

/// The text between [a] and [b] as pieces in their own style, line ends as "\n" pieces (in no
/// style, so a new line takes the one it is typed in).
fn styled_pieces(flow: &TextFlow, a: FlowPos, b: FlowPos) -> Vec<(String, Option<CharStyle>)> {
    let mut out = Vec::new();
    for p in a.para..=b.para {
        if p > a.para {
            out.push(("\n".to_string(), None));
        }
        let (lo, hi) = (if p == a.para { a.offset } else { 0 }, if p == b.para { b.offset } else { usize::MAX });
        let mut seen = 0;
        for r in &flow.paragraphs[p].runs {
            let n = r.text.chars().count();
            let (s, e) = (lo.max(seen), hi.min(seen + n));
            if s < e {
                out.push((r.text.chars().skip(s - seen).take(e - s).collect(), Some(r.style.clone())));
            }
            seen += n;
        }
    }
    out
}

/// A position as a count of characters from the flow's start, a line end counting one.
fn abs_of(flow: &TextFlow, pos: FlowPos) -> usize {
    flow.paragraphs.iter().take(pos.para).map(|p| p.len() + 1).sum::<usize>() + pos.offset
}

/// The position [n] characters from the flow's start ([abs_of] turned round).
fn pos_of(flow: &TextFlow, mut n: usize) -> FlowPos {
    for (i, p) in flow.paragraphs.iter().enumerate() {
        if n <= p.len() {
            return FlowPos::new(i, n);
        }
        n -= p.len() + 1;
    }
    ed::end_pos(flow)
}

fn total_len(flow: &TextFlow) -> usize {
    abs_of(flow, ed::end_pos(flow))
}

/// Make `p` a heading of `level` (0: body text), as the Paragraph menu does: body-styled text
/// takes the heading style, and loses it again on the way back.
pub fn set_heading(p: &mut Paragraph, level: i32) {
    let was = p.heading_level;
    p.heading_level = level;
    for r in &mut p.runs {
        if level > 0 && was == 0 && r.style == CharStyle::default() {
            r.style = crate::flow::heading_style();
        } else if level == 0 && r.style == crate::flow::heading_style() {
            r.style = CharStyle::default();
        }
    }
}

/// A plain line: no list, quote, heading, code, rule or table, so a click may set its indent.
fn is_plain(p: &Paragraph) -> bool {
    p.list == ListKind::None && p.quote.is_none() && p.heading_level == 0 && p.code_lang.is_none() && !p.rule && p.table.is_none() && matches!(p.align, Align::Left | Align::Justify)
}

/// The caret at page-local x [at] on [line].
fn caret_rect(at: f64, line: &PlacedLine) -> Rect {
    Rect::new(at, line.top, crate::flowlayout::CARET_WIDTH, line.height())
}


/// What vim's `y` and `d` keep of the flow: characters with their formatting, or whole
/// paragraphs as they are (lists, headings and all).
#[derive(Debug, Clone, PartialEq)]
pub enum FlowClip {
    Chars(Vec<(String, Option<CharStyle>)>),
    Lines(Vec<Paragraph>),
}

/// Vim keys on the flow (INTENTIONS 64): a line is a paragraph.
impl crate::vimkeys::VimText for FlowTyping {
    type Clip = FlowClip;

    fn line_count(&self) -> usize {
        self.flow.paragraphs.len().max(1)
    }

    fn line(&self, l: usize) -> Vec<char> {
        self.flow.paragraphs.get(l).map(|p| p.plain_text().chars().collect()).unwrap_or_default()
    }

    fn line_len(&self, l: usize) -> usize {
        self.flow.paragraphs.get(l).map_or(0, Paragraph::len)
    }

    fn cursor(&self) -> (usize, usize) {
        let c = ed::clamp(&self.flow, self.caret);
        (c.para, c.offset)
    }

    fn show(&mut self, head: (usize, usize), anchor: Option<(usize, usize)>) {
        let head = ed::clamp(&self.flow, FlowPos::new(head.0, head.1));
        self.gap = None;
        self.column = None;
        self.goal_x = None;
        self.pending = None;
        self.caret = head;
        self.anchor = anchor.map_or(head, |a| ed::clamp(&self.flow, FlowPos::new(a.0, a.1)));
    }

    fn copy(&self, a: (usize, usize), b: (usize, usize), lines: bool) -> FlowClip {
        if self.flow.paragraphs.is_empty() {
            return if lines { FlowClip::Lines(vec![Paragraph::default()]) } else { FlowClip::Chars(vec![]) };
        }
        if lines {
            let last = self.flow.paragraphs.len() - 1;
            return FlowClip::Lines(self.flow.paragraphs[a.0.min(last)..=b.0.min(last)].to_vec());
        }
        let (a, b) = (self.vim_pos(a), self.vim_pos(b));
        FlowClip::Chars(styled_pieces(&self.flow, a, b))
    }

    fn delete(&mut self, a: (usize, usize), b: (usize, usize), lines: bool) {
        if self.flow.paragraphs.is_empty() {
            return;
        }
        if lines {
            let last = self.flow.paragraphs.len() - 1;
            self.flow.paragraphs.drain(a.0.min(last)..=b.0.min(last));
            self.caret = ed::clamp(&self.flow, FlowPos::new(a.0, 0));
        } else {
            let (a, b) = (self.vim_pos(a), self.vim_pos(b));
            self.caret = ed::delete_range(&mut self.flow, a, b);
        }
        self.anchor = self.caret;
        self.changed = true;
    }

    fn put(&mut self, at: (usize, usize), clip: &FlowClip, lines: bool) -> ((usize, usize), (usize, usize)) {
        self.changed = true;
        match clip {
            FlowClip::Lines(ps) if lines => {
                let i = at.0.min(self.flow.paragraphs.len());
                self.flow.paragraphs.splice(i..i, ps.iter().cloned());
                let end = i + ps.len().max(1) - 1;
                ((i, 0), (end, self.line_len(end)))
            }
            _ => {
                if self.flow.paragraphs.is_empty() {
                    self.flow.paragraphs.push(Paragraph::default());
                }
                let start = self.vim_pos(at);
                let mut pos = start;
                match clip {
                    FlowClip::Chars(pieces) => {
                        for (text, style) in pieces {
                            pos = ed::insert_text(&mut self.flow, pos, text, style.as_ref());
                        }
                    }
                    FlowClip::Lines(ps) => {
                        let text: Vec<String> = ps.iter().map(Paragraph::plain_text).collect();
                        pos = ed::insert_text(&mut self.flow, pos, &text.join("\n"), None);
                    }
                }
                ((start.para, start.offset), (pos.para, pos.offset))
            }
        }
    }

    fn insert(&mut self, at: (usize, usize), text: &str) -> (usize, usize) {
        if self.flow.paragraphs.is_empty() {
            self.flow.paragraphs.push(Paragraph::default());
        }
        let at = self.vim_pos(at);
        let to = ed::insert_text(&mut self.flow, at, text, None);
        self.changed = true;
        (to.para, to.offset)
    }

    fn indent(&mut self, from: usize, to: usize, more: bool) {
        if self.flow.paragraphs.is_empty() {
            return;
        }
        let d = if more { 1 } else { -1 };
        let last = self.flow.paragraphs.len() - 1;
        for p in &mut self.flow.paragraphs[from.min(last)..=to.min(last)] {
            let n = (p.indent + d).clamp(0, MAX_INDENT);
            if n != p.indent {
                p.indent = n;
                self.changed = true;
            }
        }
    }
}

impl FlowTyping {
    /// A vim place in the flow; one past a paragraph's end is the next one's start.
    fn vim_pos(&self, p: (usize, usize)) -> FlowPos {
        let n = self.flow.paragraphs.len();
        if p.0 >= n {
            return ed::end_pos(&self.flow);
        }
        ed::clamp(&self.flow, FlowPos::new(p.0, p.1))
    }
}

/// The tabs in the run of white space around [offset] of [p] become spaces (as many characters,
/// so offsets stay).
fn detab_around(p: &mut Paragraph, offset: usize) {
    let cs: Vec<char> = p.plain_text().chars().collect();
    let ws = |c: char| c == ' ' || c == '\t';
    let mut a = offset.min(cs.len());
    while a > 0 && ws(cs[a - 1]) {
        a -= 1;
    }
    let mut b = offset.min(cs.len());
    while b < cs.len() && ws(cs[b]) {
        b += 1;
    }
    let mut at = 0;
    for r in &mut p.runs {
        let n = r.text.chars().count();
        if at < b && at + n > a {
            r.text = r.text.chars().enumerate().map(|(i, c)| if (a..b).contains(&(at + i)) && c == '\t' { ' ' } else { c }).collect();
        }
        at += n;
    }
}

/// The leading spaces and tabs of [p], in characters.
fn lead_len(p: &Paragraph) -> usize {
    p.plain_text().chars().take_while(|&ch| ch == ' ' || ch == '\t').count()
}

/// Seconds the caret is on, and then off, while it blinks.
pub const BLINK: f64 = 0.53;

/// Whether the caret shows [since] seconds after it last moved or text was typed: right away,
/// then blinking.
pub fn caret_shown(since: f64) -> bool {
    ((since / BLINK) as u64).is_multiple_of(2)
}

