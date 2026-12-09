//! Prints which pen colours OneCoat shows as pencil (`pencil::is_pencil`), as JSON for a chart:
//! `cargo run --example pencil_map > map.json`.
use onecoat_viewer::draw::{PENCIL_COLORS, PEN_COLORS};
use onecoat_viewer::note::Stroke;
use onecoat_viewer::pencil::is_pencil;

fn hsl(h: f64, s: f64, l: f64) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|v| ((v + m) * 255.0).round() as u8)
}

fn pencil(rgb: [u8; 3], alpha_pct: u32, width: f64) -> bool {
    let a = (alpha_pct as f64 * 2.55).round() as u8;
    is_pencil(&Stroke { tool: "pen".into(), rgba: [rgb[0], rgb[1], rgb[2], a], base_width: width, ..Default::default() })
}

fn main() {
    let hex = |c: [u8; 3]| format!("\"{:02x}{:02x}{:02x}\"", c[0], c[1], c[2]);
    let mut grids = Vec::new();
    for s in [0, 5, 10, 15, 20, 25, 30, 40] {
        let mut rows = Vec::new();
        for li in (1..20).rev() {
            let l = li as f64 * 0.05;
            let cells: Vec<String> = (0..24)
                .map(|hi| {
                    let c = hsl(hi as f64 * 15.0, s as f64 / 100.0, l);
                    format!("[{},{}]", hex(c), pencil(c, 70, 3.0) as u8)
                })
                .collect();
            rows.push(format!("[{}]", cells.join(",")));
        }
        grids.push(format!("{{\"sat\":{s},\"rows\":[{}]}}", rows.join(",")));
    }
    let opac: Vec<String> = (0..=100).step_by(5).map(|p| format!("[{p},{}]", pencil([0x45; 3], p, 3.0) as u8)).collect();
    let widths: Vec<String> = [0.5, 1.0, 2.0, 3.0, 5.0, 8.0, 9.0, 12.0].iter().map(|w| format!("[{w},{}]", pencil([0x45; 3], 70, *w) as u8)).collect();
    let named = |list: &[([u8; 3], &str, &str)]| -> String {
        list.iter().map(|(c, en, _)| format!("[{},\"{}\",{}]", hex(*c), en, pencil(*c, 70, 3.0) as u8)).collect::<Vec<_>>().join(",")
    };
    println!(
        "{{\"grids\":[{}],\"opacity\":[{}],\"widths\":[{}],\"pen\":[{}],\"pencil\":[{}]}}",
        grids.join(","), opac.join(","), widths.join(","), named(PEN_COLORS), named(PENCIL_COLORS)
    );
}
