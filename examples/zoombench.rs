// Frame cost of text drawn at a new size every frame (a zoom) against a few fixed sizes.
use eframe::egui::{self, FontId, Color32, Pos2};
use std::time::Instant;
fn run(label: &str, size: impl Fn(usize) -> f32) {
    let ctx = egui::Context::default();
    let t = Instant::now();
    let mut worst = 0.0f64;
    let mut font_bytes = 0usize;
    for f in 0..120 {
        let ft = Instant::now();
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            {
                for (k, txt) in ["text1", "text2", "text3", "text4", "Quarterly meeting", "Donnerstag, 4. Dezember 2026 20:19"].iter().enumerate() {
                    let g = ui.painter().layout_no_wrap(txt.to_string(), FontId::proportional(size(f) * (1.0 + k as f32 * 0.1)), Color32::BLACK);
                    ui.painter().galley(Pos2::new(10.0, 10.0 + 40.0 * k as f32), g, Color32::BLACK);
                }
            }
        });
        let prims = ctx.tessellate(out.shapes, 1.0);
        let _ = prims;
        for ds in out.textures_delta.set.values() { for d in ds { font_bytes += d.image.width() * d.image.height() * 4; } }
        worst = worst.max(ft.elapsed().as_secs_f64() * 1000.0);
    }
    println!("{label}: {:.1} ms/frame avg, worst {worst:.1} ms, texture upload {:.1} MB", t.elapsed().as_secs_f64() * 1000.0 / 120.0, font_bytes as f64 / 1e6);
}
fn main() {
    run("new size each frame", |f| 14.0 * 1.012f32.powi(f as i32));
    run("fixed size", |_| 14.0);
}
