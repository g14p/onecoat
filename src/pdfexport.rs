// SPDX-License-Identifier: GPL-3.0-or-later
//! A note as a PDF (INTENTIONS 96, 98), the way xnotes exports one: a PDF page per page of the
//! note, ink as vector paths and typed text as real text that can be selected, copied and searched.
//! Written by hand (PDF 1.4), like the shortcuts sheet (shortcutpdf.rs).
//!
//! - Strokes (pen, pencil, highlighter) are their ribbon's outline (ink.rs) filled once in their
//!   colour and opacity; a stroke of even width is one stroked line with round ends. One paint per
//!   stroke, so a translucent stroke crossing itself stays one even layer, as on screen. Pencil is
//!   a plain translucent grey line here, as on the phone (no grain).
//! - Text (the flow and text boxes) is set in Type 3 fonts made from the same font files' glyph
//!   outlines (the weight on a variable font's axis; italic and bold faked as on screen), each with
//!   a ToUnicode map so it reads back as the characters typed. Only the glyphs used are written.
//! - The imported PDF page under a page and a template are pictures at 300 dpi; the PDF page's own
//!   text is laid over its picture, invisible, so it can be selected and searched as well.

use crate::flowfonts::Fonts;
use crate::flowlayout::FlowFrame;
use crate::note::{Item, Note, Page, Pattern};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Arc;

/// Picture px per content px for what stays a picture (the PDF page, a template): 300 dpi.
pub const PICTURE_SCALE: f64 = 2.0;
/// Most pixels such a picture may have (a huge canvas gets a coarser one).
const MAX_PIXELS: f64 = 60_000_000.0;
/// Fake italic: x shifted by this much per unit of height, as on screen.
const SLANT: f32 = 0.2;
/// Fake bold: the glyph drawn again this far to the right, per em, as on screen.
const BOLD_SHIFT: f32 = 0.035;

type Rgba = [u8; 4];

/// The paper of [page] (margins included) in content px: `(x, y, w, h)`, x and y where content
/// px (0, 0) is relative to the paper's corner, negated.
pub fn paper_of(page: &Page) -> (f64, f64, f64, f64) {
    let [ml, mt, mr, mb] = page.insets;
    let [ox, oy] = page.origin;
    (ml - ox, mt - oy, page.width + ml + mr, page.height + mt + mb)
}

/// A number for a content stream: at most 2 decimals, no trailing zeros.
fn n(v: f64) -> String {
    let s = format!("{:.2}", (v * 100.0).round() / 100.0);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.to_string() }
}

/// A colour channel 0..1, to 3 decimals (2 would shift a channel by up to one step in 255).
fn channel(v: u8) -> String {
    let s = format!("{:.3}", v as f64 / 255.0);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() { "0".into() } else { s.to_string() }
}

fn rgb(c: Rgba) -> String {
    format!("{} {} {}", channel(c[0]), channel(c[1]), channel(c[2]))
}

/// [s] as a PDF text string (UTF-16BE with a byte order mark, so any title reads).
fn text_string(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for u in s.encode_utf16() {
        let _ = write!(out, "{u:04X}");
    }
    out.push('>');
    out
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    let _ = enc.write_all(data);
    enc.finish().unwrap_or_default()
}

/// The file's objects, numbered from 1.
#[derive(Default)]
struct Objects {
    bodies: Vec<Vec<u8>>,
}

impl Objects {
    fn reserve(&mut self) -> usize {
        self.bodies.push(vec![]);
        self.bodies.len()
    }
    fn set(&mut self, id: usize, body: impl Into<Vec<u8>>) {
        self.bodies[id - 1] = body.into();
    }
    fn add(&mut self, body: impl Into<Vec<u8>>) -> usize {
        let id = self.reserve();
        self.set(id, body);
        id
    }
    /// A deflated stream object; [dict] holds the entries besides the filter and length.
    fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let z = deflate(data);
        let mut body = format!("<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n", z.len()).into_bytes();
        body.extend_from_slice(&z);
        body.extend_from_slice(b"\nendstream");
        self.add(body)
    }
    fn finish(self, root: usize, info: usize) -> Vec<u8> {
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut offsets = vec![];
        for (i, b) in self.bodies.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(b);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
        for o in &offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root {root} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).as_bytes());
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Fonts

/// Which outlines a face draws: its file's data, the weight on its axis, faked slant and bold.
/// An `invisible` face has empty glyphs: the imported PDF page's text, laid over its picture.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FaceKey {
    data: usize,
    weight: Option<u32>,
    slant: bool,
    bold: bool,
    invisible: bool,
}

