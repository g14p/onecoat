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
    /// The pen's speed settings (the other tools have none).
    pub speed: SpeedPen,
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
    ([0xff, 0x30, 0x30], "Red", "Rot"),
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
            Kind::Pen => Brush { kind: self, rgba: [0, 0, 0, 255], width: 3.0, speed: SpeedPen::default() },
            Kind::Pencil => Brush { kind: self, rgba: [0x45, 0x45, 0x45, 255], width: 2.0, speed: SpeedPen::default() },
            Kind::Highlighter => Brush { kind: self, rgba: [0xff, 0xff, 0x00, 255], width: 16.0, speed: SpeedPen::default() },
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

/// A colour for text in the menu: the colour (None: automatic / no highlight), English, German.
pub type TextColor = (Option<[u8; 3]>, &'static str, &'static str);

fn with_pen_colors(first: &[TextColor]) -> Vec<TextColor> {
    let mut out = first.to_vec();
    for &(rgb, en, de) in PEN_COLORS {
        if !out.iter().any(|c| c.0 == Some(rgb)) {
            out.push((Some(rgb), en, de));
        }
    }
    out
}

/// The text colours: the ones offered before (notes use them), then every pen colour (owner).
pub fn text_colors() -> Vec<TextColor> {
    with_pen_colors(&[
        (None, "Automatic", "Automatisch"),
        (Some([0x21, 0x21, 0x21]), "Black", "Schwarz"),
        (Some([0x75, 0x75, 0x75]), "Grey", "Grau"),
        (Some([0xd3, 0x2f, 0x2f]), "Red", "Rot"),
        (Some([0xef, 0x6c, 0x00]), "Orange", "Orange"),
        (Some([0x2e, 0x7d, 0x32]), "Green", "Grün"),
        (Some([0x15, 0x65, 0xc0]), "Blue", "Blau"),
        (Some([0x6a, 0x1b, 0x9a]), "Purple", "Lila"),
    ])
}

/// The highlight colours behind text: the light ones offered before, then every pen colour (owner).
pub fn text_highlights() -> Vec<TextColor> {
    with_pen_colors(&[
        (None, "None", "Keine"),
        (Some([0xff, 0xeb, 0x3b]), "Yellow", "Gelb"),
        (Some([0xb9, 0xf6, 0xca]), "Light green", "Hellgrün"),
        (Some([0xb3, 0xe5, 0xfc]), "Light blue", "Hellblau"),
        (Some([0xf8, 0xbb, 0xd0]), "Pink", "Rosa"),
    ])
}

/// The speed fountain pen's strength: xnotes' Speed pen default (ToolDefaults, `speedStrength`).
pub const SPEED_STRENGTH: f64 = 0.8;

/// xnotes' width range for its pens (ToolConversions.widthRange), in content px.
pub const PEN_WIDTH_RANGE: std::ops::RangeInclusive<f64> = 1.0..=20.0;

/// The speed pen's settings, as xnotes keeps them (ToolConfig): how much fast travel thins the
/// line ([strength], 0 to 0.92), how far along the path its width changes are blurred, in pen
/// widths ([smoothing], 0 to 1), and the speed in dp/ms where it is thinnest ([top]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedPen {
    pub strength: f64,
    pub smoothing: f64,
    pub top: f64,
}

impl Default for SpeedPen {
    fn default() -> Self {
        SpeedPen { strength: SPEED_STRENGTH, smoothing: crate::ink::DEFAULT_SPEED_SMOOTHING, top: crate::ink::SPEED_HI }
    }
}

