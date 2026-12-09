//! PDF export (INTENTIONS 96, 98): like xnotes, ink as vector paths and typed text as real text
//! that reads back from the PDF. Checked by reading the PDF back (pdf.rs) and drawing it.
use onecoat_viewer::note::Note;
use onecoat_viewer::pdf::PdfDoc;
use onecoat_viewer::pdfexport::export_note;
use serde_json::{json, Value};
use std::collections::HashMap;

fn note(items: Value, background: Value) -> Note {
    let m = json!({"format": "xnote", "dpi": 150,
        "pages": [{"width": 600.0, "height": 400.0, "style": background, "items": items}]});
    Note::from_parts(&m, HashMap::new()).expect("note")
}

fn pdf_of(n: &Note) -> Vec<u8> {
    let pdf = export_note(n, None, "Test", |_, _| {});
    assert!(pdf.starts_with(b"%PDF-1."));
    pdf
}

/// The PDF's first page drawn at one pixel a content px (600 × 400).
fn drawn(pdf: &[u8]) -> Vec<u8> {
    let doc = PdfDoc::open(pdf.to_vec()).expect("reads back");
    doc.render(0, 0, 600, 400).expect("draws").rgba
}

fn px(img: &[u8], x: usize, y: usize) -> [u8; 3] {
    let i = (y * 600 + x) * 4;
    [img[i], img[i + 1], img[i + 2]]
}

fn stroke(rgba: [u8; 4], width: f64, y: f64) -> Value {
    json!({"kind": "stroke", "tool": "pen", "config": {"rgba": rgba, "base_width": width, "pressure_enabled": false},
        "samples": [[100.0, y, 0.5], [300.0, y, 0.5], [500.0, y, 0.5]]})
}

fn has(pdf: &[u8], s: &str) -> bool {
    pdf.windows(s.len()).any(|w| w == s.as_bytes())
}

#[test]
fn a_page_is_the_papers_size_in_points() {
    let n = note(json!([]), json!({"pattern": "none", "page_color": [255, 255, 240, 255]}));
    let pdf = pdf_of(&n);
    let doc = PdfDoc::open(pdf.clone()).unwrap();
    let (w, h) = doc.page_size(0).unwrap();
    assert!((w - 288.0).abs() < 0.5 && (h - 192.0).abs() < 0.5, "600 × 400 px at 150 dpi = 4 × 2.67 in: {w} × {h}");
    assert_eq!(px(&drawn(&pdf), 10, 10), [255, 255, 240]);
}

#[test]
fn ink_is_a_vector_path_not_a_picture() {
    let n = note(json!([stroke([230, 20, 30, 255], 8.0, 200.0)]), json!({"pattern": "none"}));
    let pdf = pdf_of(&n);
    assert!(!has(&pdf, "/Subtype /Image"), "no pictures on a page of ink");
    let img = drawn(&pdf);
    assert_eq!(px(&img, 300, 200), [230, 20, 30], "on the line");
    assert_eq!(px(&img, 300, 100), [255, 255, 255], "away from it");
}

#[test]
fn a_stroke_of_changing_width_is_filled_where_it_is() {
    let s = json!({"kind": "stroke", "tool": "pen", "config": {"rgba": [0, 0, 255, 255], "base_width": 10.0, "pressure_enabled": true},
        "samples": [[100.0, 200.0, 0.1], [200.0, 210.0, 0.5], [300.0, 190.0, 0.9], [400.0, 200.0, 1.0]]});
    let img = drawn(&pdf_of(&note(json!([s]), json!({"pattern": "none"}))));
    assert_eq!(px(&img, 300, 192), [0, 0, 255]);
    assert_eq!(px(&img, 300, 300), [255, 255, 255]);
}

#[test]
fn pencil_is_a_plain_translucent_grey_line() {
    let n = note(json!([stroke([0x45, 0x45, 0x45, 179], 8.0, 200.0)]), json!({"pattern": "none"}));
    let img = drawn(&pdf_of(&n));
    let row: Vec<u8> = (150..450).map(|x| px(&img, x, 200)[0]).collect();
    let (lo, hi) = (*row.iter().min().unwrap(), *row.iter().max().unwrap());
    assert!(hi - lo <= 2, "even, no grain ({lo}..{hi})");
    let want = 255.0 - (255.0 - 69.0) * 0.70;
    assert!((lo as f64 - want).abs() < 6.0, "70 % of 454545 over white ≈ {want}: {lo}");
}

#[test]
fn a_translucent_stroke_crossing_itself_stays_one_layer() {
    let s = json!({"kind": "stroke", "tool": "pen", "config": {"rgba": [0, 0, 0, 128], "base_width": 10.0, "pressure_enabled": false},
        "samples": [[100.0, 100.0, 0.5], [300.0, 300.0, 0.5], [300.0, 100.0, 0.5], [100.0, 300.0, 0.5]]});
    let img = drawn(&pdf_of(&note(json!([s]), json!({"pattern": "none"}))));
    let (cross, single) = (px(&img, 200, 200)[0] as i32, px(&img, 150, 150)[0] as i32);
    assert!((cross - single).abs() <= 3, "the crossing {cross} as dark as the line {single}");
}