/// One Type 3 font: up to 255 characters, code 1 upward.
struct Type3 {
    name: String,
    id: usize,
    chars: Vec<char>,
}

struct Face {
    key: FaceKey,
    fonts: Vec<Type3>,
    codes: HashMap<char, (usize, u8)>,
    /// Advance per character, 1000 units an em.
    widths: HashMap<char, f32>,
}

/// The fonts a document uses, filled as pages set text and written out at the end.
#[derive(Default)]
struct FontBank {
    datas: Vec<Arc<Vec<u8>>>,
    faces: Vec<Face>,
    count: usize,
}

fn location(font: &skrifa::FontRef, weight: Option<u32>) -> skrifa::instance::Location {
    use skrifa::MetadataProvider;
    match weight {
        Some(w) => font.axes().location([("wght", w as f32)]),
        None => font.axes().location(std::iter::empty::<(&str, f32)>()),
    }
}

impl FontBank {
    fn face(&mut self, data: &Arc<Vec<u8>>, weight: Option<f32>, slant: bool, bold: bool, invisible: bool) -> usize {
        let d = match self.datas.iter().position(|x| Arc::ptr_eq(x, data) || x.as_slice() == data.as_slice()) {
            Some(i) => i,
            None => {
                self.datas.push(data.clone());
                self.datas.len() - 1
            }
        };
        let key = FaceKey { data: d, weight: weight.map(|w| w.round() as u32), slant, bold, invisible };
        if let Some(i) = self.faces.iter().position(|f| f.key == key) {
            return i;
        }
        self.faces.push(Face { key, fonts: vec![], codes: HashMap::new(), widths: HashMap::new() });
        self.faces.len() - 1
    }

    /// [c]'s advance in face [face], 1000 units an em.
    fn width(&mut self, face: usize, c: char) -> f32 {
        use skrifa::MetadataProvider;
        if let Some(w) = self.faces[face].widths.get(&c) {
            return *w;
        }
        let key = self.faces[face].key;
        let w = skrifa::FontRef::new(&self.datas[key.data]).ok().map_or(0.0, |font| {
            let loc = location(&font, key.weight);
            let gid = font.charmap().map(c).unwrap_or_default();
            font.glyph_metrics(skrifa::instance::Size::new(1000.0), &loc).advance_width(gid).unwrap_or(0.0)
        });
        self.faces[face].widths.insert(c, w);
        w
    }

    /// The font (name, object id) and code for [c] in face [face].
    fn code(&mut self, objs: &mut Objects, face: usize, c: char) -> (String, usize, u8) {
        let f = &mut self.faces[face];
        if let Some(&(i, code)) = f.codes.get(&c) {
            return (f.fonts[i].name.clone(), f.fonts[i].id, code);
        }
        if f.fonts.last().is_none_or(|t| t.chars.len() >= 255) {
            self.count += 1;
            f.fonts.push(Type3 { name: format!("F{}", self.count), id: objs.reserve(), chars: vec![] });
        }
        let i = f.fonts.len() - 1;
        let t = &mut f.fonts[i];
        t.chars.push(c);
        let code = t.chars.len() as u8;
        f.codes.insert(c, (i, code));
        (t.name.clone(), t.id, code)
    }

    fn write(&self, objs: &mut Objects) {
        for f in &self.faces {
            let Ok(font) = skrifa::FontRef::new(&self.datas[f.key.data]) else { continue };
            for t in &f.fonts {
                write_type3(objs, &font, &f.key, t);
            }
        }
    }
}

/// Glyph outlines as content-stream path operators, in glyph space (1000 units an em, y up).
struct GlyphPen {
    ops: String,
    slant: f32,
    at: (f32, f32),
}

impl GlyphPen {
    fn pt(&mut self, x: f32, y: f32) {
        let _ = write!(self.ops, "{} {} ", n((x + y * self.slant) as f64), n(y as f64));
    }
}

impl skrifa::outline::OutlinePen for GlyphPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = (x, y);
        self.pt(x, y);
        self.ops.push_str("m\n");
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.at = (x, y);
        self.pt(x, y);
        self.ops.push_str("l\n");
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        // As a cubic: its controls two thirds of the way from the ends to the quadratic's control.
        let (x0, y0) = self.at;
        self.curve_to(x0 + 2.0 / 3.0 * (cx - x0), y0 + 2.0 / 3.0 * (cy - y0), x + 2.0 / 3.0 * (cx - x), y + 2.0 / 3.0 * (cy - y), x, y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.at = (x, y);
        self.pt(cx0, cy0);
        self.pt(cx1, cy1);
        self.pt(x, y);
        self.ops.push_str("c\n");
    }
    fn close(&mut self) {
        self.ops.push_str("h\n");
    }
}

