// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! PDF backgrounds: the PDF a note annotates is drawn under its ink, rendered in pure Rust by
//! hayro. Where room was inserted into a page, its PDF page is cut into bands that the room pushes
//! apart (Room.kt `Rooms.bands`).

use crate::note::Room;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

/// A stretch of the page's source, `from..to` along one axis, shown `shift` further along.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub from: f64,
    pub to: f64,
    pub shift: f64,
}

const EPS: f64 = 1e-6;

/// The source's [length] along one axis, cut into the bands its rooms open between (display
/// positions in [rooms] are turned into source positions as they go), empty bands left out.
pub fn bands(rooms: &[Room], length: f64, sideways: bool) -> Vec<Band> {
    let mut out = Vec::new();
    let (mut from, mut shift) = (0.0f64, 0.0f64);
    for r in rooms.iter().filter(|r| r.sideways == sideways) {
        let cut = r.at - shift;
        if cut - from > EPS && cut > 0.0 {
            out.push(Band { from: from.max(0.0), to: cut.min(length), shift });
        }
        from = from.max(cut);
        shift += r.size;
    }
    if length - from > EPS {
        out.push(Band { from: from.max(0.0), to: length, shift });
    }
    out.retain(|b| b.to - b.from > EPS);
    out
}

/// Where a link in a PDF leads.
#[derive(Debug, Clone, PartialEq)]
pub enum LinkTarget {
    /// A web address (or mail address and the like): opened in the browser.
    Web(String),
    /// A page of the same PDF, 0-based.
    Page(usize),
}

/// A link on a PDF page: its box as fractions of the page (unturned, top left 0,0).
#[derive(Debug, Clone, PartialEq)]
pub struct PdfLink {
    pub rect: [f64; 4],
    pub target: LinkTarget,
}

/// A rendered page: premultiplied RGBA rows, top to bottom.
pub struct Rendered {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// An open PDF. Not `Send`: it lives on the thread that renders it.
pub struct PdfDoc {
    pdf: Pdf,
}

impl PdfDoc {
    pub fn open(bytes: Vec<u8>) -> Result<PdfDoc, String> {
        Pdf::new(bytes).map(|pdf| PdfDoc { pdf }).map_err(|e| format!("cannot read the PDF: {e:?}"))
    }

    pub fn page_count(&self) -> usize {
        self.pdf.pages().len()
    }

    /// Page [page]'s size in points as it is shown (turned by its own rotation).
    pub fn page_size(&self, page: usize) -> Option<(f64, f64)> {
        let pages = self.pdf.pages();
        let (w, h) = pages.get(page)?.render_dimensions();
        Some((w as f64, h as f64))
    }

    /// The text on page [page] (0-based), each character with its box as fractions of the page
    /// (unturned, top left 0,0). Spaces are put in where the PDF leaves gaps between words and
    /// line breaks where lines change. Empty for a page without text (a scan).
    pub fn page_text(&self, page: usize) -> crate::search::PageText {
        use hayro::hayro_interpret::{interpret_page, Context, InterpreterCache};
        let pages = self.pdf.pages();
        let Some(p) = pages.get(page) else { return Default::default() };
        let (pw, ph) = p.render_dimensions();
        if !(pw > 0.0 && ph > 0.0) {
            return Default::default();
        }
        let transform = kurbo::Affine::scale_non_uniform(1.0 / pw as f64, 1.0 / ph as f64) * kurbo::Affine::new(p.initial_transform(true).as_coeffs());
        let cache = InterpreterCache::new();
        let mut ctx = Context::new(transform, kurbo::Rect::new(0.0, 0.0, 1.0, 1.0), &cache, p.xref(), InterpreterSettings::default());
        let mut dev = TextDevice::default();
        interpret_page(p, &mut ctx, &mut dev);
        dev.out
    }

