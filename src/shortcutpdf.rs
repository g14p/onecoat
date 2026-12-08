// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcuts as a PDF to print ("Shortcuts ausdrucken"): a title and a two-column list,
//! large and plain, over as many A4 pages as it takes. Written by hand (PDF 1.4, the standard
//! Helvetica fonts in WinAnsi encoding, so German umlauts print), with no library.

const W: f32 = 595.0;
const H: f32 = 842.0;
const MARGIN: f32 = 56.0;
const TITLE_PT: f32 = 22.0;
const ROW_PT: f32 = 14.0;
const ROW_GAP: f32 = 24.0;
/// The script the sheet runs when opened: the print dialog, the page shrunk to fit if need be.
const PRINT_ON_OPEN: &str = "this.print({bUI: true, bSilent: false, bShrinkToFit: true});";

/// [c] in WinAnsi (Windows-1252); what it lacks prints as "?".
fn win_ansi(c: char) -> u8 {
    match c as u32 {
        0x20..=0x7e | 0xa0..=0xff => c as u8,
        _ => match c {
            '€' => 0x80,
            '„' => 0x84,
            '…' => 0x85,
            '–' => 0x96,
            '—' => 0x97,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            _ => b'?',
        },
    }
}

/// [s] as a PDF string literal.
fn literal(s: &str) -> Vec<u8> {
    let mut out = vec![b'('];
    for c in s.chars() {
        let b = win_ansi(c);
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.push(b')');
    out
}

fn text(out: &mut Vec<u8>, font: &str, pt: f32, x: f32, y: f32, s: &str) {
    out.extend_from_slice(format!("BT /{font} {pt} Tf {x} {y} Td ").as_bytes());
    out.extend(literal(s));
    out.extend_from_slice(b" Tj ET\n");
}

/// A PDF listing [rows] (what, which keys) under [title].
pub fn cheat_sheet(title: &str, rows: &[(String, String)]) -> Vec<u8> {
    // The pages' content streams.
    let mut pages: Vec<Vec<u8>> = vec![];
    let mut cur = Vec::new();
    text(&mut cur, "F2", TITLE_PT, MARGIN, H - MARGIN - TITLE_PT, title);
    let mut y = H - MARGIN - TITLE_PT - 2.0 * ROW_GAP;
    for (what, keys) in rows {
        if y < MARGIN {
            pages.push(std::mem::take(&mut cur));
            y = H - MARGIN - ROW_PT;
        }
        text(&mut cur, "F1", ROW_PT, MARGIN, y, what);
        text(&mut cur, "F2", ROW_PT, W * 0.62, y, keys);
        // A hairline under each row, for the eye.
        cur.extend_from_slice(format!("0.8 G 0.5 w {MARGIN} {} m {} {} l S\n", y - 7.0, W - MARGIN, y - 7.0).as_bytes());
        y -= ROW_GAP;
    }
    pages.push(cur);

    // Objects: 1 catalog, 2 pages, 3 and 4 the fonts, then a page and its content per page.
    let mut objs: Vec<Vec<u8>> = vec![];
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
    // Opened in a browser (Firefox, Chrome and the like run a PDF's JavaScript), the sheet
    // opens the print dialog at once; other viewers ignore it.
    let mut catalog = b"<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /JavaScript /JS ".to_vec();
    catalog.extend(literal(PRINT_ON_OPEN));
    catalog.extend_from_slice(b" >> >>");
    objs.push(catalog);
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
    for (i, content) in pages.iter().enumerate() {
        objs.push(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>", 6 + 2 * i).into_bytes(),
        );
        let mut s = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        s.extend_from_slice(content);
        s.extend_from_slice(b"\nendstream");
        objs.push(s);
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}