/// A Type 3 font for [t]'s characters, drawn from [font]'s outlines; its glyphs take the text's
/// colour (`d0`). With a ToUnicode map, so the text reads back as typed.
fn write_type3(objs: &mut Objects, font: &skrifa::FontRef, key: &FaceKey, t: &Type3) {
    use skrifa::MetadataProvider;
    let loc = location(font, key.weight);
    let size = skrifa::instance::Size::new(1000.0);
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(size, &loc);
    let outlines = font.outline_glyphs();
    let mut procs = String::new();
    let mut widths = vec![];
    for (i, &c) in t.chars.iter().enumerate() {
        let gid = charmap.map(c).unwrap_or_default();
        let w = metrics.advance_width(gid).unwrap_or(0.0);
        widths.push(n(w as f64));
        let mut ops = format!("{} 0 d0\n", n(w as f64));
        if !key.invisible {
            let mut pen = GlyphPen { ops: String::new(), slant: if key.slant { SLANT } else { 0.0 }, at: (0.0, 0.0) };
            if let Some(g) = outlines.get(gid) {
                let _ = g.draw(skrifa::outline::DrawSettings::unhinted(size, &loc), &mut pen);
            }
            if !pen.ops.is_empty() {
                ops.push_str(&pen.ops);
                ops.push_str("f\n");
                if key.bold {
                    let _ = write!(ops, "1 0 0 1 {} 0 cm\n{}f\n", n((BOLD_SHIFT * 1000.0) as f64), pen.ops);
                }
            }
        }
        let id = objs.stream("", ops.as_bytes());
        let _ = write!(procs, "/g{} {id} 0 R ", i + 1);
    }
    let names: Vec<String> = (1..=t.chars.len()).map(|i| format!("/g{i}")).collect();
    let mut cmap = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange\n");
    for chunk in t.chars.chunks(100).enumerate() {
        let (k, cs) = chunk;
        let _ = writeln!(cmap, "{} beginbfchar", cs.len());
        for (j, c) in cs.iter().enumerate() {
            let mut u = String::new();
            let mut buf = [0u16; 2];
            for v in c.encode_utf16(&mut buf) {
                let _ = write!(u, "{v:04X}");
            }
            let _ = writeln!(cmap, "<{:02X}> <{u}>", k * 100 + j + 1);
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
    let to_unicode = objs.stream("", cmap.as_bytes());
    let body = format!(
        "<< /Type /Font /Subtype /Type3 /Name /{} /FontBBox [-1000 -1000 2000 2000] /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << {procs}>> /Encoding << /Type /Encoding /Differences [1 {}] >> /FirstChar 1 /LastChar {} /Widths [{}] /ToUnicode {to_unicode} 0 R /Resources << >> >>",
        t.name,
        names.join(" "),
        t.chars.len(),
        widths.join(" ")
    );
    objs.set(t.id, body);
}

// ---------------------------------------------------------------------------------------------
// A page's content

/// A page being written: its content stream (content px, y down) and what it uses.
struct PageOut<'a> {
    ops: String,
    objs: &'a mut Objects,
    bank: &'a mut FontBank,
    alphas: &'a mut HashMap<u16, usize>,
    used_alphas: BTreeSet<u16>,
    fonts: BTreeSet<(String, usize)>,
    images: Vec<usize>,
}

impl PageOut<'_> {
    /// Fill and stroke colour [c], at its alpha times [alpha].
    fn color(&mut self, c: Rgba, alpha: f64) {
        let a = ((c[3] as f64 / 255.0 * alpha).clamp(0.0, 1.0) * 1000.0).round() as u16;
        if a < 1000 {
            if !self.alphas.contains_key(&a) {
                let id = self.objs.add(format!("<< /Type /ExtGState /ca {0} /CA {0} >>", n(a as f64 / 1000.0)));
                self.alphas.insert(a, id);
            }
            self.used_alphas.insert(a);
            let _ = write!(self.ops, "/A{a} gs ");
        }
        let c = rgb(c);
        let _ = writeln!(self.ops, "{c} rg {c} RG");
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let _ = write!(self.ops, "{} {} {} {} re ", n(x), n(y), n(w), n(h));
    }

    fn circle(&mut self, cx: f64, cy: f64, r: f64, clockwise: bool) {
        let k = 0.5523 * r;
        let s = if clockwise { -1.0 } else { 1.0 };
        let p = |x: f64, y: f64| format!("{} {}", n(cx + x), n(cy + s * y));
        let _ = write!(
            self.ops,
            "{} m {} {} {} c {} {} {} c {} {} {} c {} {} {} c h ",
            p(r, 0.0),
            p(r, k), p(k, r), p(0.0, r),
            p(-k, r), p(-r, k), p(-r, 0.0),
            p(-r, -k), p(-k, -r), p(0.0, -r),
            p(k, -r), p(r, -k), p(r, 0.0)
        );
    }

    fn polyline(&mut self, pts: &[[f64; 2]]) {
        for (i, p) in pts.iter().enumerate() {
            let _ = write!(self.ops, "{} {} {} ", n(p[0]), n(p[1]), if i == 0 { "m" } else { "l" });
        }
    }

    /// An image XObject drawn into the unit square, top row at the top.
    fn image(&mut self, id: usize) -> String {
        self.images.push(id);
        format!("/I{id} Do")
    }

    /// [text] set in face [face] at [size] px from (x, baseline); [advances] (px, one a character)
    /// place each, or the font's own advances when None.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, face: usize, text: &str, size: f64, x: f64, baseline: f64, color: Rgba, advances: Option<&[f64]>) {
        if text.is_empty() || size <= 0.0 {
            return;
        }
        let invisible = self.bank.faces[face].key.invisible;
        self.ops.push_str("q ");
        if invisible {
            self.ops.push_str("3 Tr ");
        } else {
            self.color(color, 1.0);
        }
        let _ = write!(self.ops, "BT {} 0 0 {} {} {} Tm ", n(size), n(-size), n(x), n(baseline));
        let mut font: Option<String> = None;
        let mut pending = String::new();
        let flush = |ops: &mut String, pending: &mut String| {
            if !pending.is_empty() {
                let _ = write!(ops, "[{pending}] TJ ");
                pending.clear();
            }
        };
        for (i, c) in text.chars().enumerate() {
            if c == '\n' || c == '\r' {
                continue;
            }
            let (name, id, code) = self.bank.code(self.objs, face, c);
            self.fonts.insert((name.clone(), id));
            if font.as_deref() != Some(&name) {
                flush(&mut self.ops, &mut pending);
                let _ = write!(self.ops, "/{name} 1 Tf ");
                font = Some(name);
            }
            let _ = write!(pending, "<{code:02X}>");
            if let Some(a) = advances.and_then(|a| a.get(i)) {
                // How far the font would move on, against where the next character belongs.
                let adj = self.bank.width(face, c) as f64 - a / size * 1000.0;
                if adj.abs() > 0.05 {
                    let _ = write!(pending, " {} ", n(adj));
                }
            }
        }
        flush(&mut self.ops, &mut pending);
        self.ops.push_str("ET Q\n");
    }

    fn finish(self, width_pt: f64, height_pt: f64, parent: usize) -> usize {
        let PageOut { ops, objs, alphas, used_alphas, fonts, images, .. } = self;
        let contents = objs.stream("", ops.as_bytes());
        let mut res = String::from("<< /ProcSet [/PDF /Text /ImageC]");
        if !used_alphas.is_empty() {
            res.push_str(" /ExtGState <<");
            for a in &used_alphas {
                let _ = write!(res, " /A{a} {} 0 R", alphas[a]);
            }
            res.push_str(" >>");
        }
        if !fonts.is_empty() {
            res.push_str(" /Font <<");
            for (name, id) in &fonts {
                let _ = write!(res, " /{name} {id} 0 R");
            }
            res.push_str(" >>");
        }
        if !images.is_empty() {
            res.push_str(" /XObject <<");
            for id in &images {
                let _ = write!(res, " /I{id} {id} 0 R");
            }
            res.push_str(" >>");
        }
        res.push_str(" >>");
        objs.add(format!("<< /Type /Page /Parent {parent} 0 R /MediaBox [0 0 {} {}] /Resources {res} /Contents {contents} 0 R >>", n(width_pt), n(height_pt)))
    }
}

