//! Times the PDF export (pdfexport.rs) on a synthetic note: PAGES A4 pages (default 10), each with
//! 120 pen and 120 pencil strokes of handwriting, a text box and typed text.
//! Usage: `cargo run --release --example exportbench [PAGES] [OUT.pdf]`.
use onecoat_viewer::flow::{self, CharStyle, Paragraph, Run, TextFlow};
use onecoat_viewer::note::Note;
use serde_json::{json, Value};
use std::io::Write;
use std::time::Instant;

fn page(seed: u32) -> Value {
    let mut s = seed.max(1);
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 10000) as f64 / 10000.0
    };
    let mut items = vec![json!({"kind": "text", "pos": [80.0, 1500.0], "width": 900.0, "text": "A text box on the page, wrapped at its width like the window does it.", "rgba": [0, 0, 0, 255], "point_size": 14.0})];
    for k in 0..240 {
        let (x0, y0) = (60.0 + (k % 12) as f64 * 95.0, 400.0 + (k / 12) as f64 * 52.0);
        let n = 40 + (rnd() * 80.0) as usize;
        let (f, w) = (0.25 + rnd() * 0.3, 2.0 + rnd() * 3.0);
        let samples: Vec<Value> = (0..n).map(|i| {
            let t = i as f64;
            json!([x0 + t * 0.9 + 9.0 * (t * f).cos(), y0 + 14.0 * (t * f * 1.3).sin(), 0.5])
        }).collect();
        let rgba = if k % 2 == 0 { [0x45, 0x45, 0x45, 179] } else { [0, 0x63, 0xb1, 255] };
        items.push(json!({"kind": "stroke", "tool": "pen", "config": {"rgba": rgba, "base_width": w, "pressure_enabled": false}, "samples": samples}));
    }
    json!({"width": 1240, "height": 1754, "style": {"pattern": "lines", "spacing": 50.0}, "items": items})
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pages: u32 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(10);
    let m = json!({"format": "xnote", "dpi": 150, "pages": (0..pages).map(|i| page(7 + i)).collect::<Vec<_>>()});
    let words = "Typed text written in the flow, the way the phone lays it out across the page. ".repeat(6);
    let f = TextFlow { paragraphs: vec![Paragraph { runs: vec![Run { text: words, style: CharStyle::default() }], ..Paragraph::default() }], ..TextFlow::default() };
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut out);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(m.to_string().as_bytes()).unwrap();
        z.start_file("flow.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&flow::write(&f)).unwrap();
        z.finish().unwrap();
    }
    let note = Note::from_bytes(&out.into_inner()).unwrap();
    let t = Instant::now();
    let pdf = onecoat_viewer::pdfexport::export_note(&note, None, "Bench", |_, _| {});
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    println!("{pages} pages: {ms:.0} ms ({:.0} ms a page), {:.1} MB", ms / pages as f64, pdf.len() as f64 / 1e6);
    if let Some(p) = args.get(2) {
        std::fs::write(p, &pdf).unwrap();
    }
}
