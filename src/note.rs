// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! Reading `.xnote` files (docs/xnote-format/02 and 03) into something drawable. Read-only and
//! forgiving like the xnotes reader: unknown kinds and fields are skipped, missing ones defaulted.

use serde_json::Value;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

pub type Rgba = [u8; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    None,
    Lines,
    Dots,
    Grid,
}

/// A page's background, resolved: the page's own style over the note's over xnotes' defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub pattern: Pattern,
    pub spacing: f64,
    pub pattern_color: Rgba,
    /// None: the viewer's paper colour.
    pub page_color: Option<Rgba>,
    /// The key of the embedded template the page shows (not a built-in ruling), if any.
    pub template: Option<String>,
    /// The template's `accent` colour.
    pub accent: Rgba,
    /// The template's spacing parameter in content px, when a level sets it.
    pub template_spacing: Option<f64>,
    /// The template's other parameters (numbers, lengths in mm) and colour parameters.
    pub params: HashMap<String, f64>,
    pub colors: HashMap<String, Rgba>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub tool: String,
    pub rgba: Rgba,
    pub base_width: f64,
    pub pressure_enabled: bool,
    pub pressure_min_factor: f64,
    pub direction_strength: f64,
    /// `[x, y, pressure]` in content px.
    pub samples: Vec<[f64; 3]>,
    pub straight: bool,
    pub smooth_scale: f64,
    pub highlighter_alpha: Option<f64>,
    /// Taper pen: the width eases from full at the head to `taper_min_factor` of full at the tip.
    pub taper_enabled: bool,
    pub taper_min_factor: f64,
    /// Speed pen: elapsed ms at each sample (the samples' 4th element); empty when untimed.
    pub times: Vec<f64>,
    /// Speed pen: the width factor kept at pen-up for each sample (the 5th element); empty unless
    /// every sample has one.
    pub widths: Vec<f64>,
    /// Speed pen: how much fast travel thins the line (0 = not a speed stroke), the speed in dp/ms
    /// where it is thinnest, the blur of the width along the path (pen widths), and the gesture
    /// scale (zoom ÷ density at pen-down) that turns content px into dp.
    pub speed_strength: f64,
    pub speed_top: f64,
    pub speed_smoothing: f64,
    pub speed_scale: f64,
}

