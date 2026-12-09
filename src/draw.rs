// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawing tools: pen, pencil and highlighter, the strokes they write (as the xnotes app writes
//! them, docs/xnote-format/03-items.md) and the colours they offer.
//!
//! * **Pen**: an xnotes `pen` stroke, opaque, in a OneNote pen colour or one already in the note.
//! * **Pencil**: also a `pen` stroke (xnotes has no pencil), grey and 70 % opaque, 1–8 px wide, so
//!   it is drawn as pencil (see pencil.rs). On the phone it shows as a translucent grey pen.
//! * **Highlighter**: an xnotes `highlighter` stroke, 35 % strong.

use crate::note::{Item, Note, Rgba};
use serde_json::{json, Value};

/// Which tool drew a stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Pen,
    Pencil,
    Highlighter,
}

/// What the next stroke is drawn with: colour (opaque; the pencil's own opacity is added) and
/// width in content px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brush {
    pub kind: Kind,
    pub rgba: Rgba,
    pub width: f64,
}

/// A named colour: (rgb, English, German).
pub type Swatch = ([u8; 3], &'static str, &'static str);

/// The pen colours, after the colour set of OneNote for Windows 10's pens (Windows Ink): neutrals,
/// then the bright row, then the dark row. (Microsoft publishes no list; these are Windows' own
/// named accent colours, which the pen palette is built from.)
pub const PEN_COLORS: &[Swatch] = &[
    ([0x00, 0x00, 0x00], "Black", "Schwarz"),
    ([0x7a, 0x75, 0x74], "Grey", "Grau"),
    ([0xff, 0xff, 0xff], "White", "Weiß"),
    ([0xe7, 0x12, 0x24], "Red", "Rot"),
    ([0xf7, 0x63, 0x0c], "Orange", "Orange"),
    ([0xff, 0xb9, 0x00], "Yellow", "Gelb"),
    ([0x16, 0xc6, 0x0c], "Green", "Grün"),
    ([0x00, 0xb7, 0xc3], "Turquoise", "Türkis"),
    ([0x00, 0x63, 0xb1], "Blue", "Blau"),
    ([0x88, 0x6c, 0xe4], "Lavender", "Lavendel"),
    ([0xe3, 0x00, 0x8c], "Pink", "Pink"),
    ([0xa4, 0x26, 0x2c], "Dark red", "Dunkelrot"),
    ([0x8e, 0x56, 0x2e], "Brown", "Braun"),
    ([0x10, 0x7c, 0x10], "Dark green", "Dunkelgrün"),
    ([0x00, 0x20, 0x50], "Dark blue", "Dunkelblau"),
    ([0x5c, 0x2d, 0x91], "Purple", "Lila"),
];

/// The highlighter colours (OneNote's highlighters: yellow first).
pub const HIGHLIGHTER_COLORS: &[Swatch] = &[
    ([0xff, 0xff, 0x00], "Yellow", "Gelb"),
    ([0x66, 0xff, 0x00], "Lime", "Hellgrün"),
    ([0x00, 0xff, 0xff], "Turquoise", "Türkis"),
    ([0xff, 0x66, 0xff], "Pink", "Pink"),
    ([0xff, 0xa5, 0x00], "Orange", "Orange"),
    ([0x60, 0xa0, 0xff], "Blue", "Blau"),
];

/// The pencil's leads: greys only, or it would not be pencil.
pub const PENCIL_COLORS: &[Swatch] = &[
    ([0x2b, 0x2b, 0x2b], "Soft (6B)", "Weich (6B)"),
    ([0x45, 0x45, 0x45], "Medium (HB)", "Mittel (HB)"),
    ([0x6e, 0x6e, 0x6e], "Hard (2H)", "Hart (2H)"),
    ([0x9a, 0x9a, 0x9a], "Very hard (4H)", "Sehr hart (4H)"),
];

/// Widths offered, content px (at 150 dpi: 1 px ≈ 0.17 mm).
pub const PEN_WIDTHS: &[f64] = &[1.0, 2.0, 3.0, 5.0, 8.0, 12.0];
pub const PENCIL_WIDTHS: &[f64] = &[1.0, 2.0, 3.0, 5.0, 8.0];
pub const HIGHLIGHTER_WIDTHS: &[f64] = &[8.0, 16.0, 24.0, 36.0];

