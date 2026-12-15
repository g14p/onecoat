//! How long the UI thread stops while a note is saved, 0.8 s after the last stroke:
//! `cargo run --example savebench -- NOTE` (works on a copy: it saves).
use onecoat_viewer::ops::Op;
use onecoat_viewer::sync::{history::History, Mode, Session};
use std::time::Instant;

fn main() {
    let path = std::path::PathBuf::from(std::env::args().nth(1).expect("a note"));
    let mut s = Session::open_with(Box::new(onecoat_viewer::sync::store::FileStore::new(&path)), History::for_note(&path), Mode::Smart).unwrap();
    for i in 0..5 {
        let item = serde_json::json!({"kind": "stroke", "tool": "pen", "config": {"base_width": 3, "pressure_enabled": true, "pressure_min_factor": 0.35, "direction_strength": 0, "rgba": [0, 0, 0, 255]}, "samples": [[10.0 + i as f64, 10.0, 0.5], [40.0, 30.0, 0.5]]});
        s.edit(vec![Op::Add { page: 0, at: usize::MAX, item }]).unwrap();
        let a = Instant::now();
        let _ = s.doc().to_bytes().unwrap();
        let b = Instant::now();
        let out = s.save();
        let c = Instant::now();
        let d = Instant::now();
        let base = onecoat_viewer::sync::merge::Base::of(s.doc());
        let e = Instant::now();
        let _ = base.clone();
        let f = Instant::now();
        let _ = s.doc().clone();
        let g = Instant::now();
        History::memory().record_base(base, 1);
        let h = Instant::now();
        println!("  Base::of {:>6.1}  Base clone {:>6.1}  Doc clone {:>6.1}  history id {:>6.1} ms", (e - d).as_secs_f64() * 1e3, (f - e).as_secs_f64() * 1e3, (g - f).as_secs_f64() * 1e3, (h - g).as_secs_f64() * 1e3);
        println!("to_bytes {:>7.1} ms   save {:>7.1} ms   {out:?}", (b - a).as_secs_f64() * 1e3, (c - b).as_secs_f64() * 1e3);
    }
}
