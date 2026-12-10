// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! The fonts the flow is measured and drawn with: the families the phone bundles under
//! `assets/fonts/<family>/`, resolved from a face id, a weight and a slant as the phone's
//! `FontCatalog.kt` resolves them, and measured with skrifa so the desktop wraps lines where the
//! phone does. The files are read from a directory given at run time, on first use.
//!
//! Sizes are points, set at the phone's 150 px per 72 pt whatever the document dpi, as
//! `AndroidText.textPaint` sets them; lengths come back in those content pixels.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

/// Content px per point: the phone sets text at 150 dpi.
pub const POINTS_TO_PX: f64 = 150.0 / 72.0;

/// A font request: a size in points, a face id (one of the generic tokens "sans", "serif", "mono",
/// "hand", or a family name such as "Inter") and a weight and slant.
#[derive(Debug, Clone, PartialEq)]
pub struct FontSpec {
    pub point_size: f64,
    pub face: String,
    pub bold: bool,
    pub italic: bool,
}

impl FontSpec {
    pub fn new(point_size: f64, face: &str, bold: bool, italic: bool) -> FontSpec {
        FontSpec { point_size, face: face.into(), bold, italic }
    }

    /// The size text sets at, in content px.
    pub fn size_px(&self) -> f64 {
        self.point_size * POINTS_TO_PX
    }
}

/// How far a font reaches above and below its baseline, both positive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LineMetrics {
    pub ascent: f64,
    pub descent: f64,
}

impl LineMetrics {
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

/// A bundled family: its face id, its folder, and how its styles are made.
struct Family {
    id: &'static str,
    slug: &'static str,
    mono: bool,
    /// One upright and one italic file with a `wght` axis; bold is weight 700.
    variable: bool,
    has_italic: bool,
}

const fn fam(id: &'static str, slug: &'static str, mono: bool, variable: bool) -> Family {
    Family { id, slug, mono, variable, has_italic: true }
}

/// The phone's bundled families (`FontCatalog.BUNDLED`).
const BUNDLED: [Family; 19] = [
    fam("Fira Sans", "fira-sans", false, false),
    fam("Inter", "inter", false, true),
    fam("Lato", "lato", false, false),
    fam("Montserrat", "montserrat", false, true),
    fam("Nunito", "nunito", false, true),
    fam("Open Sans", "open-sans", false, true),
    fam("Poppins", "poppins", false, false),
    fam("Raleway", "raleway", false, true),
    fam("Roboto", "roboto", false, true),
    fam("Source Sans 3", "source-sans-3", false, true),
    fam("Ubuntu", "ubuntu", false, false),
    fam("Lora", "lora", false, true),
    fam("Playfair Display", "playfair-display", false, true),
    Family { id: "Fira Code", slug: "fira-code", mono: true, variable: true, has_italic: false },
    fam("IBM Plex Mono", "ibm-plex-mono", true, false),
    fam("JetBrains Mono", "jetbrains-mono", true, true),
    fam("Roboto Mono", "roboto-mono", true, true),
    fam("Source Code Pro", "source-code-pro", true, true),
    fam("Ubuntu Mono", "ubuntu-mono", true, false),
];

/// The bundled family standing in for a generic token. The phone takes these from the system:
/// its sans is Roboto itself; for serif (Noto Serif there), mono (Droid Sans Mono) and hand (a
/// cursive) the nearest bundled family stands in. Anything unknown is sans, as on the phone.
fn family_of(face: &str) -> &'static Family {
    let id = match face {
        "sans" | "hand" => "Roboto",
        "serif" => "Lora",
        "mono" => "Roboto Mono",
        other => other,
    };
    BUNDLED.iter().find(|f| f.id == id).unwrap_or(&BUNDLED[8])
}

/// The ids of the bundled families with whether each is monospaced, in the phone's order.
pub fn bundled_families() -> Vec<(&'static str, bool)> {
    BUNDLED.iter().map(|f| (f.id, f.mono)).collect()
}

