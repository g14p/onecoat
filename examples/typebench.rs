//! Where the time of one keystroke in the flow goes, as the app does it:
//! `cargo run --release --example typebench -- NOTE` (works on a copy: it saves).
use onecoat_viewer::flowedit::FlowPos;
use onecoat_viewer::flowtype::FlowTyping;
use onecoat_viewer::flowview::{layout_note, note_flow, shared_fonts};
use onecoat_viewer::sync::{history::History, Mode, Session};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let path = std::path::PathBuf::from(std::env::args().nth(1).expect("a note"));
    let mut s = Session::open_with(Box::new(onecoat_viewer::sync::store::FileStore::new(&path)), History::for_note(&path), Mode::Smart).unwrap();
    let note = s.doc().note();
    let fonts = shared_fonts();
    let flow = note_flow(&note).unwrap_or_default();
    let mut old_frame = layout_note(&flow, &note, fonts);
    let mut old_flow = flow.clone();
    let mut t = FlowTyping::new(flow);
    t.caret = FlowPos::new(0, 0);
    let mut sum = [0.0; 6];
    let n = 20;
    for i in 0..n {
        let a = Instant::now();
        t.type_text(if i % 5 == 4 { "\n" } else { "x" });
        let b = Instant::now();
        let bytes = Arc::new(onecoat_viewer::flow::write(&t.flow));
        let c = Instant::now();
        let new_frame = layout_note(&t.flow, &note, fonts);
        let d = Instant::now();
        let (moves, _) = onecoat_viewer::inkfollow::ops(s.doc(), &[], 2.0 * onecoat_viewer::inkfollow::PX_PER_MM, (&old_flow, &old_frame), (&t.flow, &new_frame), &Default::default());
        let e = Instant::now();
        s.edit_flow_with(Some(bytes), true, moves).unwrap();
        let f = Instant::now();
        old_frame = layout_note(&t.flow, &note, fonts); // set_flow lays it out again
        old_flow = t.flow.clone();
        let g = Instant::now();
        for (k, (x, y)) in [(a, b), (b, c), (c, d), (d, e), (e, f), (f, g)].into_iter().enumerate() {
            sum[k] += (y - x).as_secs_f64() * 1000.0;
        }
    }
    let names = ["type", "flow::write", "layout", "inkfollow::ops", "edit_flow_with", "layout again (set_flow)"];
    for (k, name) in names.iter().enumerate() {
        println!("{name:<24}{:>8.2} ms per key", sum[k] / n as f64);
    }
    let a = Instant::now();
    let bytes = s.doc().to_bytes().unwrap();
    println!("{:<24}{:>8.2} ms", "  doc.to_bytes", a.elapsed().as_secs_f64() * 1000.0);
    let a = Instant::now();
    let _ = onecoat_viewer::sync::merge::Base::of(s.doc());
    println!("{:<24}{:>8.2} ms", "  Base::of", a.elapsed().as_secs_f64() * 1000.0);
    let a = Instant::now();
    let _ = onecoat_viewer::sync::merge::fnv(&bytes);
    let _ = onecoat_viewer::doc::Doc::from_bytes(&bytes);
    println!("{:<24}{:>8.2} ms", "  fnv + from_bytes", a.elapsed().as_secs_f64() * 1000.0);
    let a = Instant::now();
    History::for_note(&path).record(s.doc(), onecoat_viewer::sync::history::now_ms());
    println!("{:<24}{:>8.2} ms", "  history.record", a.elapsed().as_secs_f64() * 1000.0);
    let a = Instant::now();
    let _ = s.save();
    println!("{:<24}{:>8.2} ms (once, 0.8 s after typing stops)", "save", a.elapsed().as_secs_f64() * 1000.0);
}
