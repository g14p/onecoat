//! How long the UI thread stops when a note is saved, 0.8 s after the last stroke
//! (INTENTIONS 176): `cargo run --example savebench -- NOTE` (works on a copy: it saves).
//! `begin` and `finish` run on the UI thread, `run` on the save thread.
use onecoat_viewer::ops::Op;
use onecoat_viewer::sync::{history::History, Mode, Session};
use std::time::Instant;

fn main() {
    let path = std::path::PathBuf::from(std::env::args().nth(1).expect("a note"));
    let mut s = Session::open_with(Box::new(onecoat_viewer::sync::store::FileStore::new(&path)), History::for_note(&path), Mode::Smart).unwrap();
    let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1e3;
    for i in 0..5 {
        let item = serde_json::json!({"kind": "stroke", "tool": "pen", "config": {"base_width": 3, "pressure_enabled": true, "pressure_min_factor": 0.35, "direction_strength": 0, "rgba": [0, 0, 0, 255]}, "samples": [[10.0 + i as f64, 10.0, 0.5], [40.0, 30.0, 0.5]]});
        s.edit(vec![Op::Add { page: 0, at: usize::MAX, item }]).unwrap();
        let a = Instant::now();
        let job = s.begin_save().unwrap();
        let b = Instant::now();
        let done = job.run();
        let c = Instant::now();
        let out = s.finish_save(done);
        let d = Instant::now();
        println!("UI begin {:>7.1} ms   save thread {:>7.1} ms   UI finish {:>7.1} ms   {out:?}", ms(a, b), ms(b, c), ms(c, d));
    }
}
