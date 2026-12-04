//! Where the time goes when a note is opened: `cargo run --release --example openbench -- NOTE`.
use onecoat_viewer::{doc::Doc, ink, note::Item, pdf::PdfDoc, sync::{history::History, merge::Base, Mode, Session}};
use std::time::Instant;

fn main() {
    let mut path = std::path::PathBuf::from(std::env::args().nth(1).expect("a note or a PDF"));
    if path.extension().is_some_and(|e| e == "pdf") {
        let t = Instant::now();
        let bytes = onecoat_viewer::create::pdf_note(std::fs::read(&path).unwrap(), "2026-12-04T00:00:00Z").unwrap();
        println!("import PDF         {:>8.1} ms", ms(t));
        path = path.with_extension("xnote");
        std::fs::write(&path, bytes).unwrap();
    }
    let t = Instant::now();
    let bytes = std::fs::read(&path).unwrap();
    println!("read file          {:>8.1} ms ({} bytes)", ms(t), bytes.len());
    let t = Instant::now();
    let doc = Doc::from_bytes(&bytes).unwrap();
    println!("Doc::from_bytes    {:>8.1} ms", ms(t));
    let t = Instant::now();
    let _ = Base::of(&doc);
    println!("Base::of           {:>8.1} ms", ms(t));
    let t = Instant::now();
    let _ = onecoat_viewer::sync::merge::fnv(&bytes);
    println!("fnv                {:>8.1} ms", ms(t));
    let t = Instant::now();
    let mut h = History::for_note(&path);
    h.record(&doc, onecoat_viewer::sync::history::now_ms());
    println!("history.record     {:>8.1} ms", ms(t));
    let t = Instant::now();
    let s = Session::open_with(Box::new(onecoat_viewer::sync::store::FileStore::new(&path)), History::for_note(&path), Mode::Smart).unwrap();
    println!("Session::open_with {:>8.1} ms (all of the above)", ms(t));
    let t = Instant::now();
    let note = s.doc().note();
    println!("doc.note()         {:>8.1} ms ({} pages)", ms(t), note.pages.len());
    let t = Instant::now();
    let mut n = 0;
    for p in &note.pages {
        for it in &p.items {
            if let Item::Stroke(st) = it {
                let _ = ink::ribbon(st);
                n += 1;
            }
        }
    }
    println!("ribbons            {:>8.1} ms ({n} strokes)", ms(t));
    if let Some(pdf) = &note.pdf {
        let t = Instant::now();
        let d = PdfDoc::open(pdf.to_vec()).unwrap();
        println!("PdfDoc::open       {:>8.1} ms ({} pages)", ms(t), d.page_count());
        for (w, label) in [(1600usize, "page 1 @1600px"), (1600, "page 1 again"), (3200, "page 1 @3200px")] {
            let t = Instant::now();
            let (pw, ph) = d.page_size(0).unwrap();
            let _ = d.render(0, 0, w, (w as f64 * ph / pw) as usize);
            println!("render {label:<12}{:>8.1} ms", ms(t));
        }
        let t = Instant::now();
        let _ = d.page_text(0);
        println!("page_text page 1   {:>8.1} ms", ms(t));
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
