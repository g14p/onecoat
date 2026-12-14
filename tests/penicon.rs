//! The short stroke the pencil in use has just drawn in the toolbar (INTENTIONS 170): drawn by the
//! pencil itself, so it looks like a real pencil line, grain and all.
use onecoat_viewer::penicon::pencil_stroke;

const HB: [u8; 3] = [0x45, 0x45, 0x45];

/// The inked part's bounds on the icon's grid: (x0, y0, x1, y1).
fn inked(s: &onecoat_viewer::penicon::IconStroke) -> (f32, f32, f32, f32) {
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for (i, p) in s.rgba.iter().enumerate() {
        if p[3] > 8 {
            let (x, y) = (i % s.width, i / s.width);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    let g = |v: usize, o: f32| o + v as f32 / s.scale;
    (g(x0, s.x0), g(y0, s.y0), g(x1, s.x0), g(y1, s.y0))
}

#[test]
fn the_icon_stroke_lies_under_the_pencils_tip() {
    let s = pencil_stroke(HB, 4.5).expect("a stroke");
    let (x0, y0, x1, y1) = inked(&s);
    // The squiggle runs from about (3.6, 21.2) to the tip at (12, 21.8) on the icon's 24 × 24 grid,
    // inside the button (the icon ends at 24).
    assert!(x0 > 2.0 && x0 < 4.5 && x1 > 11.5 && x1 < 14.0, "x {x0} .. {x1}");
    assert!(y0 > 18.0 && y0 < 21.0 && y1 > 22.5 && y1 <= 24.0, "y {y0} .. {y1}");
    assert_eq!(s.rgba.len(), s.width * s.height);
}

#[test]
fn the_icon_stroke_is_in_the_leads_colour() {
    let s = pencil_stroke(HB, 4.5).unwrap();
    let solid: Vec<_> = s.rgba.iter().filter(|p| p[3] > 0).collect();
    assert!(solid.len() > 20, "{} pixels", solid.len());
    // Premultiplied: each channel is the lead's grey times the coverage; the paper's relief shades
    // single pixels darker or lighter, so it is the lead's grey on average.
    let (c, a) = solid.iter().fold((0.0, 0.0), |(c, a), p| (c + p[0] as f32, a + p[3] as f32));
    let grey = c / a * 255.0;
    assert!((grey - HB[0] as f32).abs() < 25.0, "{grey}");
    assert!(solid.iter().all(|p| p[0] == p[1] && p[1] == p[2] && p[0] <= p[3]));
}

#[test]
fn the_icon_stroke_has_the_papers_grain() {
    // A smooth line is even along its middle; a pencil line is speckled: the paper's tooth shows.
    let s = pencil_stroke(HB, 4.5).unwrap();
    let a: Vec<f32> = s.rgba.iter().map(|p| p[3] as f32).filter(|&a| a > 0.0).collect();
    let max = a.iter().cloned().fold(0.0, f32::max);
    let inner: Vec<f32> = a.iter().cloned().filter(|&x| x > max * 0.15).collect();
    let mean = inner.iter().sum::<f32>() / inner.len() as f32;
    let sd = (inner.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / inner.len() as f32).sqrt();
    assert!(sd / mean > 0.2, "spread {sd} of mean {mean}");
    // Never solid black: graphite leaves the paper showing through.
    assert!(max < 250.0, "max {max}");
}

#[test]
fn the_icon_stroke_is_drawn_finer_on_a_sharper_screen() {
    let a = pencil_stroke(HB, 2.25).unwrap();
    let b = pencil_stroke(HB, 4.5).unwrap();
    assert!(b.width > a.width * 3 / 2 && b.height > a.height * 3 / 2, "{}x{} vs {}x{}", a.width, a.height, b.width, b.height);
}