    /// The links on page [page] (0-based): where each sits ([PageText] fractions, unturned, top
    /// left 0,0) and where it leads: a web address or another page of this PDF (INTENTIONS 127).
    pub fn page_links(&self, page: usize) -> Vec<PdfLink> {
        use hayro::hayro_syntax::object::{Array, Dict, Rect};
        let pages = self.pdf.pages();
        let Some(p) = pages.get(page) else { return vec![] };
        let (pw, ph) = p.render_dimensions();
        if !(pw > 0.0 && ph > 0.0) {
            return vec![];
        }
        let to_unit = kurbo::Affine::scale_non_uniform(1.0 / pw as f64, 1.0 / ph as f64) * kurbo::Affine::new(p.initial_transform(true).as_coeffs());
        let Some(annots) = p.raw().get::<Array<'_>>(b"Annots") else { return vec![] };
        let mut out = vec![];
        for a in annots.iter::<Dict<'_>>() {
            if a.get::<hayro::hayro_syntax::object::Name<'_>>(b"Subtype").is_none_or(|n| n.as_str() != "Link") {
                continue;
            }
            let Some(r) = a.get::<Rect>(b"Rect") else { continue };
            let pts = [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)].map(|(x, y)| to_unit * kurbo::Point::new(x, y));
            let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
            let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
            let rect = [x0.clamp(0.0, 1.0), y0.clamp(0.0, 1.0), x1.clamp(0.0, 1.0), y1.clamp(0.0, 1.0)];
            if rect[2] - rect[0] <= 0.0 || rect[3] - rect[1] <= 0.0 {
                continue;
            }
            let target = match a.get::<Dict<'_>>(b"A") {
                Some(act) => match act.get::<hayro::hayro_syntax::object::Name<'_>>(b"S").map(|n| n.as_str().to_string()).as_deref() {
                    Some("URI") => act.get::<hayro::hayro_syntax::object::String<'_>>(b"URI").map(|u| LinkTarget::Web(String::from_utf8_lossy(u.as_bytes()).trim().to_string())),
                    Some("GoTo") => self.dest_page(&act, b"D").map(LinkTarget::Page),
                    _ => None,
                },
                None => self.dest_page(&a, b"Dest").map(LinkTarget::Page),
            };
            if let Some(target) = target.filter(|t| !matches!(t, LinkTarget::Web(u) if u.is_empty())) {
                out.push(PdfLink { rect, target });
            }
        }
        out
    }

    /// The page (0-based) a destination under [key] of [d] names: an explicit one ([page ref
    /// /XYZ …]) or a named one, looked up in the catalog's Dests or its Names tree.
    fn dest_page(&self, d: &hayro::hayro_syntax::object::Dict<'_>, key: &[u8]) -> Option<usize> {
        use hayro::hayro_syntax::object::{Array, Name, String as PStr};
        if let Some(arr) = d.get::<Array<'_>>(key) {
            return self.array_dest_page(&arr);
        }
        let name: Vec<u8> = d.get::<Name<'_>>(key).map(|n| n.as_str().as_bytes().to_vec()).or_else(|| d.get::<PStr<'_>>(key).map(|s| s.as_bytes().to_vec()))?;
        self.named_dest_page(&name)
    }

    fn array_dest_page(&self, arr: &hayro::hayro_syntax::object::Array<'_>) -> Option<usize> {
        use hayro::hayro_syntax::object::{MaybeRef, Object};
        match arr.raw_iter().next()? {
            MaybeRef::Ref(r) => {
                let id = hayro::hayro_syntax::object::ObjectIdentifier::from(r);
                self.pdf.pages().iter().position(|p| p.raw().obj_id() == Some(id))
            }
            MaybeRef::NotRef(Object::Number(n)) => usize::try_from(n.as_i64()).ok().filter(|&i| i < self.page_count()),
            _ => None,
        }
    }

    fn named_dest_page(&self, name: &[u8]) -> Option<usize> {
        use hayro::hayro_syntax::object::{Array, Dict, Object};
        let root = self.pdf.xref().get::<Dict<'_>>(self.pdf.xref().root_id())?;
        // A destination is an array, or a dict whose D is one.
        if let Some(dests) = root.get::<Dict<'_>>(b"Dests") {
            if let Some(a) = dests.get::<Array<'_>>(name).or_else(|| dests.get::<Dict<'_>>(name).and_then(|x| x.get::<Array<'_>>(b"D"))) {
                return self.array_dest_page(&a);
            }
        }
        // The Names tree: Kids down to Names arrays of key, value pairs.
        let mut todo = vec![root.get::<Dict<'_>>(b"Names")?.get::<Dict<'_>>(b"Dests")?];
        while let Some(node) = todo.pop() {
            if let Some(names) = node.get::<Array<'_>>(b"Names") {
                // Pairs: even positions are keys (strings), odd ones destinations.
                let items: Vec<Object<'_>> = names.iter::<Object<'_>>().collect();
                for pair in items.chunks(2) {
                    let [Object::String(k), v] = pair else { continue };
                    if k.as_bytes() != name {
                        continue;
                    }
                    let arr = match v {
                        Object::Array(a) => Some(a.clone()),
                        Object::Dict(d) => d.get::<Array<'_>>(b"D"),
                        _ => None,
                    };
                    return arr.and_then(|a| self.array_dest_page(&a));
                }
            }
            if let Some(kids) = node.get::<Array<'_>>(b"Kids") {
                todo.extend(kids.iter::<Dict<'_>>());
            }
        }
        None
    }

    /// Page [page] (0-based) turned [turn] quarter turns clockwise and scaled to [width] × [height]
    /// pixels (the size after turning). None for a page the PDF does not have.
    pub fn render(&self, page: usize, turn: u8, width: usize, height: usize) -> Option<Rendered> {
        let pages = self.pdf.pages();
        let p = pages.get(page)?;
        let (pw, ph) = p.render_dimensions();
        if !(pw > 0.0 && ph > 0.0) || width == 0 || height == 0 {
            return None;
        }
        let odd = turn % 2 == 1;
        let (w0, h0) = if odd { (height, width) } else { (width, height) };
        let (w0, h0) = (w0.min(u16::MAX as usize), h0.min(u16::MAX as usize));
        let settings = PixmapSettings { x_scale: w0 as f32 / pw, y_scale: h0 as f32 / ph, bg_color: WHITE };
        let cache = RenderCache::new();
        let pix = render(p, &cache, &InterpreterSettings::default(), &RenderSettings::default(), &settings);
        let (rw, rh) = (pix.width() as usize, pix.height() as usize);
        let src = pix.data_as_u8_slice();
        Some(turned(src, rw, rh, turn % 4))
    }
}

