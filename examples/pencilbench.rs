//! Times the pencil renderer (pencil.rs) against plain coverage on a page of synthetic
//! handwriting. Usage: pencilbench [DUMP]  (DUMP: writes every coverage image's bytes, to check
//! that an optimisation leaves the look as it was).
use onecoat_viewer::ink::{coverage, ribbon, Ribbon};
use onecoat_viewer::note::Stroke;
use onecoat_viewer::inkwork::{InkWorker, Job};
use onecoat_viewer::pencil::{pencil_coverage_wet_with, pencil_coverage_with, Look};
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

/// The look to time: the default, or the deposit model with PHYSICAL=1; LOOK="dent=0 …" switches
/// parts off, to see what each costs.
fn look() -> Look {
    let mut l = Look { physical: std::env::var("PHYSICAL").is_ok_and(|v| v == "1"), ..Look::default() };
    for kv in std::env::var("LOOK").unwrap_or_default().split_whitespace() {
        let (k, v) = kv.split_once('=').expect("k=v");
        let f: f32 = v.parse().expect("a number");
        match k {
            "dent" => l.dent = f,
            "fuzz" => l.fuzz = f,
            "lean" => l.lean = f,
            "photo" => l.photo = f,
            "fleck" => l.fleck = f,
            "glint" => l.glint = f,
            "paper" => l.paper = f,
            "uneven" => l.uneven = f,
            "grit" => l.grit = f,
            "octaves" => l.octaves = f as u32,
            _ => panic!("unknown {k}"),
        }
    }
    l
}

fn main() {
    let dump = std::env::args().nth(1);
    let only_page = std::env::var_os("ONLY_PAGE").is_some();
    // The stroke being drawn (wet): one long loopy stroke, as the wet worker builds it each time
    // new points arrive. Real time means a build well inside a frame (16 ms).
    if !only_page {
        let samples: Vec<[f64; 3]> = (0..400)
            .map(|i| {
                let t = i as f64;
                [100.0 + t * 0.9 + 12.0 * (t * 0.3).cos(), 100.0 + 16.0 * (t * 0.39).sin(), 0.3 + 0.6 * (t / 400.0)]
            })
            .collect();
        println!("{:>6} {:>8} {:>10} {:>10}", "zoom", "points", "pen ms", "wet ms");
        for zoom in [1.0f32, 2.0, 4.0] {
            for n in [50usize, 200, 400] {
                let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: 5.0, pressure_enabled: true, smooth_scale: 1.0, samples: samples[..n].to_vec(), ..Default::default() };
                let r = ribbon(&s);
                let px = (1.0 / zoom).max(onecoat_viewer::pencil::FINEST);
                let t = Instant::now();
                for _ in 0..5 {
                    let _ = coverage(&r, px);
                }
                let pen = t.elapsed().as_secs_f64() * 1e3 / 5.0;
                let t = Instant::now();
                for _ in 0..5 {
                    let _ = pencil_coverage_wet_with(&r, px, &look(), 3_000_000);
                }
                let wet = t.elapsed().as_secs_f64() * 1e3 / 5.0;
                println!("{zoom:>6} {n:>8} {pen:>10.2} {wet:>10.2}");
            }
        }
        println!();
    }
    let ribbons = page();
    let mut bytes = Vec::new();
    println!("{:>6} {:>10} {:>10} {:>8} {:>10}", "zoom", "plain ms", "pencil ms", "ratio", "Mpx");
    let zooms: Vec<f32> = std::env::var("ZOOMS").map_or(vec![0.5, 1.0, 2.0, 4.0, 8.0], |z| z.split(',').map(|v| v.parse().expect("zoom")).collect());
    let runs: usize = std::env::var("RUNS").map_or(1, |v| v.parse().expect("runs"));
    for &zoom in &zooms {
        let px = 1.0 / zoom;
        let t = Instant::now();
        let mut pixels = 0usize;
        for r in &ribbons {
            if let Some(c) = coverage(r, px) {
                pixels += c.width * c.height;
            }
        }
        let plain = t.elapsed().as_secs_f64() * 1e3;
        let mut pencil = f64::MAX;
        for run in 0..runs.max(1) {
            let t = Instant::now();
            for r in &ribbons {
                if let Some(c) = pencil_coverage_with(r, px, &look()) {
                    if dump.is_some() && run == 0 {
                        bytes.extend_from_slice(&c.alpha);
                    }
                }
            }
            pencil = pencil.min(t.elapsed().as_secs_f64() * 1e3);
        }
        println!("{zoom:>6} {plain:>10.1} {pencil:>10.1} {:>8.1} {:>10.2}", pencil / plain, pixels as f64 / 1e6);
    }
    if only_page {
        if let Some(path) = dump {
            std::fs::File::create(path).and_then(|mut f| f.write_all(&bytes)).expect("dump");
        }
        return;
    }
    // As the window gets them: the ink worker (several threads, pencil no finer than FINEST).
    println!("\n{:>6} {:>12}", "zoom", "worker ms");
    let worker = InkWorker::start(|| {});
    let n = ribbons.len();
    let pages = Arc::new(vec![Arc::new(ribbons.iter().cloned().map(Some).collect::<Vec<_>>())]);
    let yes = Arc::new(vec![Arc::new(vec![true; n])]);
    for (gen, &zoom) in zooms.iter().enumerate() {
        let t = Instant::now();
        worker.submit(Job { gen: gen as u64 + 1, px: 1.0 / zoom, ribbons: pages.clone(), translucent: yes.clone(), pencil: yes.clone(), order: (0..n).map(|i| (0, i)).collect(), gpu: false });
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