impl Default for Stroke {
    fn default() -> Self {
        Stroke {
            tool: "pen".into(),
            rgba: [0, 0, 0, 255],
            base_width: 3.0,
            pressure_enabled: true,
            pressure_min_factor: 0.35,
            direction_strength: 0.0,
            samples: Vec::new(),
            straight: false,
            smooth_scale: 1.0,
            highlighter_alpha: None,
            taper_enabled: false,
            taper_min_factor: 0.0,
            times: Vec::new(),
            widths: Vec::new(),
            speed_strength: 0.0,
            speed_top: crate::ink::SPEED_HI,
            speed_smoothing: crate::ink::DEFAULT_SPEED_SMOOTHING,
            speed_scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub text: String,
    pub rgba: Rgba,
    pub point_size: f64,
    /// sans, serif, mono, hand, or a custom font id.
    pub face: String,
}

/// Any shape, connector or drawn glyphs, as the outline to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub outline: Vec<[f64; 2]>,
    pub closed: bool,
    pub stroke: Rgba,
    pub width: f64,
    pub fill: Option<Rgba>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub asset: String,
    /// `[x, y, w, h]`, the box before rotation.
    pub rect: [f64; 4],
    /// Radians about the box centre.
    pub angle: f64,
    /// Quarter turns.
    pub orientation: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tape {
    pub points: Vec<[f64; 2]>,
    pub width: f64,
    pub rgba: Rgba,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Stroke(Stroke),
    Text(Text),
    Shape(Shape),
    Image(Image),
    Tape(Tape),
    /// A kind this viewer does not draw (audio, or one from a newer xnotes).
    Unknown(String),
}

/// Room the Insert space tool opened: [size] px from [at] down the page (or across, [sideways]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    pub at: f64,
    pub size: f64,
    pub sideways: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub pdf_page: Option<usize>,
    pub pdf_turn: u8,
    pub rooms: Vec<Room>,
    pub insets: [f64; 4],
    pub style: Style,
    pub items: Vec<Item>,
    /// Where the page's top left corner is in content px: (0, 0), except on a canvas, whose page
    /// reaches to the left of and above its origin when something is drawn there.
    pub origin: [f64; 2],
    /// On a canvas, the box `[x0, y0, x1, y1]` around what is on it (None when empty or paged).
    pub content: Option<[f64; 4]>,
    /// The note's cover (`cover: true`): the flow starts on the page after it.
    pub cover: bool,
}

#[derive(Debug, Clone)]
pub struct Note {
    pub created: Option<String>,
    /// An `.xcanvas`: one page without bounds of its own (see [canvas_extent]).
    pub canvas: bool,
    pub pages: Vec<Page>,
    /// ZIP entries other than the manifest, by name (shared with the document being edited).
    pub assets: HashMap<String, std::sync::Arc<Vec<u8>>>,
    pub pdf: Option<std::sync::Arc<Vec<u8>>>,
    /// Content px per inch (the manifest's `dpi`).
    pub dpi: f64,
    /// The templates the note carries (`templates/<key>.xtemplate` and packaged
    /// `assets/template-<key>.xtemplate`), by key. One that does not read is left out.
    pub templates: HashMap<String, std::sync::Arc<crate::template::Template>>,
}

const A4: (f64, f64) = (210.0 / 25.4 * 150.0, 297.0 / 25.4 * 150.0);
const LEGACY_GREEN: Rgba = [0, 230, 118, 255];

impl Page {
    /// The page as it was before any room was inserted: the size its PDF page fills.
    pub fn source_size(&self) -> (f64, f64) {
        let total = |sideways: bool| self.rooms.iter().filter(|r| r.sideways == sideways).map(|r| r.size).sum::<f64>();
        ((self.width - total(true)).max(1.0), (self.height - total(false)).max(1.0))
    }
}

impl Note {
    pub fn open(path: impl AsRef<Path>) -> Result<Note, String> {
        let p = path.as_ref();
        let bytes = std::fs::read(p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
        Note::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Note, String> {
        let bad = |why: &str| format!("not an xnotes document ({why})");
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| bad("not a ZIP file"))?;
        let mut manifest: Option<Value> = None;
        let mut assets = HashMap::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| bad(&e.to_string()))?;
            if f.is_dir() {
                continue;
            }
            let name = f.name().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).map_err(|e| bad(&e.to_string()))?;
            if name == "manifest.json" {
                manifest = Some(serde_json::from_slice(&data).map_err(|_| bad("manifest.json is not JSON"))?);
            } else {
                assets.insert(name, std::sync::Arc::new(data));
            }
        }
        let m = manifest.ok_or_else(|| bad("no manifest.json"))?;
        Note::from_parts(&m, assets)
    }

    /// The note in manifest [m], with the ZIP's other entries [assets].
    pub fn from_parts(m: &Value, mut assets: HashMap<String, std::sync::Arc<Vec<u8>>>) -> Result<Note, String> {
        let bad = |why: &str| format!("not an xnotes document ({why})");
        let canvas = match m.get("format").and_then(Value::as_str) {
            Some("xnote") => false,
            Some("xcanvas") => true,
            _ => return Err(bad("format is neither \"xnote\" nor \"xcanvas\"")),
        };
        if canvas {
            return Ok(canvas_note(m, assets));
        }
        let doc_style = m.get("style");
        // Notes from xnotes builds before 67 let pages borrow the note's template settings.
        let legacy = f(m.get("writer")).unwrap_or(0.0) < 67.0;
        let mut pages: Vec<Page> = Vec::new();
        for p in m.get("pages").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            let (mut w, mut h) = (f(p.get("width")).unwrap_or(A4.0), f(p.get("height")).unwrap_or(A4.1));
            if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
                (w, h) = pages.last().map_or(A4, |l| (l.width, l.height));
            }
            let items = p.get("items").and_then(Value::as_array).map(|v| v.iter().map(item).collect()).unwrap_or_default();
            let pdf_page = p.get("pdf_page").and_then(Value::as_f64).filter(|v| *v >= 0.0 && v.fract() == 0.0).map(|v| v as usize);
            let pdf_turn = if pdf_page.is_some() { (f(p.get("pdf_turn")).unwrap_or(0.0) as i64).rem_euclid(4) as u8 } else { 0 };
            let rooms = rooms(p.get("rooms"), w, h);
            let mut page = Page { width: w, height: h, pdf_page, pdf_turn, rooms, insets: [0.0; 4], style: style(p.get("style"), doc_style, legacy), items, origin: [0.0; 2], content: None, cover: p.get("cover").and_then(Value::as_bool).unwrap_or(false) };
            page.insets = insets(p.get("margins"), m.get("margins"), page.source_size());
            pages.push(page);
        }
        if pages.is_empty() {
            pages.push(Page { width: A4.0, height: A4.1, pdf_page: None, pdf_turn: 0, rooms: vec![], insets: [0.0; 4], style: style(None, doc_style, legacy), items: vec![], origin: [0.0; 2], content: None, cover: false });
        }
        // The PDF only counts when the manifest says the note has one (a stray file is ignored).
        let pdf = if m.get("has_pdf").and_then(Value::as_bool) == Some(true) { assets.remove("assets/source.pdf") } else { None };
        let mut templates = HashMap::new();
        for (name, bytes) in &assets {
            let key = name.strip_prefix("templates/").or_else(|| name.strip_prefix("assets/template-")).and_then(|k| k.strip_suffix(".xtemplate"));
            let Some(key) = key.filter(|k| template_key(k)) else { continue };
            if let Some(t) = read_template(bytes) {
                templates.insert(key.to_string(), t);
            }
        }
        let dpi = f(m.get("dpi")).filter(|d| *d > 0.0).unwrap_or(150.0);
        Ok(Note { created: m.get("created").and_then(Value::as_str).map(String::from), canvas: false, pages, assets, pdf, dpi, templates })
    }

    /// The template page [i] shows and the page it is laid out for, or None for a plain page or a
    /// built-in ruling (drawn by the viewer itself).
    pub fn template_page(&self, i: usize) -> Option<(std::sync::Arc<crate::template::Template>, crate::template::PageSpec)> {
        let page = self.pages.get(i)?;
        let st = &page.style;
        let t = self.templates.get(st.template.as_deref()?)?.clone();
        let mm = self.dpi / 25.4;
        let [ml, mt, mr, mb] = page.insets;
        let mut spec = crate::template::PageSpec::new(page.width / mm, page.height / mm);
        spec.paper = [-ml / mm, -mt / mm, (page.width + ml + mr) / mm, (page.height + mt + mb) / mm];
        spec.ink = st.pattern_color;
        spec.accent = st.accent;
        spec.numbers = st.params.clone();
        if let (Some(px), Some(p)) = (st.template_spacing, t.spacing_param()) {
            spec.numbers.insert(p.name.clone(), px / mm);
        }
        spec.colors = st.colors.clone();
        Some((t, spec))
    }
}