#[test]
fn the_highlighter_is_see_through() {
    let n = note(
        json!([stroke([0, 0, 0, 255], 4.0, 200.0), {"kind": "stroke", "tool": "highlighter", "config": {"rgba": [255, 255, 0, 255], "base_width": 40.0, "pressure_enabled": false, "highlighter_alpha": 0.35},
            "samples": [[100.0, 200.0, 0.5], [500.0, 200.0, 0.5]]}]),
        json!({"pattern": "none"}),
    );
    let img = drawn(&pdf_of(&n));
    let on_ink = px(&img, 300, 200);
    let on_paper = px(&img, 300, 212);
    assert!(on_ink[0] < 120, "the ink shows through: {on_ink:?}");
    assert!(on_paper[2] < 230 && on_paper[0] > 240, "yellowish paper: {on_paper:?}");
}

#[test]
fn the_grid_pattern_is_ruled() {
    let n = note(json!([]), json!({"pattern": "grid", "spacing": 50.0, "pattern_color": [200, 0, 0, 255]}));
    let img = drawn(&pdf_of(&n));
    assert!(px(&img, 50, 37)[1] < 150, "a vertical line at x = 50");
    assert_eq!(px(&img, 75, 75), [255, 255, 255], "between the lines");
}

#[test]
fn a_text_box_is_real_text_that_reads_back() {
    let n = note(json!([{"kind": "text", "pos": [50.0, 50.0], "width": 400.0, "text": "Hello OneCoat", "rgba": [0, 0, 0, 255], "point_size": 24.0}]), json!({"pattern": "none"}));
    let pdf = pdf_of(&n);
    let text = PdfDoc::open(pdf.clone()).unwrap().page_text(0).text;
    assert!(text.contains("Hello OneCoat"), "selectable: {text:?}");
    let img = drawn(&pdf);
    let dark = (50..450).flat_map(|x| (50..100).map(move |y| (x, y))).filter(|&(x, y)| px(&img, x, y)[0] < 100).count();
    assert!(dark > 150, "and drawn ({dark} dark pixels)");
}

#[test]
fn letters_not_in_latin_read_back_too() {
    let n = note(json!([{"kind": "text", "pos": [50.0, 50.0], "width": 500.0, "text": "Grüße – €5", "rgba": [0, 0, 0, 255], "point_size": 18.0}]), json!({"pattern": "none"}));
    let text = PdfDoc::open(pdf_of(&n)).unwrap().page_text(0).text;
    assert!(text.contains("Grüße") && text.contains('€'), "{text:?}");
}

fn zipped(m: Value, files: &[(&str, &[u8])]) -> Note {
    use std::io::Write;
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut out);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(m.to_string().as_bytes()).unwrap();
        for (name, bytes) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(bytes).unwrap();
        }
        z.finish().unwrap();
    }
    Note::from_bytes(&out.into_inner()).unwrap()
}

#[test]
fn the_flow_text_is_real_text_in_the_phones_fonts() {
    use onecoat_viewer::flow::{self, CharStyle, Paragraph, Run, TextFlow};
    let bold = CharStyle { bold: true, ..CharStyle::default() };
    let f = TextFlow {
        paragraphs: vec![Paragraph { runs: vec![Run { text: "Typed text ".into(), style: CharStyle::default() }, Run { text: "in bold".into(), style: bold }], ..Paragraph::default() }],
        ..TextFlow::default()
    };
    let n = zipped(json!({"format": "xnote", "dpi": 150, "pages": [{"width": 1240, "height": 1754}]}), &[("flow.xml", &flow::write(&f))]);
    let pdf = export_note(&n, None, "Flow", |_, _| {});
    let doc = PdfDoc::open(pdf).unwrap();
    let text = doc.page_text(0).text;
    assert!(text.contains("Typed text") && text.contains("in bold"), "{text:?}");
    let r = doc.render(0, 0, 620, 877).unwrap();
    let dark = r.rgba.chunks_exact(4).filter(|p| p[0] < 128).count();
    assert!(dark > 50, "drawn ({dark} dark pixels)");
}

#[test]
fn an_imported_pdf_page_is_under_the_ink_with_its_text() {
    let n = Note::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pdf.xnote")).expect("fixture");
    let pdf = export_note(&n, None, "PDF", |_, _| {});
    let doc = PdfDoc::open(pdf).unwrap();
    let (w, h) = doc.page_size(0).unwrap();
    let r = doc.render(0, 0, w as usize, h as usize).unwrap();
    let marked = r.rgba.chunks_exact(4).step_by(3).filter(|p| p[0] < 200).count();
    assert!(marked > 50, "the PDF page's content shows ({marked})");
    let source = PdfDoc::open(n.pdf.as_ref().unwrap().to_vec()).unwrap().page_text(n.pages[0].pdf_page.unwrap()).text;
    let words: Vec<&str> = source.split_whitespace().filter(|w| w.len() > 3).take(3).collect();
    let text = doc.page_text(0).text;
    for w in words {
        assert!(text.contains(w), "{w:?} selectable in the export: {text:?}");
    }
}

#[test]
fn every_page_becomes_a_page() {
    let m = json!({"format": "xnote", "dpi": 150, "pages": [{"width": 600.0, "height": 400.0}, {"width": 400.0, "height": 600.0}]});
    let n = Note::from_parts(&m, HashMap::new()).unwrap();
    let mut seen = vec![];
    let pdf = export_note(&n, None, "Two", |i, t| seen.push((i, t)));
    assert_eq!(seen, vec![(1, 2), (2, 2)]);
    let doc = PdfDoc::open(pdf).unwrap();
    assert_eq!(doc.page_count(), 2);
    let (w, h) = doc.page_size(1).unwrap();
    assert!(w < h, "the second page stands upright");
}