/// [src] (w × h, 4 bytes a pixel) turned [turn] quarter turns clockwise.
fn turned(src: &[u8], w: usize, h: usize, turn: u8) -> Rendered {
    if turn == 0 {
        return Rendered { width: w, height: h, rgba: src.to_vec() };
    }
    let (nw, nh) = if turn % 2 == 1 { (h, w) } else { (w, h) };
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = match turn {
                1 => (h - 1 - y, x),
                2 => (w - 1 - x, h - 1 - y),
                _ => (y, w - 1 - x),
            };
            let (s, d) = ((y * w + x) * 4, (ny * nw + nx) * 4);
            out[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    Rendered { width: nw, height: nh, rgba: out }
}

use hayro::hayro_interpret::kurbo;

/// Collects the characters a page shows, with their boxes, in the order they are drawn.
#[derive(Default)]
struct TextDevice {
    out: crate::search::PageText,
    /// The last character's box, to tell word gaps and line changes.
    last: Option<[f64; 4]>,
}

impl TextDevice {
    fn push(&mut self, c: char, b: [f64; 4]) {
        if let Some(l) = self.last {
            let h = (l[3] - l[1]).max(b[3] - b[1]).max(1e-6);
            let same_line = (b[1] + b[3]) / 2.0 > l[1] && (b[1] + b[3]) / 2.0 < l[3];
            if !same_line {
                self.out.text.push('\n');
                self.out.boxes.push([0.0; 4]);
            } else if b[0] - l[2] > 0.2 * h && !c.is_whitespace() && !self.out.text.ends_with(' ') {
                self.out.text.push(' ');
                self.out.boxes.push([0.0; 4]);
            }
        }
        self.out.text.push(c);
        self.out.boxes.push(b);
        self.last = Some(b);
    }
}

impl<'a> hayro::hayro_interpret::Device<'a> for TextDevice {
    fn draw_path(&mut self, _: &kurbo::BezPath, _: hayro::hayro_interpret::DrawProps<'a>, _: &hayro::hayro_interpret::DrawMode) {}
    fn push_clip_path(&mut self, _: &hayro::hayro_interpret::ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<hayro::hayro_interpret::SoftMask<'a>>, _: hayro::hayro_interpret::BlendMode) {}
    fn draw_image(&mut self, _: hayro::hayro_interpret::Image<'a, '_>, _: hayro::hayro_interpret::ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
    fn draw_glyph_run(&mut self, run: &hayro::hayro_interpret::font::GlyphRun<'_, 'a>, props: hayro::hayro_interpret::DrawProps<'a>, _: &hayro::hayro_interpret::DrawMode) {
        for g in run.glyphs() {
            let Some(u) = g.as_unicode() else { continue };
            let s = match u {
                hayro::hayro_interpret::hayro_cmap::BfString::Char(c) => c.to_string(),
                hayro::hayro_interpret::hayro_cmap::BfString::String(s) => s,
            };
            // A typical letter's box in page fractions: glyph space has 1000 units to the em, the
            // letter about 600 wide, from 200 below the baseline to 800 above.
            let t = props.transform * g.transform();
            let pts = [kurbo::Point::new(0.0, -200.0), kurbo::Point::new(600.0, -200.0), kurbo::Point::new(0.0, 800.0), kurbo::Point::new(600.0, 800.0)].map(|p| t * p);
            let (x0, x1) = pts.iter().map(|p| p.x).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
            let (y0, y1) = pts.iter().map(|p| p.y).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
            if !(x0.is_finite() && y0.is_finite()) {
                continue;
            }
            for c in s.chars() {
                self.push(c, [x0, y0, x1, y1]);
            }
        }
    }
}
