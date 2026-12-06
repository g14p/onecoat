//! The editing rules of the flow: every rule that makes typing into the flow feel like writing
//! anywhere on the page (as text boxes did), in one place, each a value that can be changed.
//! [crate::flowtype] reads them from [FlowTyping::rules](crate::flowtype::FlowTyping::rules);
//! the settings window turns the ones the owner may want off on and off.
//!
//! | Rule | Field | Default | INTENTIONS |
//! |---|---|---|---|
//! | A click past a line's end, in an empty line or below the text puts the caret there; the empty lines, indent and spaces are written with the first letter typed | [gap_min_spaces](EditRules::gap_min_spaces), [margin_spaces](EditRules::margin_spaces), [gap_line_slack_px](EditRules::gap_line_slack_px) | 0.75 space, 2 spaces, 1 px | 41 |
//! | Enter goes on in the clicked column (same indent and spaces); a plain line starting with spaces keeps them | [enter_keeps_column](EditRules::enter_keeps_column) | on | 41 |
//! | Ctrl+Backspace / Ctrl+U and Ctrl+K delete to the line's start or end | [line_scope](EditRules::line_scope) | the shown line | 46 |
//! | A triple click selects a line | [line_scope](EditRules::line_scope) | the shown line | 48 |
//! | Ctrl+B / I / Shift+U with nothing selected format the part of the line around the caret | [format_whole_part](EditRules::format_whole_part) (setting) | on | 47 |
//! | What parts a line into parts | [part_min_spaces](EditRules::part_min_spaces), [part_at_tab](EditRules::part_at_tab) | 2 spaces, a tab | 47 |
//! | A drag on the selection moves it (Ctrl: copies), also into empty space | [drag_moves_selection](EditRules::drag_moves_selection) | on | 49 |
//!
//! A selection always wins: formatting, deleting and dragging act on what is selected.

/// What "the line" is for the line-wide keys and the triple click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineScope {
    /// The line as shown: a paragraph that wraps over several lines is several lines.
    Shown,
    /// The whole paragraph, from one Enter to the next.
    Paragraph,
}

/// The flow's editing rules; see the module's table.
#[derive(Debug, Clone, PartialEq)]
pub struct EditRules {
    /// A click this many spaces' width (or more) past a line's end is a click into empty space;
    /// nearer, it is a click at the line's end. The spaces written are the ones that reach the
    /// click nearest.
    pub gap_min_spaces: f64,
    /// A click into empty space stays this many spaces' width inside the right margin, so what
    /// is typed there does not wrap at once.
    pub margin_spaces: f64,
    /// How far above or below a line (px) a click still counts as on that line's height for
    /// writing past its end; below the last line before a page break is no place to write.
    pub gap_line_slack_px: f64,
    /// Enter after writing at a clicked spot starts the new line in the same column.
    pub enter_keeps_column: bool,
    /// What Ctrl+Backspace / Ctrl+U / Ctrl+K and the triple click take as the line.
    pub line_scope: LineScope,
    /// Formatting shortcuts with nothing selected format the part of the line around the caret
    /// (else they only set how the next letters are typed). The setting "Formatting shortcuts
    /// take the part of the line".
    pub format_whole_part: bool,
    /// This many spaces in a row (or more) part a line into parts, as writing anywhere leaves
    /// them between what was written side by side. One space never does: it is between words.
    pub part_min_spaces: usize,
    /// A tab parts a line too.
    pub part_at_tab: bool,
    /// A press on the selected text and a drag moves it; off, the drag selects anew.
    pub drag_moves_selection: bool,
}

impl Default for EditRules {
    fn default() -> Self {
        EditRules {
            gap_min_spaces: 0.75,
            margin_spaces: 2.0,
            gap_line_slack_px: 1.0,
            enter_keeps_column: true,
            line_scope: LineScope::Shown,
            format_whole_part: true,
            part_min_spaces: 2,
            part_at_tab: true,
            drag_moves_selection: true,
        }
    }
}

impl EditRules {
    /// Spaces that reach [d] px nearest, none for less than [gap_min_spaces](Self::gap_min_spaces)
    /// of a space (a click just past the text is a click at its end).
    pub fn spaces_for(&self, d: f64, space: f64) -> usize {
        if d < space * self.gap_min_spaces { 0 } else { (d / space).round() as usize }
    }

    /// Whether character [i] of [chars] parts the line: a tab, or a space in a row of
    /// [part_min_spaces](Self::part_min_spaces) or more. [lo]..[hi] is the line.
    pub fn parts_line_at(&self, chars: &[char], i: usize, lo: usize, hi: usize) -> bool {
        match chars[i] {
            '\t' => self.part_at_tab,
            ' ' => {
                let mut a = i;
                while a > lo && chars[a - 1] == ' ' {
                    a -= 1;
                }
                let mut b = i + 1;
                while b < hi && chars[b] == ' ' {
                    b += 1;
                }
                b - a >= self.part_min_spaces.max(1)
            }
            _ => false,
        }
    }
}