// --- values, forgiving like DocumentCodec's readers ---

fn f(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
    .filter(|x: &f64| x.is_finite())
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn b(v: Option<&Value>) -> Option<bool> {
    match v? {
        Value::Bool(b) => Some(*b),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn rgba(v: Option<&Value>) -> Option<Rgba> {
    let a = v?.as_array()?;
    if a.len() < 3 {
        return None;
    }
    let c = |i: usize, d: f64| f(a.get(i)).unwrap_or(d).clamp(0.0, 255.0) as u8;
    Some([c(0, 0.0), c(1, 0.0), c(2, 0.0), c(3, 255.0)])
}

fn pt(v: &Value) -> Option<[f64; 2]> {
    let a = v.as_array()?;
    Some([f(a.first())?, f(a.get(1))?])
}

fn pts(v: Option<&Value>) -> Option<Vec<[f64; 2]>> {
    let out: Vec<_> = v?.as_array()?.iter().filter_map(pt).collect();
    (out.len() >= 2).then_some(out)
}

/// [bytes] read as a template. The note is read again after every edit, so templates are kept by
/// content: the same file gives the same template, its decoded pictures included.
fn read_template(bytes: &[u8]) -> Option<std::sync::Arc<crate::template::Template>> {
    use std::hash::{Hash, Hasher};
    type Cache = std::sync::Mutex<HashMap<(u64, usize), Option<std::sync::Arc<crate::template::Template>>>>;
    static CACHE: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    let key = (h.finish(), bytes.len());
    let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
    if let Some(t) = cache.get(&key) {
        return t.clone();
    }
    if cache.len() >= 32 {
        cache.clear();
    }
    let t = crate::template::Template::from_bytes(bytes).ok().map(std::sync::Arc::new);
    cache.insert(key, t.clone());
    t
}

/// What a template key may look like (DocumentCodec.TEMPLATE_KEY).
fn template_key(k: &str) -> bool {
    (1..=64).contains(&k.len()) && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// The template a style level names: its `template`, else its built-in `pattern`.
fn level_key(v: Option<&Value>) -> Option<String> {
    let v = v?;
    let t = v.get("template").and_then(Value::as_str).filter(|k| template_key(k));
    let p = v.get("pattern").and_then(Value::as_str).filter(|k| matches!(*k, "none" | "lines" | "dots" | "grid"));
    t.or(p).map(String::from)
}

fn builtin(k: &str) -> bool {
    matches!(k, "lines" | "dots" | "grid")
}

fn style(page: Option<&Value>, doc: Option<&Value>, legacy: bool) -> Style {
    // The page's template, else the note's (PageStyle.kt: resolvedTemplate).
    let doc_key = level_key(doc).unwrap_or_else(|| "none".into());
    let key = level_key(page).unwrap_or_else(|| doc_key.clone());
    // A level's template settings belong to the template it shows: the note's reach a page only
    // while the page shows the same one. Older notes borrowed the colours always, and the spacing
    // and parameters between built-in rulings or from a note with none (keepBorrowedTemplateSettings).
    let same = doc_key == key;
    let doc_has_template = doc.and_then(|d| d.get("template").or_else(|| d.get("pattern"))).is_some_and(|v| !v.is_null());
    let borrow_colours = same || (legacy && key != "none");
    let borrow_rest = same || (legacy && key != "none" && (!doc_has_template || (builtin(&key) && builtin(&doc_key))));
    let field = |k: &str, borrow: bool| {
        page.and_then(|p| p.get(k)).filter(|v| !v.is_null()).or_else(|| if borrow { doc.and_then(|d| d.get(k)).filter(|v| !v.is_null()) } else { None })
    };
    let numbers = |v: Option<&Value>| -> HashMap<String, f64> { v.and_then(|v| v.get("params")).and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), f(Some(v))?))).collect()).unwrap_or_default() };
    let colours = |v: Option<&Value>| -> HashMap<String, Rgba> { v.and_then(|v| v.get("colors")).and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), rgba(Some(v))?))).collect()).unwrap_or_default() };
    let (mut params, mut colors) = if borrow_rest { (numbers(doc), colours(doc)) } else { (HashMap::new(), HashMap::new()) };
    params.extend(numbers(page));
    colors.extend(colours(page));
    let pattern = match key.as_str() {
        "lines" => Pattern::Lines,
        "dots" => Pattern::Dots,
        "grid" => Pattern::Grid,
        _ => Pattern::None,
    };
    let spacing = f(field("spacing", borrow_rest));
    Style {
        pattern,
        spacing: spacing.filter(|s| *s >= 4.0).unwrap_or(64.0),
        pattern_color: rgba(field("pattern_color", borrow_colours)).unwrap_or(crate::template::DEFAULT_INK),
        page_color: rgba(page.and_then(|p| p.get("page_color")).filter(|v| !v.is_null()).or_else(|| doc.and_then(|d| d.get("page_color")).filter(|v| !v.is_null()))),
        template: (!builtin(&key) && key != "none").then_some(key),
        accent: rgba(field("accent_color", borrow_colours)).unwrap_or(crate::template::DEFAULT_ACCENT),
        template_spacing: spacing,
        params,
        colors,
    }
}

