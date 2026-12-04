//! Pencil strokes (pencil.rs): xnotes has no pencil, so a pen stroke that looks like graphite —
//! greyish (saturation under 30 %, channels of similar weight), 70 % ± 20 % opaque, 1 to 8 px wide —
//! is drawn as pencil, with a paper grain that is averaged down (mip-mapped) when zoomed out.

use onecoat_viewer::note::Stroke;
use onecoat_viewer::pencil::{grain_on, is_pencil, Grain, PERIOD};

fn pen(rgba: [u8; 4], width: f64) -> Stroke {
    Stroke { rgba, base_width: width, samples: vec![[0.0, 0.0, 1.0], [50.0, 0.0, 1.0]], ..Default::default() }
}

#[test]
fn grey_translucent_thin_pen_strokes_are_pencil() {
    assert!(is_pencil(&pen([64, 64, 64, 179], 3.0)), "dark grey, 70 %");
    assert!(is_pencil(&pen([0, 0, 0, 179], 2.0)), "black at 70 % is pencil too");
    assert!(is_pencil(&pen([90, 85, 80, 179], 3.0)), "warm grey, saturation 11 %");
    assert!(is_pencil(&pen([128, 128, 128, 128], 1.0)), "50 % and 1 px: the lower ends count");
    assert!(is_pencil(&pen([128, 128, 128, 230], 8.0)), "90 % and 8 px: the upper ends count");
}

#[test]
fn everything_else_stays_ink() {
    assert!(!is_pencil(&pen([64, 64, 64, 255], 3.0)), "opaque: a pen");
    assert!(!is_pencil(&pen([64, 64, 64, 100], 3.0)), "39 %: too faint");
    assert!(!is_pencil(&pen([64, 64, 64, 240], 3.0)), "94 %: too opaque");
    assert!(!is_pencil(&pen([200, 30, 30, 179], 3.0)), "red");
    assert!(!is_pencil(&pen([60, 45, 30, 179], 3.0)), "brown: saturation 50 %");
    assert!(!is_pencil(&pen([64, 64, 64, 179], 0.5)), "thinner than 1");
    assert!(!is_pencil(&pen([64, 64, 64, 179], 9.0)), "wider than 8");
    let mut h = pen([64, 64, 64, 179], 3.0);
    h.tool = "highlighter".into();
    h.highlighter_alpha = Some(0.35);
    assert!(!is_pencil(&h), "a highlighter is never pencil");
}

#[test]
fn similar_channel_weights_are_needed_even_when_dark() {
    // (40, 25, 25) has an HSL saturation of only 23 %, but one channel outweighs the others by half:
    // a dark red, not pencil.
    assert!(!is_pencil(&pen([40, 25, 25, 179], 3.0)));
    // (30, 28, 26): saturation 13 %, channels within a few levels: graphite.
    assert!(is_pencil(&pen([30, 28, 26, 179], 3.0)));
}

#[test]
fn the_grain_varies_up_close_and_evens_out_far_away() {
    let g = Grain::new();
    let stats = |footprint: f32| {
        let v: Vec<f32> = (0..4000).map(|i| g.sample(i as f32 * 0.731, i as f32 * 0.377 + (i % 13) as f32, footprint)).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32;
        (mean, var.sqrt(), v)
    };
    let (m0, s0, v0) = stats(0.25);
    assert!(v0.iter().all(|x| (0.0..=1.0).contains(x)));
    assert!(s0 > 0.08, "up close the paper's tooth shows: {s0}");
    let (m1, s1, _) = stats(64.0);
    assert!(s1 < 0.02, "zoomed far out it is one even tone (the coarse mip level): {s1}");
    assert!((m0 - m1).abs() < 0.03, "and as dark on average: {m0} vs {m1}");
    assert!((0.5..0.85).contains(&m0), "pencil keeps most of its colour: {m0}");
}

#[test]
fn the_grain_tiles_seamlessly_and_is_the_same_every_time() {
    let (a, b) = (Grain::new(), Grain::new());
    for i in 0..200 {
        let (x, y) = (i as f32 * 1.37, i as f32 * 0.91);
        assert_eq!(a.sample(x, y, 0.5), b.sample(x, y, 0.5));
        assert!((a.sample(x, y, 0.5) - a.sample(x + PERIOD, y - PERIOD, 0.5)).abs() < 1e-4);
    }
}

#[test]
fn grain_on_a_coverage_image_thins_it_like_graphite() {
    let r = onecoat_viewer::ink::ribbon(&pen([64, 64, 64, 179], 6.0));
    let mut c = onecoat_viewer::ink::coverage(&r, 0.5).unwrap();
    let before: u64 = c.alpha.iter().map(|&a| a as u64).sum();
    grain_on(&mut c);
    let after: u64 = c.alpha.iter().map(|&a| a as u64).sum();
    assert!(after < before && after * 2 > before, "lighter, not gone: {after} of {before}");
    let full = c.alpha.iter().filter(|&&a| a > 0).count();
    assert!(full > 0);
}