/// The sliders are xnotes' own (Popups, ToolConversions), each 0 to 100.
impl SpeedPen {
    /// THINNING: higher thins more at speed.
    pub fn thinning(&self) -> f64 {
        (self.strength / 0.92 * 100.0).clamp(0.0, 100.0)
    }
    pub fn set_thinning(&mut self, v: f64) {
        self.strength = v.clamp(0.0, 100.0) / 100.0 * 0.92;
    }
    /// SMOOTHING: the blur along the path.
    pub fn smoothing_slider(&self) -> f64 {
        (self.smoothing * 100.0).clamp(0.0, 100.0)
    }
    pub fn set_smoothing(&mut self, v: f64) {
        self.smoothing = v.clamp(0.0, 100.0) / 100.0;
    }
    /// TOP SPEED: log-scaled from a third of xnotes' default to three times it, 50 = the default.
    pub fn top_speed(&self) -> f64 {
        if self.top > 0.0 {
            (50.0 + 50.0 * (self.top / crate::ink::SPEED_HI).ln() / 3f64.ln()).clamp(0.0, 100.0)
        } else {
            0.0
        }
    }
    pub fn set_top_speed(&mut self, v: f64) {
        self.top = crate::ink::SPEED_HI * 3f64.powf((v.clamp(0.0, 100.0) - 50.0) / 50.0);
    }
    /// Kept in the ranges the sliders reach.
    pub fn clamped(self) -> SpeedPen {
        let d = SpeedPen::default();
        let ok = |x: f64, lo: f64, hi: f64, def: f64| if x.is_finite() { x.clamp(lo, hi) } else { def };
        SpeedPen {
            strength: ok(self.strength, 0.0, 0.92, d.strength),
            smoothing: ok(self.smoothing, 0.0, 1.0, d.smoothing),
            top: ok(self.top, crate::ink::SPEED_HI / 3.0, crate::ink::SPEED_HI * 3.0, d.top),
        }
    }
}

/// When the pointer passed each of [points] (ms from the first, whole ms), from [clock]: the
/// pointer's positions as they came, each with its time in ms. A sample between two of them (the
/// capture curves through fast strokes) takes the time of its place along the way.
pub fn times_along(points: &[[f64; 3]], clock: &[(f64, [f64; 2])]) -> Vec<f64> {
    let n = points.len();
    if clock.len() < 2 || n == 0 {
        return vec![0.0; n];
    }
    let mut arc = vec![0.0; clock.len()];
    for k in 1..clock.len() {
        arc[k] = arc[k - 1] + (clock[k].1[0] - clock[k - 1].1[0]).hypot(clock[k].1[1] - clock[k - 1].1[1]);
    }
    let mut along = vec![0.0; n];
    for i in 1..n {
        along[i] = along[i - 1] + (points[i][0] - points[i - 1][0]).hypot(points[i][1] - points[i - 1][1]);
    }
    let (total, length) = (arc[arc.len() - 1], along[n - 1]);
    let t0 = clock[0].0;
    let mut k = 1;
    along
        .iter()
        .map(|&a| {
            let want = if length > 0.0 { a / length * total } else { 0.0 };
            while k < clock.len() - 1 && arc[k] < want {
                k += 1;
            }
            let (a0, a1) = (arc[k - 1], arc[k]);
            let f = if a1 > a0 { ((want - a0) / (a1 - a0)).clamp(0.0, 1.0) } else { 1.0 };
            (clock[k - 1].0 + f * (clock[k].0 - clock[k - 1].0) - t0).max(0.0).round()
        })
        .collect()
}

/// The pointer's positions as they came, each with its time in ms.
pub type Clock = Vec<(f64, [f64; 2])>;

/// A sample line for the pen's menu, [w] by [h] px: a wave written slowly at the ends and fast in
/// the middle (from 0.03 up to 0.9 px a ms, a bit past xnotes' default top speed), so the whole
/// range of the thinning shows. Its
/// points and the pointer's clock, as a stroke being drawn has them.
pub fn preview_line(w: f64, h: f64) -> (Vec<[f64; 3]>, Clock) {
    let n = 60;
    let mut pts = Vec::with_capacity(n);
    let mut clock = Vec::with_capacity(n);
    let mut t = 0.0;
    for i in 0..n {
        let u = i as f64 / (n - 1) as f64;
        let p = [4.0 + u * (w - 8.0), h / 2.0 + (u * std::f64::consts::TAU * 1.5).sin() * (h / 2.0 - 4.0)];
        if let Some(&(_, q)) = clock.last() {
            let q: [f64; 2] = q;
            let speed = 0.03 + 0.87 * (u * std::f64::consts::PI).sin().powi(2);
            t += ((p[0] - q[0]).hypot(p[1] - q[1]) / speed).max(1.0);
        }
        pts.push([p[0], p[1], 0.5]);
        clock.push((t, p));
    }
    (pts, clock)
}