fn item(v: &Value) -> Item {
    let kind = s(v, "kind").unwrap_or("");
    match kind {
        "stroke" => Item::Stroke(stroke(v)),
        "text" => {
            let p = v.get("pos").and_then(pt).unwrap_or([0.0, 0.0]);
            Item::Text(Text {
                x: p[0],
                y: p[1],
                width: f(v.get("width")).unwrap_or(300.0),
                text: s(v, "text").unwrap_or("").to_string(),
                rgba: rgba(v.get("rgba")).unwrap_or([236, 236, 236, 255]),
                point_size: f(v.get("point_size")).unwrap_or(13.0),
                face: s(v, "font_face").filter(|f| !f.is_empty()).unwrap_or("mono").to_string(),
            })
        }
        "shape" | "glyphs" | "fill" => Item::Shape(shape(v)),
        "image" => match (s(v, "asset"), v.get("rect").and_then(Value::as_array)) {
            (Some(asset), Some(r)) if r.len() >= 4 => Item::Image(Image {
                asset: asset.to_string(),
                rect: [f(r.first()).unwrap_or(0.0), f(r.get(1)).unwrap_or(0.0), f(r.get(2)).unwrap_or(0.0), f(r.get(3)).unwrap_or(0.0)],
                angle: f(v.get("angle")).unwrap_or(0.0),
                orientation: f(v.get("orientation")).unwrap_or(0.0) as i64,
            }),
            _ => Item::Unknown("image".into()),
        },
        "tape" => match pts(v.get("points")) {
            Some(points) => Item::Tape(Tape { points, width: f(v.get("width")).unwrap_or(36.0), rgba: rgba(v.get("rgba")).unwrap_or(LEGACY_GREEN) }),
            None => Item::Unknown("tape".into()),
        },
        other => Item::Unknown(other.to_string()),
    }
}