/// The file a [FontSpec] draws from: [path], at weight [weight] on its `wght` axis when it is a
/// variable font, and with a slant to fake when the family has no italic of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct FontFile {
    pub path: PathBuf,
    pub weight: Option<f32>,
    pub fake_bold: bool,
    pub fake_italic: bool,
}

/// One loaded font file and the advances measured from it so far, per em, keyed by weight and
/// character.
struct Loaded {
    data: Arc<Vec<u8>>,
    advances: Mutex<HashMap<(u32, char), Option<f32>>>,
}

impl Loaded {
    fn font(&self) -> Option<FontRef<'_>> {
        FontRef::new(&self.data).ok()
    }

    /// The normalized design coordinates of [weight] in this font.
    fn coords(font: &FontRef, weight: Option<f32>) -> skrifa::instance::Location {
        match weight {
            Some(w) => font.axes().location([("wght", w)]),
            None => font.axes().location(std::iter::empty::<(&str, f32)>()),
        }
    }

    /// [ch]'s advance in ems, or None when the font has no glyph for it.
    fn advance_em(&self, ch: char, weight: Option<f32>) -> Option<f32> {
        let key = (weight.map_or(0, f32::to_bits), ch);
        if let Some(a) = self.advances.lock().ok().and_then(|m| m.get(&key).copied()) {
            return a;
        }
        let a = self.font().and_then(|font| {
            let gid = font.charmap().map(ch)?;
            let loc = Self::coords(&font, weight);
            // At one pixel per em the advance comes back in ems.
            font.glyph_metrics(Size::new(1.0), LocationRef::from(&loc)).advance_width(gid)
        });
        if let Ok(mut m) = self.advances.lock() {
            m.insert(key, a);
        }
        a
    }

    fn metrics_em(&self, weight: Option<f32>) -> Option<LineMetrics> {
        let font = self.font()?;
        let loc = Self::coords(&font, weight);
        let m = font.metrics(Size::new(1.0), LocationRef::from(&loc));
        Some(LineMetrics { ascent: m.ascent as f64, descent: -m.descent as f64 })
    }
}

/// Roboto's line metrics in ems, what text measures with when no font file can be read.
const FALLBACK_METRICS: LineMetrics = LineMetrics { ascent: 1900.0 / 2048.0, descent: 500.0 / 2048.0 };

/// Droid Sans Mono's line metrics in ems: the phone's generic monospace (`Typeface.MONOSPACE`).
const DROID_SANS_MONO: LineMetrics = LineMetrics { ascent: 1901.0 / 2048.0, descent: 483.0 / 2048.0 };

/// The phone's fonts, loaded from a directory holding one folder per family
/// (`<dir>/<family>/{regular,bold,italic,bolditalic}.ttf`) as the app's `assets/fonts` does.
/// Files load on first use and stay loaded. Missing files never fail: a family that cannot be
/// read measures as the sans face, and with no fonts at all text measures on Roboto-like
/// estimates, so layout always works. Safe to share between threads.
pub struct Fonts {
    dir: PathBuf,
    files: Mutex<HashMap<PathBuf, Option<Arc<Loaded>>>>,
}

impl Fonts {
    pub fn new(dir: impl AsRef<Path>) -> Fonts {
        Fonts { dir: dir.as_ref().to_path_buf(), files: Mutex::new(HashMap::new()) }
    }

