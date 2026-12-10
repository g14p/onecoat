//! A sheet of invented colour pencils, drawn with OneCoat's pencil renderer (pencil.rs): what pen
//! strokes would look like if every one were drawn as a pencil in its own colour. A study, not
//! wired into the app. Usage: `colour_pencils OUT.png [PX]` (PX: content px a pixel, default 0.5).
//!
//! Colour pencil differs from graphite in three ways, all done here:
//! - pigment, not graphite: no metallic glints; a light touch leaves little wax, so the line is
//!   lighter and more see-through, and the colour deepens and saturates where the lead presses hard;
//! - wax laid over wax blends like paint (a weighted geometric mean): blue over yellow is green;
//! - the pressed paper's light and shadow (the relief) stays, a little softer.
use onecoat_viewer::ink::ribbon;
use onecoat_viewer::note::Stroke;
use onecoat_viewer::pencil::{pencil_coverage_with, Look, RELIEF};

const W: f32 = 1500.0;
const H: f32 = 1060.0;

/// The set: name and colour.
const SET: &[(&str, [u8; 3])] = &[
    ("Crimson", [0xc0, 0x26, 0x3a]),
    ("Vermilion", [0xe4, 0x4e, 0x2a]),
    ("Orange", [0xf0, 0x8a, 0x1e]),
    ("Lemon", [0xf2, 0xc4, 0x1e]),
    ("Leaf", [0x4a, 0x9c, 0x3c]),
    ("Teal", [0x1e, 0x8a, 0x8c]),
    ("Ultramarine", [0x2a, 0x4e, 0xb0]),
    ("Violet", [0x6e, 0x46, 0xa0]),
    ("Rose", [0xd2, 0x5a, 0x8c]),
    ("Umber", [0x76, 0x48, 0x2a]),
    ("Graphite", [0x45, 0x45, 0x45]),
];

struct Sheet {
    w: usize,
    h: usize,
    px: f32,
    rgb: Vec<[f32; 3]>,
}

impl Sheet {
    /// One stroke in [col]: its coverage laid on like wax (multiply), the paper's relief on top.
    fn draw(&mut self, samples: Vec<[f64; 3]>, width: f64, col: [u8; 3], graphite: bool) {
        let mut look = Look::default();
        if !graphite {
            look.glint = 0.0;
        }
        let s = Stroke { tool: "pen".into(), rgba: [col[0], col[1], col[2], 179], base_width: width, pressure_enabled: true, smooth_scale: 1.0, samples, ..Default::default() };
        let rb = ribbon(&s);
        let Some(c) = pencil_coverage_with(&rb, self.px, &look) else { return };
        let pig = col.map(|v| v as f32 / 255.0);
        // How much pigment the lead leaves at each spot: a light touch scrapes off little wax, so
        // the line is lighter and the paper shows through more (the pressure at the nearest point
        // of the line; graphite keeps the renderer's own pressure response).
        let load = |x: f32, y: f32| -> f32 {
            if graphite {
                return 1.0;
            }
            let mut best = (f32::MAX, 0.5f32);
            for (k, q) in rb.centre.iter().enumerate() {
                let d = (q[0] - x).powi(2) + (q[1] - y).powi(2);
                if d < best.0 {
                    best = (d, rb.pressure.get(k).copied().unwrap_or(0.5));
                }
            }
            let p = best.1.clamp(0.0, 1.0);
            (0.15 + 0.85 * p).powf(1.6)
        };
        for j in 0..c.height {
            for i in 0..c.width {
                let x = ((c.x0 + (i as f32 + 0.5) * c.px) / self.px) as isize;
                let y = ((c.y0 + (j as f32 + 0.5) * c.px) / self.px) as isize;
                if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
                    continue;
                }
                let k = j * c.width + i;
                if c.alpha[k] == 0 {
                    continue;
                }
                let a = c.alpha[k] as f32 / 255.0 * load(c.x0 + (i as f32 + 0.5) * c.px, c.y0 + (j as f32 + 0.5) * c.px);
                let v = c.relief.get(k).map_or(0.0, |&r| r as f32 / 127.0 * RELIEF) * if graphite { 1.0 } else { 0.7 };
                let p = &mut self.rgb[y as usize * self.w + x as usize];
                for ch in 0..3 {
                    // Pressed harder, the pigment deepens (a higher power darkens and saturates).
                    let deep = if graphite { pig[ch] } else { pig[ch].powf(1.0 + 0.7 * a) };
                    // Wax over wax blends like paint: a weighted geometric mean (blue over yellow
                    // is green, not black); on white it is the pigment, lighter where thin.
                    let mut o = if graphite { p[ch] * (1.0 - a + a * deep) } else { p[ch].max(1e-3).powf(1.0 - a) * deep.max(1e-3).powf(a) };
                    o = if v >= 0.0 { o + v * (1.0 - a) * (1.0 - o) } else { o * (1.0 + v * (1.0 - a)) };
                    p[ch] = o.clamp(0.0, 1.0);
                }
            }
        }
    }
}

fn rng(seed: u32) -> impl FnMut() -> f64 {
    let mut s = seed.max(1);
    move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % 10000) as f64 / 10000.0
    }
}

/// Loopy "handwriting" from (x, y), [len] px long.
fn scribble(x: f64, y: f64, len: f64, seed: u32) -> Vec<[f64; 3]> {
    let mut r = rng(seed);
    let f = 0.22 + r() * 0.08;
    (0..(len / 0.9) as usize)
        .map(|i| {
            let t = i as f64;
            [x + t * 0.9 + 9.0 * (t * f).cos(), y + 13.0 * (t * f * 1.3).sin(), 0.55 + 0.25 * (t * 0.05).sin()]
        })
        .collect()
}