fn stroke(v: &Value) -> Stroke {
    let c = v.get("config");
    let cf = |k: &str| c.and_then(|c| c.get(k));
    let tool = s(v, "tool").unwrap_or("pen").to_string();
    // [x, y, pressure, ms, kept width]: the last two only on speed-pen ink.
    let raw: Vec<[f64; 5]> = v
        .get("samples")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some([f(p.first()).unwrap_or(0.0), f(p.get(1)).unwrap_or(0.0), f(p.get(2)).unwrap_or(1.0), f(p.get(3)).unwrap_or(0.0), f(p.get(4)).unwrap_or(0.0)])
                })
                .collect()
        })
        .unwrap_or_default();
    let samples: Vec<[f64; 3]> = raw.iter().map(|p| [p[0], p[1], p[2]]).collect();
    // As xnotes packs them: times when any is set, kept widths only when every sample has one.
    let times = if raw.iter().any(|p| p[3] != 0.0) { raw.iter().map(|p| p[3]).collect() } else { vec![] };
    let widths = if !raw.is_empty() && raw.iter().all(|p| p[4] > 0.0) { raw.iter().map(|p| p[4]).collect() } else { vec![] };
    Stroke {
        rgba: rgba(cf("rgba")).unwrap_or(LEGACY_GREEN),
        base_width: f(cf("base_width")).unwrap_or(3.0),
        pressure_enabled: b(cf("pressure_enabled")).unwrap_or(true),
        pressure_min_factor: f(cf("pressure_min_factor")).unwrap_or(0.35),
        direction_strength: f(cf("direction_strength")).unwrap_or(0.0),
        highlighter_alpha: (tool == "highlighter").then(|| f(cf("highlighter_alpha")).unwrap_or(0.35)),
        // Absent on legacy tapers: taper_length > 0 meant on, with the legacy 0.30 tip (ToolDefaults.LEGACY_TAPER_TIP).
        taper_enabled: b(cf("taper_enabled")).unwrap_or_else(|| f(cf("taper_length")).is_some_and(|l| l > 0.0)),
        taper_min_factor: f(cf("taper_min_factor")).unwrap_or(0.30),
        speed_strength: f(cf("speed_strength")).unwrap_or(0.0),
        speed_top: f(cf("speed_top")).unwrap_or(crate::ink::SPEED_HI),
        speed_smoothing: f(cf("speed_smoothing")).unwrap_or(crate::ink::DEFAULT_SPEED_SMOOTHING),
        speed_scale: f(v.get("speed_scale")).unwrap_or(1.0),
        samples,
        times,
        widths,
        straight: b(v.get("straight")).unwrap_or(false),
        smooth_scale: f(v.get("smooth_scale")).unwrap_or(1.0),
        tool,
    }
}