/// A pencil stroke's opacity: 70 %.
pub const PENCIL_ALPHA: u8 = 179;
/// A highlighter's strength (xnotes' historical default; drawn over the page, not multiplied).
pub const HIGHLIGHTER_ALPHA: f64 = 0.35;

impl Kind {
    pub fn default_brush(self) -> Brush {
        match self {
            Kind::Pen => Brush { kind: self, rgba: [0, 0, 0, 255], width: 3.0 },
            Kind::Pencil => Brush { kind: self, rgba: [0x45, 0x45, 0x45, 255], width: 2.0 },
            Kind::Highlighter => Brush { kind: self, rgba: [0xff, 0xff, 0x00, 255], width: 16.0 },
        }
    }

    pub fn colors(self) -> &'static [Swatch] {
        match self {
            Kind::Pen => PEN_COLORS,
            Kind::Pencil => PENCIL_COLORS,
            Kind::Highlighter => HIGHLIGHTER_COLORS,
        }
    }

    pub fn widths(self) -> &'static [f64] {
        match self {
            Kind::Pen => PEN_WIDTHS,
            Kind::Pencil => PENCIL_WIDTHS,
            Kind::Highlighter => HIGHLIGHTER_WIDTHS,
        }
    }
}

fn round(v: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (v * k).round() / k
}

/// The stroke item [b] draws through [samples] (`[x, y, pressure]`, content px).
pub fn stroke(b: &Brush, samples: &[[f64; 3]]) -> Value {
    let pts: Vec<Value> = samples.iter().map(|p| json!([round(p[0], 2), round(p[1], 2), round(p[2].clamp(0.0, 1.0), 3)])).collect();
    // No pressure from mouse or touchpad yet: the stroke keeps its width all along.
    let (tool, config) = match b.kind {
        Kind::Pen => ("pen", json!({"base_width": b.width, "pressure_enabled": false, "pressure_min_factor": 0.35, "direction_strength": 0.0, "rgba": [b.rgba[0], b.rgba[1], b.rgba[2], 255]})),
        Kind::Pencil => {
            // Kept a pencil whatever was asked: grey (the channels' mean) and 1–8 px.
            let [r, g, bl, _] = b.rgba;
            let (r, g, bl) = if crate::pencil::is_pencil(&crate::note::Stroke { rgba: [r, g, bl, PENCIL_ALPHA], base_width: 3.0, ..Default::default() }) {
                (r, g, bl)
            } else {
                let m = ((r as u16 + g as u16 + bl as u16) / 3) as u8;
                (m, m, m)
            };
            ("pen", json!({"base_width": b.width.clamp(1.0, 8.0), "pressure_enabled": false, "pressure_min_factor": 0.35, "direction_strength": 0.0, "rgba": [r, g, bl, PENCIL_ALPHA]}))
        }
        Kind::Highlighter => ("highlighter", json!({"base_width": b.width, "pressure_enabled": false, "pressure_min_factor": 1.0, "direction_strength": 0.0, "rgba": [b.rgba[0], b.rgba[1], b.rgba[2], 255], "highlighter_alpha": HIGHLIGHTER_ALPHA})),
    };
    json!({"kind": "stroke", "tool": tool, "config": config, "samples": pts})
}

/// The ink colours already used in [note] by pens (not highlighters, not pencil), most used first.
/// In notes from the phone these are xnotes' swatches (`InkPalette`).
pub fn note_colors(note: &Note) -> Vec<[u8; 3]> {
    let mut counts: Vec<([u8; 3], usize)> = Vec::new();
    for page in &note.pages {
        for it in &page.items {
            let Item::Stroke(s) = it else { continue };
            if s.tool == "highlighter" || crate::pencil::is_pencil(s) {
                continue;
            }
            let c = [s.rgba[0], s.rgba[1], s.rgba[2]];
            match counts.iter_mut().find(|e| e.0 == c) {
                Some(e) => e.1 += 1,
                None => counts.push((c, 1)),
            }
        }
    }
    counts.sort_by_key(|e| std::cmp::Reverse(e.1)); // stable: equal counts keep the order first met
    counts.into_iter().map(|e| e.0).take(12).collect()
}