    /// The directory the fonts load from.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file [font] draws from, as the phone's `FontCatalog.resolve` picks it: a variable
    /// family's upright or italic file at weight 400 or 700, a static family's
    /// regular/bold/italic/bolditalic file, and a faked slant for a family with no italic.
    pub fn resolve(&self, font: &FontSpec) -> FontFile {
        let f = family_of(&font.face);
        let dir = self.dir.join(f.slug);
        let fake_italic = font.italic && !f.has_italic;
        if f.variable {
            let name = if font.italic && f.has_italic { "italic" } else { "regular" };
            return FontFile { path: dir.join(format!("{name}.ttf")), weight: Some(if font.bold { 700.0 } else { 400.0 }), fake_bold: false, fake_italic };
        }
        let name = match (font.bold, font.italic) {
            (true, true) => "bolditalic",
            (true, false) => "bold",
            (false, true) => "italic",
            (false, false) => "regular",
        };
        FontFile { path: dir.join(format!("{name}.ttf")), weight: None, fake_bold: false, fake_italic }
    }

    fn load(&self, path: &Path) -> Option<Arc<Loaded>> {
        let mut files = self.files.lock().ok()?;
        files
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                let data = std::fs::read(path).ok()?;
                FontRef::new(&data).ok()?;
                Some(Arc::new(Loaded { data: Arc::new(data), advances: Mutex::new(HashMap::new()) }))
            })
            .clone()
    }

    /// The bytes of [file], for a renderer to draw with, or None when it cannot be read.
    pub fn data(&self, file: &FontFile) -> Option<Arc<Vec<u8>>> {
        self.load(&file.path).map(|l| l.data.clone())
    }

    /// Whether [font]'s own file could be read (else it measures as a fallback).
    pub fn is_loaded(&self, font: &FontSpec) -> bool {
        self.load(&self.resolve(font).path).is_some()
    }

    /// The fonts measuring falls back through: the face's own file, then the sans face's in the
    /// same weight and slant.
    fn chain(&self, font: &FontSpec) -> Vec<(Arc<Loaded>, Option<f32>)> {
        let own = self.resolve(font);
        let sans = self.resolve(&FontSpec { face: "sans".into(), ..font.clone() });
        let mut out = vec![];
        if let Some(l) = self.load(&own.path) {
            out.push((l, own.weight));
        }
        if sans.path != own.path {
            if let Some(l) = self.load(&sans.path) {
                out.push((l, sans.weight));
            }
        }
        out
    }

    /// Baseline metrics of [font] in content px; ascent plus descent is its line height.
    pub fn metrics(&self, font: &FontSpec) -> LineMetrics {
        let px = font.size_px();
        // The generic mono is drawn with Roboto Mono, but the phone's is Droid Sans Mono, whose
        // lines are lower: measure as the phone does, so code lines take its height (INTENTIONS 121).
        if font.face == "mono" {
            return LineMetrics { ascent: DROID_SANS_MONO.ascent * px, descent: DROID_SANS_MONO.descent * px };
        }
        let em = self.chain(font).first().and_then(|(l, w)| l.metrics_em(*w)).unwrap_or(FALLBACK_METRICS);
        LineMetrics { ascent: em.ascent * px, descent: em.descent * px }
    }

    /// The advance of each character of [text] in content px, as the phone's
    /// `TextMeasurer.advances` gives them, so their running sums are where each glyph sits. A
    /// character the face lacks measures in the sans face; a tab measures as a space.
    /// Kerning and ligatures are not applied.
    pub fn advances(&self, text: &str, font: &FontSpec) -> Vec<f64> {
        let px = font.size_px();
        let chain = self.chain(font);
        text.chars()
            .map(|c| {
                let c = if c == '\t' { ' ' } else { c };
                let em = chain.iter().find_map(|(l, w)| l.advance_em(c, *w));
                let em = em.or_else(|| chain.first().and_then(|(l, w)| l.advance_em('\u{fffd}', *w).or_else(|| l.advance_em('?', *w))));
                em.map_or_else(|| fallback_advance(c), f64::from) * px
            })
            .collect()
    }
}

/// A rough advance in ems for when no font can be read.
fn fallback_advance(c: char) -> f64 {
    match c {
        ' ' => 0.25,
        c if c.is_control() => 0.0,
        _ => 0.55,
    }
}