fn shape(v: &Value) -> Shape {
    let kind = s(v, "shape").unwrap_or("rectangle");
    let stroke = rgba(v.get("stroke_rgba")).unwrap_or(LEGACY_GREEN);
    let width = f(v.get("stroke_width")).unwrap_or(3.0);
    let fill = rgba(v.get("fill_rgba"));
    // Stand-ins, polygons, polylines and connectors carry the outline to draw (03-items.md).
    if let Some(points) = pts(v.get("points")) {
        let closed = kind != "polyline" && kind != "curve" && v.get("connector").is_none();
        return Shape { outline: points, closed, stroke, width, fill: if closed { fill } else { None } };
    }
    let a = v.get("start").and_then(pt).unwrap_or([0.0, 0.0]);
    let z = v.get("end").and_then(pt).unwrap_or([0.0, 0.0]);
    let (x0, y0, x1, y1) = (a[0].min(z[0]), a[1].min(z[1]), a[0].max(z[0]), a[1].max(z[1]));
    let (outline, closed) = match kind {
        "line" | "arrow" => (vec![a, z], false),
        "ellipse" | "circle" => {
            let (cx, cy, rx, ry) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
            ((0..64).map(|i| {
                let t = i as f64 / 64.0 * std::f64::consts::TAU;
                [cx + rx * t.cos(), cy + ry * t.sin()]
            }).collect(), true)
        }
        "triangle" => (vec![[(x0 + x1) / 2.0, y0], [x1, y1], [x0, y1]], true),
        // rectangle, and any kind this viewer does not know: its box, as old xnotes readers draw it.
        _ => (vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true),
    };
    Shape { outline, closed, stroke, width, fill: if closed { fill } else { None } }
}

