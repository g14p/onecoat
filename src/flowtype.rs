//! Typing into the flow: the caret and selection, what keys do, the phone's small rules for
//! lists and headings, and formatting the selection. The window feeds it clicks and keys and
//! lays the flow out again after each change; nothing here draws.

use crate::flow::{CharStyle, ListKind, Paragraph, TextFlow};
use crate::flowedit::{self as ed, ordered, FlowPos};
use crate::flowlayout::{FlowFrame, FlowHit};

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
    Enter,
    /// Tab and Shift+Tab: indent a list item or line one level more or less.
    Indent,
    Outdent,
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
}

impl FlowTyping {
    pub fn new(flow: TextFlow) -> FlowTyping {
        FlowTyping { flow, caret: FlowPos::default(), anchor: FlowPos::default(), pending: None, goal_x: None, changed: false }
    }

    /// Whether the text or its formatting changed since asked last.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// The selection in order, or None when nothing is selected.
    pub fn selection(&self) -> Option<(FlowPos, FlowPos)> {
        (self.caret != self.anchor).then(|| ordered(self.anchor, self.caret))
    }

    pub fn selected_text(&self) -> String {
        self.selection().map_or(String::new(), |(a, b)| ed::text_between(&self.flow, a, b))
    }

    fn place(&mut self, pos: FlowPos, extend: bool) {
        self.caret = ed::clamp(&self.flow, pos);
        if !extend {
            self.anchor = self.caret;
        }
        self.pending = None;
    }

    pub fn select_all(&mut self) {
        self.anchor = FlowPos::default();
        self.caret = ed::end_pos(&self.flow);
    }

    /// Select the word at [pos] (a double click).
    pub fn select_word(&mut self, pos: FlowPos) {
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

    /// A click at page-local ([x], [y]) on page [page] of [frame] (laid out from this flow):
    /// places the caret (or, with [extend], moves the selection's end there), ticks a checkbox,
    /// or below the end of the text adds empty lines of [slot_h] down to the click, as the phone
    /// does. Returns whether the flow changed (so it needs laying out again).
    pub fn click(&mut self, frame: &FlowFrame, page: usize, x: f64, y: f64, slot_h: f64, extend: bool) -> bool {
        self.goal_x = None;
        match frame.hit_test(page, x, y) {
            FlowHit::Caret { para, offset } => {
                self.place(FlowPos::new(para, offset), extend);
                false
            }
            FlowHit::Checkbox { para } => {
                ed::toggle_checked(&mut self.flow, para);
                self.changed = true;
                true
            }
            FlowHit::BeyondEnd => {
                let mut n = frame.empty_lines_to_reach(page, y, slot_h);
                if self.flow.paragraphs.is_empty() {
                    n = n.max(1); // an empty flow starts with a line wherever it is clicked
                }
                self.flow.paragraphs.extend((0..n).map(|_| Paragraph::default()));
                let end = ed::end_pos(&self.flow);
                self.place(end, extend && n == 0);
                if n > 0 {
                    self.changed = true;
                }
                n > 0
            }
        }
    }

    /// A drag to page-local ([x], [y]): the selection's end follows it (never adding lines).
    pub fn drag_to(&mut self, frame: &FlowFrame, page: usize, x: f64, y: f64) {
        let to = match frame.hit_test(page, x, y) {
            FlowHit::Caret { para, offset } => FlowPos::new(para, offset),
            FlowHit::BeyondEnd => ed::end_pos(&self.flow),
            FlowHit::Checkbox { para } => FlowPos::new(para, 0),
        };
        self.caret = ed::clamp(&self.flow, to);
        self.goal_x = None;
        self.pending = None;
    }

    /// Type [text] over the selection, in the pending style if one was picked.
    pub fn type_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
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
        match key {
            Key::Backspace | Key::WordBackspace => {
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
                let from = if key == Key::WordBackspace { ed::word_edge(&self.flow, c, false) } else { ed::step(&self.flow, c, false) };
                if from != c {
                    self.caret = ed::delete_range(&mut self.flow, from, c);
                    self.anchor = self.caret;
                    self.changed = true;
                }
            }
            Key::Delete | Key::WordDelete => {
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
                    let to = if key == Key::WordDelete { ed::word_edge(&self.flow, c, true) } else { ed::step(&self.flow, c, true) };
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

    /// Change the lines the selection (or the caret) is on.
    pub fn format_lines(&mut self, mutate: impl Fn(&mut Paragraph)) {
        if self.flow.paragraphs.is_empty() {
            self.flow.paragraphs.push(Paragraph::default());
        }
        let (a, b) = ordered(self.anchor, self.caret);
        if ed::set_para_style(&mut self.flow, a, b, mutate) {
            self.changed = true;
        }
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
