// SPDX-License-Identifier: GPL-3.0-or-later
//! A note as a PDF (INTENTIONS 96): a PDF page per page of the note, each the page's picture as
//! OneCoat draws it (pagerender.rs), so pencil keeps its grain. Written by hand (PDF 1.4, an RGB
//! image a page, Flate-compressed), like the shortcuts sheet (shortcutpdf.rs).

use std::io::Write;

/// One page: its size in points and its picture.
pub struct ExportPage {
    pub width_pt: f32,
    pub height_pt: f32,
    pub image: tiny_skia::Pixmap,
}

/// [s] as a PDF text string (UTF-16BE with a byte order mark, so any title reads).
fn text_string(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for u in s.encode_utf16() {
        out.push_str(&format!("{u:04X}"));
    }
    out.push('>');
    out
}

/// The picture's pixels as RGB on white, deflated.
fn rgb_deflated(p: &tiny_skia::Pixmap) -> Vec<u8> {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    let mut row = Vec::with_capacity(p.width() as usize * 3);
    for line in p.pixels().chunks(p.width() as usize) {
        row.clear();
        for c in line {
            // Premultiplied over white.
            let a = 255 - c.alpha();
            row.extend([c.red().saturating_add(a), c.green().saturating_add(a), c.blue().saturating_add(a)]);
        }
        let _ = enc.write_all(&row);
    }
    enc.finish().unwrap_or_default()
}

/// The PDF of [pages], titled [title].
pub fn write_pdf(title: &str, pages: &[ExportPage]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets: Vec<usize> = vec![];
    let n = pages.len();
    // Objects: 1 catalog, 2 page tree, 3 info, then per page: page, contents, image.
    let page_id = |i: usize| 4 + 3 * i;
    let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", page_id(i))).collect();
    obj(&mut out, &mut offsets, format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).as_bytes());
    obj(&mut out, &mut offsets, format!("<< /Title {} /Producer (OneCoat) >>", text_string(title)).as_bytes());
    for (i, p) in pages.iter().enumerate() {
        let (w, h) = (p.width_pt, p.height_pt);
        obj(&mut out, &mut offsets, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>", page_id(i) + 2, page_id(i) + 1).as_bytes());
        let content = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /Im0 Do Q");
        obj(&mut out, &mut offsets, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).as_bytes());
        let data = rgb_deflated(&p.image);
        let mut body = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Interpolate true /Filter /FlateDecode /Length {} >>\nstream\n", p.image.width(), p.image.height(), data.len()).into_bytes();
        body.extend_from_slice(&data);
        body.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offsets, &body);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for o in &offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).as_bytes());
    out
}

/// [note] as a PDF: every page drawn at [crate::pagerender::EXPORT_SCALE], sized as the paper
/// (content px at the note's dpi, 72 points an inch). [progress] hears each page done.
pub fn export_note(note: &crate::note::Note, flow: Option<&crate::flowlayout::FlowFrame>, title: &str, mut progress: impl FnMut(usize, usize)) -> Vec<u8> {
    let dpi = if note.dpi > 0.0 { note.dpi } else { 150.0 } as f32;
    let total = note.pages.len();
    let mut pages = vec![];
    for i in 0..total {
        let Some(image) = crate::pagerender::render_page(note, flow, i, crate::pagerender::EXPORT_SCALE) else { continue };
        let (_, _, w, h) = crate::pagerender::paper_of(&note.pages[i]);
        pages.push(ExportPage { width_pt: w * 72.0 / dpi, height_pt: h * 72.0 / dpi, image });
        progress(i + 1, total);
    }
    write_pdf(title, &pages)
}