/// A page's inserted room, the broken entries dropped and the rest kept in order, apart and leaving
/// the page some size of its own (DocumentCodec.roomsWithin).
fn rooms(v: Option<&Value>, w: f64, h: f64) -> Vec<Room> {
    let mut all: Vec<Room> = v
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|r| {
                    let (at, size) = (f(r.get("at"))?, f(r.get("size"))?);
                    (size > 0.0).then_some(Room { at, size, sideways: b(r.get("sideways")).unwrap_or(false) })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut out = Vec::new();
    for sideways in [false, true] {
        let room = if sideways { w } else { h };
        let (mut total, mut end) = (0.0, f64::NEG_INFINITY);
        all.sort_by(|a, b| a.at.total_cmp(&b.at));
        for r in all.iter().filter(|r| r.sideways == sideways) {
            if r.at <= end || total + r.size >= room {
                continue;
            }
            out.push(*r);
            total += r.size;
            end = r.at + r.size;
        }
    }
    out
}

/// Margins as content px [left, top, right, bottom]: each edge the page's own value, else the
/// note's, as a fraction (0..1) of the source width or height (PageMargins.kt, Page.insets).
fn insets(page: Option<&Value>, doc: Option<&Value>, (sw, sh): (f64, f64)) -> [f64; 4] {
    let edge = |k: &str, of: f64| {
        let v = page.and_then(|p| p.get(k)).filter(|v| !v.is_null()).or_else(|| doc.and_then(|d| d.get(k)).filter(|v| !v.is_null()));
        f(v).unwrap_or(0.0).clamp(0.0, 1.0) * of
    };
    [edge("left", sw), edge("top", sh), edge("right", sw), edge("bottom", sh)]
}

/// Room left around what is on a canvas, to draw on (content px).
const CANVAS_ROOM: f64 = 600.0;
/// A canvas page's edges move in steps of this, so they stay put while drawing near them.
const CANVAS_STEP: f64 = 256.0;
/// The smallest canvas page: a landscape sheet's worth to start on.
const CANVAS_MIN: [f64; 2] = [2048.0, 1536.0];

/// The page a canvas is shown as, `[x0, y0, x1, y1]` in content px: from (0, 0), or further left or
/// up when something is drawn there, to past everything on it, with room around to draw on.
pub fn canvas_extent(bounds: Option<[f64; 4]>) -> [f64; 4] {
    let Some([bx0, by0, bx1, by1]) = bounds else { return [0.0, 0.0, CANVAS_MIN[0], CANVAS_MIN[1]] };
    let lo = |b: f64| if b < 0.0 { ((b - CANVAS_ROOM) / CANVAS_STEP).floor() * CANVAS_STEP } else { 0.0 };
    let hi = |b: f64, min: f64| (((b + CANVAS_ROOM) / CANVAS_STEP).ceil() * CANVAS_STEP).max(min);
    [lo(bx0), lo(by0), hi(bx1, CANVAS_MIN[0]), hi(by1, CANVAS_MIN[1])]
}

/// A canvas manifest (`items` at the top, or the one page [crate::doc::Doc] edits it as) as a note
/// of one page.
fn canvas_note(m: &Value, assets: HashMap<String, std::sync::Arc<Vec<u8>>>) -> Note {
    let raw: &[Value] = m
        .get("items")
        .or_else(|| m.get("pages").and_then(|p| p.get(0)).and_then(|p| p.get("items")))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut bounds: Option<[f64; 4]> = None;
    for it in raw {
        if let Some([x, y, w, h]) = crate::doc::bbox(it) {
            let b = bounds.get_or_insert([x, y, x + w, y + h]);
            *b = [b[0].min(x), b[1].min(y), b[2].max(x + w), b[3].max(y + h)];
        }
    }
    let [x0, y0, x1, y1] = canvas_extent(bounds);
    let bg = m.get("background");
    let get = |k: &str| bg.and_then(|b| b.get(k)).cloned().unwrap_or(Value::Null);
    let level = serde_json::json!({"pattern": get("pattern"), "spacing": get("spacing"), "pattern_color": get("pattern_color"), "page_color": get("paper_color")});
    let page = Page {
        width: x1 - x0,
        height: y1 - y0,
        pdf_page: None,
        pdf_turn: 0,
        rooms: vec![],
        insets: [0.0; 4],
        style: style(Some(&level), None, false),
        items: raw.iter().map(item).collect(),
        origin: [x0, y0],
        content: bounds,
        cover: false,
    };
    let dpi = f(m.get("dpi")).filter(|d| *d > 0.0).unwrap_or(150.0);
    Note { created: m.get("created").and_then(Value::as_str).map(String::from), canvas: true, pages: vec![page], assets, pdf: None, dpi, templates: HashMap::new() }
}
