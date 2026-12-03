// SPDX-License-Identifier: GPL-3.0-or-later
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
