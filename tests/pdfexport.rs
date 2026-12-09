//! PDF export (INTENTIONS 96): every page drawn by OneCoat itself, the pencil with its grain, and
//! written as a PDF with one picture a page.
use onecoat_viewer::note::Note;
use onecoat_viewer::pagerender::{render_page, EXPORT_SCALE};
use onecoat_viewer::pdfexport::{write_pdf, ExportPage};
use serde_json::{json, Value};
use std::collections::HashMap;

fn note(items: Value, background: Value) -> Note {
    let m = json!({"format": "xnote", "dpi": 150,
        "pages": [{"width": 600.0, "height": 400.0, "style": background, "items": items}]});
    Note::from_parts(&m, HashMap::new()).expect("note")
}

fn px(p: &tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 4] {
    let c = p.pixel(x, y).unwrap().demultiply();
    [c.red(), c.green(), c.blue(), c.alpha()]
}

fn stroke(tool: &str, rgba: [u8; 4], width: f64, y: f64) -> Value {
    json!({"kind": "stroke", "tool": tool, "config": {"rgba": rgba, "base_width": width, "pressure_enabled": false},
        "samples": [[100.0, y, 0.5], [300.0, y, 0.5], [500.0, y, 0.5]]})
}

#[test]
fn a_page_is_drawn_at_300_dpi_on_its_paper() {
    let n = note(json!([]), json!({"pattern": "none", "page_color": [255, 255, 240, 255]}));
    let p = render_page(&n, None, 0, EXPORT_SCALE).expect("page");
    assert_eq!((p.width(), p.height()), (1200, 800), "600 × 400 content px at 2 px each");
    assert_eq!(px(&p, 10, 10), [255, 255, 240, 255]);
}

#[test]
fn pen_ink_is_drawn_in_its_colour_where_it_is() {
    let n = note(json!([stroke("pen", [230, 20, 30, 255], 8.0, 200.0)]), json!({"pattern": "none"}));
    let p = render_page(&n, None, 0, EXPORT_SCALE).unwrap();
    assert_eq!(px(&p, 600, 400), [230, 20, 30, 255], "on the line");
    assert_eq!(px(&p, 600, 100), [255, 255, 255, 255], "away from it");
}

#[test]
fn pencil_keeps_its_grain() {
    let n = note(json!([stroke("pen", [0x45, 0x45, 0x45, 179], 8.0, 200.0)]), json!({"pattern": "none"}));
    let p = render_page(&n, None, 0, EXPORT_SCALE).unwrap();
    let row: Vec<u8> = (300..900).map(|x| px(&p, x, 400)[0]).collect();
    let (lo, hi) = (*row.iter().min().unwrap(), *row.iter().max().unwrap());
    assert!(lo < 200, "graphite is there (darkest {lo})");
    assert!(hi - lo > 25, "and it is grainy, not one flat grey ({lo}..{hi})");
}

#[test]
fn the_highlighter_is_see_through() {
    let n = note(
        json!([stroke("pen", [0, 0, 0, 255], 4.0, 200.0), stroke("highlighter", [255, 255, 0, 255], 40.0, 200.0)]),
        json!({"pattern": "none"}),
    );
    let p = render_page(&n, None, 0, EXPORT_SCALE).unwrap();
    let on_ink = px(&p, 600, 400);
    let on_paper = px(&p, 600, 420);
    assert!(on_ink[0] < 120, "the ink shows through: {on_ink:?}");
    assert!(on_paper[2] < 230 && on_paper[0] > 240, "yellowish paper: {on_paper:?}");
}

#[test]
fn the_grid_pattern_is_ruled() {
    let n = note(json!([]), json!({"pattern": "grid", "spacing": 50.0, "pattern_color": [200, 0, 0, 255]}));
    let p = render_page(&n, None, 0, EXPORT_SCALE).unwrap();
    assert!(px(&p, 100, 37)[1] < 150, "a vertical line at x = 50 content px");
    assert_eq!(px(&p, 75, 75), [255, 255, 255, 255], "between the lines");
}

#[test]
fn a_text_box_is_written() {
    let n = note(json!([{"kind": "text", "pos": [50.0, 50.0], "width": 400.0, "text": "Hello OneCoat", "rgba": [0, 0, 0, 255], "point_size": 24.0}]), json!({"pattern": "none"}));
    let p = render_page(&n, None, 0, EXPORT_SCALE).unwrap();
    let dark = (100..900).flat_map(|x| (100..200).map(move |y| (x, y))).filter(|&(x, y)| px(&p, x, y)[0] < 100).count();
    assert!(dark > 300, "glyphs drawn ({dark} dark pixels)");
    assert_eq!(px(&p, 600, 600), [255, 255, 255, 255]);
}

#[test]
fn the_pdf_has_a_page_per_picture_and_reads_back() {
    let mut red = tiny_skia::Pixmap::new(40, 20).unwrap();
    red.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 255));
    let mut blue = tiny_skia::Pixmap::new(20, 40).unwrap();
    blue.fill(tiny_skia::Color::from_rgba8(0, 0, 255, 255));
    let pdf = write_pdf("Test", &[ExportPage { width_pt: 400.0, height_pt: 200.0, image: red }, ExportPage { width_pt: 200.0, height_pt: 400.0, image: blue }]);
    assert!(pdf.starts_with(b"%PDF-1."));
    let doc = onecoat_viewer::pdf::PdfDoc::open(pdf).expect("reads");
    assert_eq!(doc.page_count(), 2);
    let r = doc.render(0, 0, 40, 20).unwrap();
    assert_eq!(&r.rgba[(10 * 40 + 20) * 4..][..3], &[255, 0, 0]);
    let b = doc.render(1, 0, 20, 40).unwrap();
    assert_eq!(&b.rgba[(20 * 20 + 10) * 4..][..3], &[0, 0, 255]);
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
fn the_flow_text_is_written_with_the_phones_fonts() {
    use onecoat_viewer::flow::{self, CharStyle, Paragraph, Run, TextFlow};
    let f = TextFlow { paragraphs: vec![Paragraph { runs: vec![Run { text: "Typed text on the page".into(), style: CharStyle::default() }], ..Paragraph::default() }], ..TextFlow::default() };
    let n = zipped(json!({"format": "xnote", "dpi": 150, "pages": [{"width": 1240, "height": 1754}]}), &[("flow.xml", &flow::write(&f))]);
    let p = render_page(&n, None, 0, EXPORT_SCALE).unwrap();
    let dark = (0..p.width()).step_by(2).flat_map(|x| (0..600).step_by(2).map(move |y| (x, y))).filter(|&(x, y)| px(&p, x, y)[0] < 128).count();
    assert!(dark > 100, "text near the top ({dark} dark pixels)");
}

#[test]
fn an_imported_pdf_page_is_under_the_ink() {
    let n = Note::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pdf.xnote")).expect("fixture");
    let p = render_page(&n, None, 0, EXPORT_SCALE).unwrap();
    let marked = (0..p.width()).step_by(3).flat_map(|x| (0..p.height()).step_by(3).map(move |y| (x, y))).filter(|&(x, y)| px(&p, x, y)[0] < 200).count();
    assert!(marked > 50, "the PDF page's content shows ({marked})");
}