/// The stroke item [b] draws through [samples] (`[x, y, pressure]`, content px), untimed.
pub fn stroke(b: &Brush, samples: &[[f64; 3]]) -> Value {
    stroke_timed(b, samples, &[], 1.0)
}

/// The stroke item [b] draws through [samples], the pointer passing them at [times] (ms from the
/// first; empty: not known) at [speed_scale] screen points a content px. The pen is xnotes' Speed
/// pen (INTENTIONS 99): its samples carry their times and the widths kept at pen-up, as xnotes
/// writes them, so the phone draws it as drawn here.
pub fn stroke_timed(b: &Brush, samples: &[[f64; 3]], times: &[f64], speed_scale: f64) -> Value {
    stroke_with(b, samples, times, speed_scale, &b.speed)
}

/// As [stroke_timed], the pen with the speed pen's settings [speed] (the owner's, from the
/// settings window), written into the stroke as xnotes writes them.
pub fn stroke_with(b: &Brush, samples: &[[f64; 3]], times: &[f64], speed_scale: f64, speed: &SpeedPen) -> Value {
    let pts: Vec<Value> = samples.iter().map(|p| json!([round(p[0], 2), round(p[1], 2), round(p[2].clamp(0.0, 1.0), 3)])).collect();
    // No pressure from mouse or touchpad yet: the stroke keeps its width all along.
    let (tool, config) = match b.kind {
        Kind::Pen => {
            let rgba = [b.rgba[0], b.rgba[1], b.rgba[2], 255];
            let timed = times.len() == samples.len() && times.iter().any(|t| *t != 0.0);
            let st = crate::note::Stroke {
                tool: "speed".into(),
                rgba,
                base_width: b.width,
                pressure_enabled: false,
                samples: samples.iter().map(|p| [round(p[0], 2), round(p[1], 2), round(p[2].clamp(0.0, 1.0), 3)]).collect(),
                times: if timed { times.iter().map(|t| t.round()).collect() } else { vec![] },
                speed_strength: speed.strength,
                speed_smoothing: speed.smoothing,
                speed_top: speed.top,
                speed_scale,
                ..Default::default()
            };
            // As xnotes writes a speed stroke: time as the 4th element of every sample, and the
            // widths worked out at pen-up as the 5th when it is timed.
            let widths = if timed { crate::ink::speed_widths(&st) } else { vec![] };
            let pts: Vec<Value> = st
                .samples
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let t = st.times.get(i).copied().unwrap_or(0.0);
                    match widths.get(i) {
                        Some(w) if *w > 0.0 => json!([p[0], p[1], p[2], t, round(*w, 3)]),
                        _ => json!([p[0], p[1], p[2], t]),
                    }
                })
                .collect();
            let mut config = json!({"base_width": b.width, "pressure_enabled": false, "pressure_min_factor": 0.35, "direction_strength": 0.0, "rgba": rgba, "speed_strength": speed.strength});
            // As xnotes: the two only when they differ from its defaults.
            let d = SpeedPen::default();
            if speed.smoothing != d.smoothing {
                config["speed_smoothing"] = json!(speed.smoothing);
            }
            if speed.top != d.top {
                config["speed_top"] = json!(speed.top);
            }
            return json!({"kind": "stroke", "tool": "speed", "config": config, "samples": pts, "speed_scale": speed_scale});
        }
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
