//! Checks the graphics card's pencil (gpupencil.rs) against the processor's (pencil.rs): draws a
//! page of synthetic handwriting and some self-crossing strokes both ways, at three zooms, in the
//! look model and the deposit model, and prints how far apart the images are and how long each
//! took. Opens a window for its OpenGL context (run it under Xvfb on a server), then closes.
//! Usage: gpucheck [PNG]  (PNG: CPU above, GPU below, for a few strokes)
use eframe::egui;
use onecoat_viewer::gpupencil::GpuPencil;
use onecoat_viewer::ink::{ribbon, Ribbon};
use onecoat_viewer::note::Stroke;
use onecoat_viewer::pencil::{pencil_plan_with, pencil_rgba, Look};
use std::time::Instant;

fn stroke(samples: Vec<[f64; 3]>, w: f64) -> Ribbon {
    ribbon(&Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: w, pressure_enabled: true, smooth_scale: 1.0, samples, ..Default::default() })
}

/// The bench's page (pencilbench.rs): 240 loopy words.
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
        out.push(stroke((0..n).map(|i| {
            let t = i as f64;
            [x0 + t * 0.9 + 9.0 * (t * f).cos(), y0 + 14.0 * (t * f * 1.3).sin(), 0.3 + 0.6 * (t / n as f64)]
        }).collect(), w));
    }
    out
}

/// Strokes that cross themselves, with light and hard pressure.
fn crossings() -> Vec<Ribbon> {
    let mut v = Vec::new();
    for (k, p) in [0.15f64, 0.5, 0.95].into_iter().enumerate() {
        let y = 60.0 + k as f64 * 90.0;
        v.push(stroke((0..160).map(|i| { let t = i as f64 / 160.0 * std::f64::consts::TAU * 2.0; [120.0 + 50.0 * t.cos() + 6.0 * t, y + 35.0 * (2.0 * t).sin(), p] }).collect(), 6.0));
        v.push(stroke((0..90).map(|i| { let t = i as f64; [260.0 + t * 2.0, y - 30.0 + t * 0.7, p] }).chain((0..90).map(|i| { let t = i as f64; [440.0 - t * 2.0, y + 33.0 - t * 0.2, p] })).collect(), 5.0));
    }
    v
}

struct Stats { n: usize, sum: f64, over: usize, max: u8, hist: [usize; 256] }
impl Stats {
    fn new() -> Stats { Stats { n: 0, sum: 0.0, over: 0, max: 0, hist: [0; 256] } }
    fn add(&mut self, a: u8, b: u8) {
        if a == 0 && b == 0 { return; }
        let d = a.abs_diff(b);
        self.n += 1; self.sum += d as f64; self.over += (d > 8) as usize; self.max = self.max.max(d); self.hist[d as usize] += 1;
    }
    fn p(&self, q: f64) -> usize { let mut c = 0; for (k, &h) in self.hist.iter().enumerate() { c += h; if c as f64 >= q * self.n as f64 { return k; } } 255 }
    fn line(&self) -> String { format!("{:>9} px  mean {:.3}  p99 {:>3}  p99.9 {:>3}  max {:>3}  >8: {:.3} %", self.n, self.sum / self.n.max(1) as f64, self.p(0.99), self.p(0.999), self.max, 100.0 * self.over as f64 / self.n.max(1) as f64) }
}

struct Check { done: bool, png: Option<String> }

