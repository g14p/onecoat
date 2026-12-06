//! How long a keystroke in a long flow takes: writing flow.xml and laying it out again.
//!
//!     cargo run --release --example flow_bench -- 3000

use onecoat_viewer::flow::{self, CharStyle, Paragraph, Run, TextFlow};
use onecoat_viewer::flowlayout::{layout, LayoutOptions, PageBox};
use std::time::Instant;

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(3000);
    let line = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.";
    let ps: Vec<Paragraph> = (0..n).map(|i| Paragraph { runs: vec![Run { text: format!("{i}: {line}"), style: CharStyle { bold: i % 7 == 0, ..CharStyle::default() } }], ..Paragraph::default() }).collect();
    let f = TextFlow { paragraphs: ps, ..TextFlow::default() };
    let fonts = onecoat_viewer::flowview::shared_fonts();
    let pages = vec![PageBox { width: 1240.0, height: 1754.0 }; n / 20 + 2];
    for k in 0..3 {
        let t = Instant::now();
        let bytes = flow::write(&f);
        let w = t.elapsed();
        let t = Instant::now();
        let fr = layout(&f, &pages, 150, fonts, &LayoutOptions::default());
        let l = t.elapsed();
        let t = Instant::now();
        let back = flow::read(&bytes);
        let r = t.elapsed();
        if k == 2 {
            println!("{n} paragraphs, {} pages, {} KB: write {w:?}, layout {l:?}, read {r:?}", fr.pages.iter().filter(|p| !p.lines.is_empty()).count(), bytes.len() / 1024);
        }
        assert_eq!(back.paragraphs.len(), n);
    }
}
