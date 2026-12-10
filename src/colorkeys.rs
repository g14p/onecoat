//! Keys inside the colour menu of a drawing tool (INTENTIONS 95). After C (or a click on the
//! colour button) a letter picks a colour and a digit the width, which also closes the menu:
//! C5 = width 5, CR3 = red at width 3, CG = green, CY = yellow, CO = orange, CB = black,
//! CW = white. The swatches' tooltips show the letters.
//!
//! The highlighter counts in tens and takes the size first (INTENTIONS 113): C1R = width 10 in
//! red, C2G = width 20 in green; its menu closes once it has both, in either order.

use crate::draw::Kind;

/// What a key in the colour menu does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// Take this colour; the menu stays open for a width.
    Color([u8; 3]),
    /// Take this width; the menu closes.
    Width(f64),
}

/// The letters and the palette colours (English names) they stand for, in order of preference.
const LETTERS: &[(char, &[&str])] = &[
    ('r', &["Red"]),
    ('g', &["Green", "Lime"]),
    ('y', &["Yellow"]),
    ('o', &["Orange"]),
    ('b', &["Black"]),
    ('w', &["White"]),
];

/// What [ch] does in the colour menu of [kind]: None for a key that means nothing there (or a
/// colour this tool does not have).
pub fn press(kind: Kind, ch: char) -> Option<Step> {
    if let Some(d) = ch.to_digit(10) {
        let tens = if kind == Kind::Highlighter { 10.0 } else { 1.0 };
        return (d > 0).then_some(Step::Width(d as f64 * tens));
    }
    let ch = ch.to_ascii_lowercase();
    let (_, names) = LETTERS.iter().find(|(l, _)| *l == ch)?;
    names.iter().find_map(|n| kind.colors().iter().find(|(_, en, _)| en == n)).map(|(c, _, _)| Step::Color(*c))
}

/// Whether the menu closes, given that a colour and a width have been typed in it: the
/// highlighter's needs both, the others close on a width.
pub fn closes(kind: Kind, color: bool, width: bool) -> bool {
    if kind == Kind::Highlighter { color && width } else { width }
}

/// The letter (upper case) that picks colour [rgb] of [kind], for the swatch's tooltip.
pub fn hint(kind: Kind, rgb: [u8; 3]) -> Option<char> {
    LETTERS.iter().find(|(l, _)| press(kind, *l) == Some(Step::Color(rgb))).map(|(l, _)| l.to_ascii_uppercase())
}