impl eframe::App for Check {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.done { return; }
        self.done = true;
        let gl = frame.gl().expect("glow").clone();
        let t = Instant::now();
        let mut gpu = match GpuPencil::new(gl.clone()) {
            Ok(g) => g,
            Err(e) => { println!("GPU pencil unavailable: {e}"); ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close); return; }
        };
        println!("set up in {:.1} ms; {}", t.elapsed().as_secs_f64() * 1e3, unsafe { use eframe::glow::HasContext; gl.get_parameter_string(eframe::glow::RENDERER) });
        let looks = [("look", Look::default()), ("deposit", Look { physical: true, ..Look::default() }), ("blend 0.5", Look { physical: true, blend: 0.5, ..Look::default() })];
        let (page, cross) = (page(), crossings());
        for (name, look) in looks {
            for zoom in [1.0f32, 2.0, 4.0] {
                let px = (1.0 / zoom).max(onecoat_viewer::pencil::FINEST);
                let (mut cov, mut rgba) = (Stats::new(), Stats::new());
                let (mut t_plan, mut t_cpu, mut t_gpu) = (0.0, 0.0, 0.0);
                for r in page.iter().chain(&cross) {
                    let t = Instant::now();
                    let Some(plan) = pencil_plan_with(r, px, &look) else { continue };
                    t_plan += t.elapsed().as_secs_f64();
                    let t = Instant::now();
                    let c = plan.raster();
                    let want = pencil_rgba(&c, [0x45; 3], 1.0);
                    t_cpu += t.elapsed().as_secs_f64();
                    let t = Instant::now();
                    let got = gpu.draw(&plan, [0x45; 3], 1.0).expect("gpu draw");
                    t_gpu += t.elapsed().as_secs_f64();
                    let a = gpu.coverage(&plan).expect("gpu coverage");
                    for (x, y) in c.alpha.iter().zip(&a) { cov.add(*x, *y); }
                    for (x, y) in want.iter().zip(&got) { for k in 0..4 { rgba.add(x[k], y[k]); } }
                }
                println!("{name:>9} {:>4.0} %  plan {:>6.1} ms  cpu {:>7.1} ms  gpu {:>7.1} ms", zoom * 100.0, t_plan * 1e3, t_cpu * 1e3, t_gpu * 1e3);
                println!("            coverage {}", cov.line());
                println!("            rgba     {}", rgba.line());
            }
        }
        if let Some(path) = &self.png {
            // The crossings at 200 %, processor above, card below.
            let px = 0.5;
            let rs: Vec<&Ribbon> = cross.iter().collect();
            let mut x1 = 0.0f32; let mut y1 = 0.0f32;
            let mut imgs = Vec::new();
            for r in &rs {
                let plan = pencil_plan_with(r, px, &Look::default()).unwrap();
                let c = plan.raster();
                let want = pencil_rgba(&c, [0x45; 3], 1.0);
                let got = gpu.draw(&plan, [0x45; 3], 1.0).unwrap();
                x1 = x1.max(c.x0 + c.width as f32 * px); y1 = y1.max(c.y0 + c.height as f32 * px);
                imgs.push((c.x0, c.y0, c.width, c.height, want, got));
            }
            let (w, h) = ((x1 / px) as usize + 4, (y1 / px) as usize + 4);
            let mut out = image::RgbaImage::from_pixel(w as u32, 2 * h as u32, image::Rgba([255, 255, 255, 255]));
            for (x0, y0, iw, ih, want, got) in imgs {
                for (half, img) in [(0, want), (1, got)] {
                    for j in 0..ih { for i in 0..iw {
                        let [r, g, b, a] = img[j * iw + i];
                        let (gx, gy) = ((x0 / px) as i64 + i as i64, (y0 / px) as i64 + j as i64 + (half * h) as i64);
                        if gx < 0 || gy < 0 || gx >= w as i64 || gy >= 2 * h as i64 { continue; }
                        let p = out.get_pixel_mut(gx as u32, gy as u32);
                        for (c, s) in [r, g, b].into_iter().enumerate() { p[c] = (s as f32 + p[c] as f32 * (1.0 - a as f32 / 255.0)).round().min(255.0) as u8; }
                    }}
                }
            }
            out.save(path).expect("png");
            println!("wrote {path}");
        }
        gpu.destroy();
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

fn main() {
    let png = std::env::args().nth(1);
    let options = eframe::NativeOptions { renderer: eframe::Renderer::Glow, viewport: egui::ViewportBuilder::default().with_inner_size([200.0, 100.0]), ..Default::default() };
    eframe::run_native("gpucheck", options, Box::new(|_| Ok(Box::new(Check { done: false, png })))).expect("eframe");
}