/// An RGB image XObject of straight [rgba] pixels, with a soft mask where it is see-through.
fn image_object(objs: &mut Objects, w: usize, h: usize, rgba: &[u8], premultiplied: bool) -> usize {
    let mut color = Vec::with_capacity(w * h * 3);
    let mut alpha = Vec::with_capacity(w * h);
    let mut see_through = false;
    for p in rgba.chunks_exact(4) {
        let a = p[3];
        see_through |= a < 255;
        if premultiplied && a > 0 && a < 255 {
            color.extend(p[..3].iter().map(|&c| ((c as u16 * 255 + a as u16 / 2) / a as u16).min(255) as u8));
        } else {
            color.extend_from_slice(&p[..3]);
        }
        alpha.push(a);
    }
    let mask = see_through.then(|| objs.stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8"), &alpha));
    let smask = mask.map_or(String::new(), |m| format!(" /SMask {m} 0 R"));
    objs.stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Interpolate true{smask}"), &color)
}

/// The picture scale for a [w] × [h] content px area: [PICTURE_SCALE], less when it would pass
/// [MAX_PIXELS].
fn picture_scale(w: f64, h: f64) -> f64 {
    let full = w * h * PICTURE_SCALE * PICTURE_SCALE;
    if full > MAX_PIXELS { (MAX_PIXELS / (w * h)).sqrt() } else { PICTURE_SCALE }
}

/// The built-in pattern (lines, dots, grid) over the paper, as the window rules it.
fn ruling(out: &mut PageOut, page: &Page) {
    let st = &page.style;
    if st.pattern == Pattern::None || st.spacing < 1.5 {
        return;
    }
    let (dx, dy, w, h) = paper_of(page);
    let (x0, y0, step) = (-dx, -dy, st.spacing);
    out.ops.push_str("q ");
    out.color(st.pattern_color, 1.0);
    if st.pattern == Pattern::Dots {
        let mut y = step;
        while y < h {
            let mut x = step;
            while x < w {
                out.circle(x0 + x, y0 + y, 2.0, false);
                x += step;
            }
            y += step;
        }
        out.ops.push_str("f Q\n");
        return;
    }
    let mut y = step;
    while y < h {
        out.polyline(&[[x0, y0 + y], [x0 + w, y0 + y]]);
        y += step;
    }
    if st.pattern == Pattern::Grid {
        let mut x = step;
        while x < w {
            out.polyline(&[[x0 + x, y0], [x0 + x, y0 + h]]);
            x += step;
        }
    }
    out.ops.push_str("1.5 w S Q\n");
}

/// The note's PDF page under [page], cut where room was inserted (pdf::bands), as on screen: a
/// picture, and its text over it, invisible.
fn pdf_background(out: &mut PageOut, page: &Page, pdf_page: usize, bytes: &Arc<Vec<u8>>, fonts_ui: &Arc<Vec<u8>>) {
    let (sw, sh) = page.source_size();
    let k = picture_scale(sw, sh);
    let (w, h) = ((sw * k).round().max(1.0) as usize, (sh * k).round().max(1.0) as usize);
    let Ok(doc) = crate::pdf::PdfDoc::open(bytes.to_vec()) else { return };
    let Some(r) = doc.render(pdf_page, page.pdf_turn, w, h) else { return };
    let id = image_object(out.objs, r.width, r.height, &r.rgba, false);
    let xs = crate::pdf::bands(&page.rooms, sw, true);
    let ys = crate::pdf::bands(&page.rooms, sh, false);
    for bx in &xs {
        for by in &ys {
            let draw = out.image(id);
            out.ops.push_str("q ");
            out.rect(bx.from + bx.shift, by.from + by.shift, bx.to - bx.from, by.to - by.from);
            let _ = writeln!(out.ops, "W n {} 0 0 {} {} {} cm {draw} Q", n(sw), n(-sh), n(bx.shift), n(by.shift + sh));
        }
    }
    if !page.pdf_turn.is_multiple_of(4) {
        return;
    }
    // Its text, a line at a time, each character where the PDF has it.
    let text = doc.page_text(pdf_page);
    let face = out.bank.face(fonts_ui, None, false, false, true);
    let shift = |bands: &[crate::pdf::Band], v: f64| bands.iter().find(|b| v >= b.from && v < b.to).map_or(0.0, |b| b.shift);
    let chars: Vec<char> = text.text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        let b0 = text.boxes.get(i).copied().unwrap_or_default();
        while i < chars.len() && chars[i] != '\n' && text.boxes.get(i).is_some_and(|b| (b[3] - b0[3]).abs() < 0.004 && b[0] >= text.boxes[i.saturating_sub(1).max(start)][0] - 0.001) {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let line: String = chars[start..i].iter().collect();
        let size = ((b0[3] - b0[1]) * sh).max(1.0);
        let at = |b: &[f64; 4]| b[0] * sw + shift(&xs, b[0] * sw);
        let advances: Vec<f64> = (start..i)
            .map(|j| {
                let b = text.boxes[j];
                if j + 1 < i { at(&text.boxes[j + 1]) - at(&b) } else { (b[2] - b[0]) * sw }
            })
            .collect();
        let base = b0[3] * sh + shift(&ys, b0[3] * sh);
        out.text(face, &line, size, at(&b0), base, [0, 0, 0, 255], Some(&advances));
    }
}

fn path_of(out: &mut PageOut, pts: &[[f32; 2]]) {
    for (i, p) in pts.iter().enumerate() {
        let _ = write!(out.ops, "{} {} {} ", n(p[0] as f64), n(p[1] as f64), if i == 0 { "m" } else { "l" });
    }
}

/// A stroke's ink: its ribbon outline filled once (round ends, a round joint where it turns
/// sharply), or, when it is the same width all along, its centre line stroked with round ends.
fn stroke(out: &mut PageOut, st: &crate::note::Stroke) {
    let r = crate::ink::ribbon(st);
    let m = r.centre.len();
    if m == 0 {
        return;
    }
    let alpha = st.highlighter_alpha.unwrap_or(1.0);
    out.ops.push_str("q ");
    out.color(st.rgba, alpha);
    let h0 = r.half[0];
    if m == 1 {
        out.circle(r.centre[0][0] as f64, r.centre[0][1] as f64, h0 as f64, false);
        out.ops.push_str("f Q\n");
        return;
    }
    if r.half.iter().all(|h| (h - h0).abs() < 0.01) {
        path_of(out, &r.centre);
        let _ = writeln!(out.ops, "{} w 1 J 1 j S Q", n(2.0 * h0 as f64));
        return;
    }
    // The outline: the left side forward, round end, the right side back, round start.
    let mut tangents = Vec::with_capacity(m);
    let mut lt = [1.0f32, 0.0];
    for i in 0..m {
        let (a, z) = (i.saturating_sub(1), (i + 1).min(m - 1));
        let (dx, dy) = (r.centre[z][0] - r.centre[a][0], r.centre[z][1] - r.centre[a][1]);
        let len = dx.hypot(dy);
        let t = if len < 1e-6 { lt } else { [dx / len, dy / len] };
        lt = t;
        tangents.push(t);
    }
    let side = |i: usize, s: f32| {
        let (c, t, h) = (r.centre[i], tangents[i], r.half[i]);
        [c[0] - s * t[1] * h, c[1] + s * t[0] * h]
    };
    let cap = |c: [f32; 2], t: [f32; 2], h: f32, from: f32| -> Vec<[f32; 2]> {
        // Half a circle from the side at [from] (+1 left, -1 right) round the end.
        (1..8)
            .map(|k| {
                let a = k as f32 / 8.0 * std::f32::consts::PI;
                let (cs, sn) = (a.cos(), a.sin());
                let nrm = [-t[1] * from, t[0] * from];
                let fwd = [t[0] * from, t[1] * from];
                [c[0] + h * (nrm[0] * cs + fwd[0] * sn), c[1] + h * (nrm[1] * cs + fwd[1] * sn)]
            })
            .collect()
    };
    let mut pts: Vec<[f32; 2]> = (0..m).map(|i| side(i, 1.0)).collect();
    pts.extend(cap(r.centre[m - 1], tangents[m - 1], r.half[m - 1], 1.0));
    pts.extend((0..m).rev().map(|i| side(i, -1.0)));
    pts.extend(cap(r.centre[0], tangents[0], r.half[0], -1.0));
    path_of(out, &pts);
    out.ops.push_str("h ");
    // Which way round the outline goes, so joints are added the same way and never cut holes.
    let (l0, l1, r1, r0) = (side(0, 1.0), side(1, 1.0), side(1, -1.0), side(0, -1.0));
    let quad = [l0, l1, r1, r0];
    let area: f32 = (0..4).map(|i| quad[i][0] * quad[(i + 1) % 4][1] - quad[(i + 1) % 4][0] * quad[i][1]).sum();
    for i in 1..m - 1 {
        let (a, b, c) = (r.centre[i - 1], r.centre[i], r.centre[i + 1]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        if lu > 1e-4 && lv > 1e-4 && (u[0] * v[0] + u[1] * v[1]) / (lu * lv) < 0.87 {
            out.circle(b[0] as f64, b[1] as f64, r.half[i] as f64, area < 0.0);
        }
    }
    out.ops.push_str("f Q\n");
}

/// A text box: its text wrapped at its width, as the window lays it out (Ubuntu Light; Hack for
/// `mono`), the first line's top at the box's top.
fn text_box(out: &mut PageOut, t: &crate::note::Text, ui: &Arc<Vec<u8>>, mono: &Arc<Vec<u8>>) {
    use skrifa::MetadataProvider;
    let data = if t.face == "mono" { mono } else { ui };
    let Ok(font) = skrifa::FontRef::new(data) else { return };
    let size = t.point_size * 150.0 / 72.0;
    let face = out.bank.face(data, None, false, false, false);
    let m = font.metrics(skrifa::instance::Size::new(size as f32), skrifa::instance::LocationRef::default());
    let row = (m.ascent - m.descent + m.leading) as f64;
    let mut width = |s: &str| s.chars().map(|c| out.bank.width(face, c) as f64 * size / 1000.0).sum::<f64>();
    let mut lines: Vec<String> = vec![];
    for para in t.text.split('\n') {
        let mut line = String::new();
        for word in para.split_inclusive(' ') {
            if !line.is_empty() && width(&line) + width(word.trim_end()) > t.width {
                lines.push(std::mem::take(&mut line));
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    for (i, l) in lines.iter().enumerate() {
        out.text(face, l, size, t.x, t.y + m.ascent as f64 + i as f64 * row, t.rgba, None);
    }
}

/// Page [index]'s share of the flow: the same primitives the window draws (flowpaint.rs), with no
/// editing marks.
fn flow(out: &mut PageOut, frame: &FlowFrame, index: usize, fonts: &Fonts, ui: &Arc<Vec<u8>>) {
    use crate::flowpaint::Prim;
    for p in crate::flowpaint::paint_page(frame, index, None, false) {
        match p {
            Prim::Rect { rect: r, color, .. } => {
                out.ops.push_str("q ");
                out.color(color, 1.0);
                out.rect(r.x, r.y, r.w, r.h);
                out.ops.push_str("f Q\n");
            }
            Prim::Bullet { cx, cy, radius, color } => {
                out.ops.push_str("q ");
                out.color(color, 1.0);
                out.circle(cx, cy, radius, false);
                out.ops.push_str("f Q\n");
            }
            Prim::Checkbox { rect: r, stroke, checked, color } => {
                out.ops.push_str("q ");
                out.color(color, 1.0);
                out.rect(r.x, r.y, r.w, r.h);
                let _ = write!(out.ops, "{} w S ", n(stroke));
                if checked {
                    let q = r.w / 4.0;
                    out.rect(r.x + q, r.y + q, r.w - 2.0 * q, r.h - 2.0 * q);
                    out.ops.push_str("f ");
                }
                out.ops.push_str("Q\n");
            }
            Prim::CalloutIcon { x, y, size, color, .. } => {
                let (cx, cy) = (x + size / 2.0, y + size / 2.0);
                out.ops.push_str("q ");
                out.color(color, 1.0);
                out.circle(cx, cy, size * 0.4, false);
                let _ = write!(out.ops, "{} w S ", n((size * 0.09).max(1.0)));
                out.circle(cx, cy, size * 0.08, false);
                out.ops.push_str("f Q\n");
            }
            Prim::Text(g) => {
                let file = fonts.resolve(&g.font);
                let data = fonts.data(&file).unwrap_or_else(|| ui.clone());
                let face = out.bank.face(&data, file.weight, file.fake_italic, file.fake_bold, false);
                let advances = fonts.advances(&g.text, &g.font);
                out.text(face, &g.text, g.font.size_px(), g.x, g.baseline, g.color, Some(&advances));
            }
        }
    }
}

/// The page's items, in order.
fn items(out: &mut PageOut, note: &Note, page: &Page, ui: &Arc<Vec<u8>>, mono: &Arc<Vec<u8>>) {
    for item in &page.items {
        match item {
            Item::Stroke(st) => stroke(out, st),
            Item::Text(t) => text_box(out, t, ui, mono),
            Item::Shape(sh) => {
                let pts: Vec<[f64; 2]> = sh.outline.clone();
                if pts.is_empty() {
                    continue;
                }
                if let (Some(f), true) = (sh.fill, sh.closed && pts.len() >= 3) {
                    out.ops.push_str("q ");
                    out.color(f, 1.0);
                    out.polyline(&pts);
                    out.ops.push_str("h f Q\n");
                }
                out.ops.push_str("q ");
                out.color(sh.stroke, 1.0);
                out.polyline(&pts);
                let _ = writeln!(out.ops, "{}{} w 1 j S Q", if sh.closed { "h " } else { "" }, n(sh.width.max(0.25)));
            }
            Item::Tape(tp) => {
                if tp.points.is_empty() {
                    continue;
                }
                out.ops.push_str("q ");
                out.color(tp.rgba, 1.0);
                out.polyline(&tp.points);
                let _ = writeln!(out.ops, "{} w S Q", n(tp.width));
            }
            Item::Image(img) => {
                let Some(bytes) = note.assets.get(&img.asset) else { continue };
                let Ok(dec) = image::load_from_memory(bytes) else { continue };
                let rgba = dec.to_rgba8();
                let (iw, ih) = (rgba.width() as usize, rgba.height() as usize);
                let id = image_object(out.objs, iw, ih, rgba.as_raw(), false);
                let [x, y, w, h] = img.rect;
                let turn = img.angle + img.orientation as f64 * std::f64::consts::FRAC_PI_2;
                let (c, s) = (turn.cos(), turn.sin());
                let draw = out.image(id);
                let _ = writeln!(
                    out.ops,
                    "q 1 0 0 1 {} {} cm {} {} {} {} 0 0 cm {} 0 0 {} {} {} cm {draw} Q",
                    n(x + w / 2.0), n(y + h / 2.0), n(c), n(s), n(-s), n(c), n(w), n(-h), n(-w / 2.0), n(h / 2.0)
                );
            }
            Item::Unknown(_) => {}
        }
    }
}

/// [note] as a PDF titled [title]: a page per page, sized as its paper (content px at the note's
/// dpi, 72 points an inch). [flow] is the note's flow laid out (None: laid out here). [progress]
/// hears each page done.
pub fn export_note(note: &Note, flow_frame: Option<&FlowFrame>, title: &str, mut progress: impl FnMut(usize, usize)) -> Vec<u8> {
    let dpi = if note.dpi > 0.0 { note.dpi } else { 150.0 };
    let s = 72.0 / dpi;
    let fonts = crate::flowview::shared_fonts();
    let laid = if flow_frame.is_none() { crate::flowview::note_flow(note).map(|f| crate::flowview::layout_note(&f, note, fonts)) } else { None };
    let flow_frame = flow_frame.or(laid.as_ref());
    let ui = Arc::new(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
    let mono = Arc::new(epaint_default_fonts::HACK_REGULAR.to_vec());
    let mut objs = Objects::default();
    let mut bank = FontBank::default();
    let mut alphas = HashMap::new();
    let catalog = objs.reserve();
    let pages_id = objs.reserve();
    let info = objs.add(format!("<< /Title {} /Producer (OneCoat) >>", text_string(title)));
    let total = note.pages.len();
    let mut kids = vec![];
    for (i, page) in note.pages.iter().enumerate() {
        let (dx, dy, pw, ph) = paper_of(page);
        let (wpt, hpt) = (pw * s, ph * s);
        let mut out = PageOut { ops: String::new(), objs: &mut objs, bank: &mut bank, alphas: &mut alphas, used_alphas: BTreeSet::new(), fonts: BTreeSet::new(), images: vec![] };
        // Content px → points, y down.
        let _ = writeln!(out.ops, "{} 0 0 {} {} {} cm", n(s), n(-s), n(dx * s), n(hpt - dy * s));
        let paper = page.style.page_color.unwrap_or([255, 255, 255, 255]);
        out.ops.push_str("q ");
        out.color([paper[0], paper[1], paper[2], 255], 1.0);
        out.rect(-dx, -dy, pw, ph);
        out.ops.push_str("f Q\n");
        if let Some((t, spec)) = note.template_page(i) {
            let k = picture_scale(pw, ph);
            if let Some(r) = t.render(&spec, pw * k / spec.paper[2]) {
                let id = image_object(out.objs, r.width, r.height, &r.rgba, true);
                let draw = out.image(id);
                let _ = writeln!(out.ops, "q {} 0 0 {} {} {} cm {draw} Q", n(pw), n(-ph), n(-dx), n(-dy + ph));
            }
        }
        ruling(&mut out, page);
        if let (Some(pdf_page), Some(bytes)) = (page.pdf_page, &note.pdf) {
            pdf_background(&mut out, page, pdf_page, bytes, &ui);
        }
        if let Some(frame) = flow_frame {
            flow(&mut out, frame, i, fonts, &ui);
        }
        items(&mut out, note, page, &ui, &mono);
        kids.push(out.finish(wpt, hpt, pages_id));
        progress(i + 1, total);
    }
    bank.write(&mut objs);
    let k: Vec<String> = kids.iter().map(|id| format!("{id} 0 R")).collect();
    objs.set(pages_id, format!("<< /Type /Pages /Kids [{}] /Count {} >>", k.join(" "), kids.len()));
    objs.set(catalog, format!("<< /Type /Catalog /Pages {pages_id} 0 R >>"));
    objs.finish(catalog, info)
}
