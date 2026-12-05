//! Times the pencil renderer (pencil.rs) against plain coverage on a page of synthetic
//! handwriting. Usage: pencilbench [DUMP]  (DUMP: writes every coverage image's bytes, to check
//! that an optimisation leaves the look as it was).
use onecoat_viewer::ink::{coverage, ribbon, Ribbon};
use onecoat_viewer::note::Stroke;
use onecoat_viewer::inkwork::{InkWorker, Job};
use onecoat_viewer::pencil::pencil_coverage;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

/// A page of loopy "words": 240 strokes of 40 to 120 points, pencil width 3 to 8.
fn page() -> Vec<Ribbon> {
    let mut out = Vec::new();
    let mut seed = 7u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % 10000) as f64 / 10000.0
    };
    for k in 0..240 {
        let (x0, y0) = (40.0 + (k % 12) as f64 * 70.0, 60.0 + (k / 12) as f64 * 55.0);
        let n = 40 + (rnd() * 80.0) as usize;
        let (f, w) = (0.25 + rnd() * 0.3, 3.0 + rnd() * 5.0);
        let samples: Vec<[f64; 3]> = (0..n)
            .map(|i| {
                let t = i as f64;
                [x0 + t * 0.9 + 9.0 * (t * f).cos(), y0 + 14.0 * (t * f * 1.3).sin(), 0.3 + 0.6 * (t / n as f64)]
            })
            .collect();
        let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: w, pressure_enabled: true, smooth_scale: 1.0, samples, ..Default::default() };
        out.push(ribbon(&s));
    }
    out
}

fn main() {
    let dump = std::env::args().nth(1);
    let ribbons = page();
    let mut bytes = Vec::new();
    println!("{:>6} {:>10} {:>10} {:>8} {:>10}", "zoom", "plain ms", "pencil ms", "ratio", "Mpx");
    for zoom in [0.5f32, 1.0, 2.0, 4.0, 8.0] {
        let px = 1.0 / zoom;
        let t = Instant::now();
        let mut pixels = 0usize;
        for r in &ribbons {
            if let Some(c) = coverage(r, px) {
                pixels += c.width * c.height;
            }
        }
        let plain = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        for r in &ribbons {
            if let Some(c) = pencil_coverage(r, px) {
                if dump.is_some() {
                    bytes.extend_from_slice(&c.alpha);
                }
            }
        }
        let pencil = t.elapsed().as_secs_f64() * 1e3;
        println!("{zoom:>6} {plain:>10.1} {pencil:>10.1} {:>8.1} {:>10.2}", pencil / plain, pixels as f64 / 1e6);
    }
    // As the window gets them: the ink worker (several threads, pencil no finer than FINEST).
    println!("\n{:>6} {:>12}", "zoom", "worker ms");
    let worker = InkWorker::start(|| {});
    let n = ribbons.len();
    let pages = Arc::new(vec![Arc::new(ribbons.iter().cloned().map(Some).collect::<Vec<_>>())]);
    let yes = Arc::new(vec![Arc::new(vec![true; n])]);
    for (gen, zoom) in [0.5f32, 1.0, 2.0, 4.0, 8.0].into_iter().enumerate() {
        let t = Instant::now();
        worker.submit(Job { gen: gen as u64 + 1, px: 1.0 / zoom, ribbons: pages.clone(), translucent: yes.clone(), pencil: yes.clone(), order: (0..n).map(|i| (0, i)).collect() });
        let mut got = 0;
        while got < n {
            got += worker.finished().into_iter().filter(|d| d.gen == gen as u64 + 1).count();
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
        println!("{zoom:>6} {:>12.1}", t.elapsed().as_secs_f64() * 1e3);
    }
    if let Some(path) = dump {
        std::fs::File::create(path).unwrap().write_all(&bytes).unwrap();
    }
}
