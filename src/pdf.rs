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