/// A straight stroke from light to hard pressure.
fn ramp(x: f64, y: f64, len: f64) -> Vec<[f64; 3]> {
    (0..=(len as usize)).map(|i| [x + i as f64, y + 2.0 * (i as f64 * 0.02).sin(), 0.05 + 0.95 * i as f64 / len]).collect()
}

/// Hatching: short diagonal back-and-forth strokes filling a [w] × [h] box, one stroke each.
fn hatch(x: f64, y: f64, w: f64, h: f64, angle: f64, gap: f64, seed: u32) -> Vec<Vec<[f64; 3]>> {
    let mut r = rng(seed);
    let (dx, dy) = (angle.cos(), angle.sin());
    let reach = (w * w + h * h).sqrt();
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let mut out = vec![];
    let mut o = -reach / 2.0;
    while o < reach / 2.0 {
        let (ox, oy) = (cx - dy * o, cy + dx * o);
        let mut pts = vec![];
        let mut t = -reach / 2.0;
        while t < reach / 2.0 {
            let (px, py) = (ox + dx * t, oy + dy * t);
            if px >= x && px <= x + w && py >= y && py <= y + h {
                pts.push([px + (r() - 0.5) * 0.6, py + (r() - 0.5) * 0.6, 0.6]);
            }
            t += 1.0;
        }
        if pts.len() > 3 {
            out.push(pts);
        }
        o += gap;
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let px: f32 = a.get(2).map_or(0.5, |v| v.parse().unwrap());
    let (w, h) = ((W / px) as usize, (H / px) as usize);
    let mut sheet = Sheet { w, h, px, rgb: vec![[1.0, 1.0, 1.0]; w * h] };
    // A row per pencil: handwriting, a pressure ramp, a hatched patch.
    for (k, (_, col)) in SET.iter().enumerate() {
        let y = 50.0 + k as f64 * 62.0;
        let graphite = k == SET.len() - 1;
        sheet.draw(scribble(150.0, y, 330.0, 11 + k as u32), 3.5, *col, graphite);
        sheet.draw(ramp(560.0, y, 300.0), 5.0, *col, graphite);
        for s in hatch(900.0, y - 20.0, 120.0, 40.0, 0.9, 4.0, 3 + k as u32) {
            sheet.draw(s, 3.0, *col, graphite);
        }
    }
    // Mixing: a colour hatched one way, the second hatched across it.
    let mixes = [(3usize, 6usize), (3, 0), (6, 0), (5, 3), (8, 6)];
    for (m, (p, q)) in mixes.iter().enumerate() {
        let (x, y) = (1080.0 + (m % 2) as f64 * 200.0, 40.0 + (m / 2) as f64 * 150.0);
        for s in hatch(x, y, 170.0, 110.0, 0.8, 4.0, 40 + m as u32) {
            sheet.draw(s, 3.0, SET[*p].1, false);
        }
        for s in hatch(x, y, 170.0, 110.0, 2.3, 4.0, 60 + m as u32) {
            sheet.draw(s, 3.0, SET[*q].1, false);
        }
    }
    // A little drawing: a sun, leaves, sky.
    for s in hatch(1090.0, 500.0, 370.0, 120.0, 0.15, 5.0, 90) {
        sheet.draw(s, 4.0, SET[6].1, false);
    }
    for i in 0..14 {
        let t = i as f64 / 14.0 * std::f64::consts::TAU;
        let pts: Vec<[f64; 3]> = (0..60).map(|j| {
            let r = 30.0 + j as f64 * 0.8;
            [1200.0 + r * t.cos(), 560.0 + r * t.sin(), 0.8 - j as f64 / 100.0]
        }).collect();
        sheet.draw(pts, 4.0, SET[3].1, false);
    }
    for k in 0..3 {
        let pts: Vec<[f64; 3]> = (0..=360).map(|j| {
            let t = j as f64 / 360.0 * std::f64::consts::TAU;
            [1200.0 + (24.0 - k as f64 * 7.0) * t.cos(), 560.0 + (24.0 - k as f64 * 7.0) * t.sin(), 0.9]
        }).collect();
        sheet.draw(pts, 6.0, SET[2].1, false);
    }
    for leaf in 0..5 {
        let (lx, ly) = (1290.0 + leaf as f64 * 32.0, 700.0 - (leaf % 2) as f64 * 18.0);
        let pts: Vec<[f64; 3]> = (0..=200).map(|j| {
            let t = j as f64 / 200.0 * std::f64::consts::TAU;
            [lx + 14.0 * t.sin() * (t / 2.0).sin().abs(), ly - 40.0 * (1.0 - (t / 2.0).cos()) / 2.0, 0.7]
        }).collect();
        sheet.draw(pts, 3.0, SET[4].1, false);
        for s in hatch(lx - 8.0, ly - 38.0, 16.0, 36.0, 1.2, 3.0, 120 + leaf) {
            sheet.draw(s, 2.5, SET[4].1, false);
        }
    }
    sheet.draw(scribble(1090.0, 820.0, 360.0, 7), 4.0, SET[0].1, false);
    sheet.draw(scribble(1090.0, 880.0, 360.0, 8), 4.0, SET[6].1, false);
    sheet.draw(scribble(1090.0, 940.0, 360.0, 9), 4.0, SET[8].1, false);
    let bytes: Vec<u8> = sheet.rgb.iter().flat_map(|p| p.map(|v| (v * 255.0 + 0.5) as u8)).collect();
    image::save_buffer(&a[1], &bytes, w as u32, h as u32, image::ColorType::Rgb8).unwrap();
}
