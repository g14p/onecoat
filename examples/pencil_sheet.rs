//! Renders pencil strokes to a PNG through the pencil renderer (pencil.rs), to compare its look
//! with a photo of real graphite. Usage: pencil_sheet STROKES OUT.png WIDTH HEIGHT [PX]
//! STROKES: one stroke per line, "width x,y x,y …" in content px; PX: content px per pixel.
use onecoat_viewer::ink::ribbon;
use onecoat_viewer::note::Stroke;
use onecoat_viewer::pencil::{pencil_coverage_with, shown_opacity, Look};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h): (usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let px: f32 = a.get(5).map_or(1.0, |v| v.parse().unwrap());
    // LOOK="press=0.8 grit=1.2 …" overrides the default look's numbers, for tuning.
    let mut look = Look::default();
    for kv in std::env::var("LOOK").unwrap_or_default().split_whitespace() {
        let (k, v) = kv.split_once('=').unwrap();
        let f: f32 = v.parse().unwrap();
        match k {
            "streak_along" => look.streak_along = f,
            "streak_across" => look.streak_across = f,
            "tooth" => look.tooth = f,
            "streak_mix" => look.streak_mix = f,
            "octaves" => look.octaves = f as u32,
            "gain" => look.gain = f,
            "press" => look.press = f,
            "grit" => look.grit = f,
            "core_from" => look.core_from = f,
            "core_to" => look.core_to = f,
            "ragged" => look.ragged = f,
            "set" => look.set = f,
            "lift" => look.lift = f,
            "photo" => look.photo = f,
            "paper" => look.paper = f,
            "paper_texel" => look.paper_texel = f,
            "uneven" => look.uneven = f,
            "uneven_size" => look.uneven_size = f,
            "taper" => look.taper = f,
            "fleck" => look.fleck = f,
            "dark_from" => look.dark_from = f,
            "dark_to" => look.dark_to = f,
            "fleck_size" => look.fleck_size = f,
            "max" => look.max = f,
            _ => panic!("unknown {k}"),
        }
    }
    let mut img = vec![255.0f32; w * h];
    let grey = 0x45 as f32;
    let op = shown_opacity(179);
    for line in std::fs::read_to_string(&a[1]).unwrap().lines().filter(|l| !l.trim().is_empty()) {
        let mut parts = line.split_whitespace();
        let width: f64 = parts.next().unwrap().parse().unwrap();
        let samples: Vec<[f64; 3]> = parts.map(|p| {
            let v: Vec<f64> = p.split(',').map(|t| t.parse().unwrap()).collect();
            [v[0], v[1], v.get(2).copied().unwrap_or(0.5)]
        }).collect();
        let s = Stroke { rgba: [0x45, 0x45, 0x45, 179], base_width: width, pressure_enabled: false, smooth_scale: 1.0, samples, ..Default::default() };
        let Some(c) = pencil_coverage_with(&ribbon(&s), px, &look) else { continue };
        for j in 0..c.height {
            for i in 0..c.width {
                let x = ((c.x0 + (i as f32 + 0.5) * c.px) / px) as isize;
                let y = ((c.y0 + (j as f32 + 0.5) * c.px) / px) as isize;
                if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                    continue;
                }
                let k = c.alpha[j * c.width + i] as f32 / 255.0 * op;
                let p = &mut img[y as usize * w + x as usize];
                *p = *p * (1.0 - k) + grey * k;
            }
        }
    }
    let bytes: Vec<u8> = img.iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect();
    image::GrayImage::from_raw(w as u32, h as u32, bytes).unwrap().save(&a[2]).unwrap();
}
