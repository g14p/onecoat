//! Conformance with the xnotes Android app: these are the vectors from its own
//! `app/src/test/java/com/xnotes/core/stroke/StrokeEngineTest.kt` (spec 03 §6), ported unchanged.
//! `width` means 2 × half width, as there.

use onecoat_viewer::ink::{half_width, ribbon, SMOOTH_LEN};
use onecoat_viewer::note::Stroke;

fn width(base: f64, pressure: bool, m: f64, ds: f64, p: f64, ty: f64) -> f64 {
    2.0 * half_width(base, pressure, m, ds, p, ty)
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// `StrokeEngine.build(samples, base, pressureEnabled, m, ds, …)` as a viewer stroke.
fn build(samples: Vec<[f64; 3]>, base: f64, pressure: bool, m: f64, ds: f64) -> Stroke {
    Stroke {
        tool: "calligraphy".into(), // no held ends, as build() defaults to
        samples,
        base_width: base,
        pressure_enabled: pressure,
        pressure_min_factor: m,
        direction_strength: ds,
        ..Stroke::default()
    }
}

#[test]
fn pen_width() {
    assert!(near(width(3.0, true, 0.35, 0.0, 0.0, 0.0), 1.05, 1e-9));
    assert!(near(width(3.0, true, 0.35, 0.0, 1.0, 0.0), 3.0, 1e-9));
}

#[test]
fn calligraphy_width() {
    assert!(near(width(6.0, true, 0.40, 0.60, 0.0, -1.0), 0.96, 1e-9), "thinnest");
    assert!(near(width(6.0, true, 0.40, 0.60, 1.0, 1.0), 9.6, 1e-9), "thickest");
    let ratio = width(6.0, true, 0.40, 0.60, 1.0, 1.0) / width(6.0, true, 0.40, 0.60, 1.0, -1.0);
    assert!(near(ratio, 4.0, 1e-9), "direction-only ratio");
}

#[test]
fn pressure_disabled_is_full_width() {
    assert!(near(width(4.0, false, 0.1, 0.0, 0.0, 0.0), 4.0, 1e-9));
    assert!(near(width(4.0, false, 0.1, 0.0, 1.0, 0.0), 4.0, 1e-9));
}

#[test]
fn direction_floor_clamps() {
    assert!(near(width(10.0, false, 1.0, 0.95, 1.0, -1.0), 1.0, 1e-9));
}

#[test]
fn single_sample_is_one_disc() {
    let s = Stroke { tool: "pen".into(), ..build(vec![[10.0, 20.0, 1.0]], 3.0, true, 0.35, 0.0) };
    let g = ribbon(&s);
    assert_eq!(g.centre.len(), 1);
    assert!(near(g.centre[0][0] as f64, 10.0, 1e-6) && near(g.centre[0][1] as f64, 20.0, 1e-6));
    assert!(near(g.half[0] as f64, 1.5, 1e-6));
}

#[test]
fn empty_input() {
    let g = ribbon(&build(vec![], 3.0, true, 0.35, 0.0));
    assert!(g.centre.is_empty() && g.half.is_empty());
}

#[test]
fn smoothing_lag_is_a_distance_not_a_sample_count() {
    let dense: Vec<[f64; 3]> = (0..=60).map(|i| [i as f64, 0.0, 1.0]).collect();
    let sparse: Vec<[f64; 3]> = (0..=20).map(|i| [i as f64 * 3.0, 0.0, 1.0]).collect();
    let gd = ribbon(&build(dense, 3.0, false, 1.0, 0.0));
    let gs = ribbon(&build(sparse, 3.0, false, 1.0, 0.0));
    let want = 60.0 - SMOOTH_LEN;
    assert!(near(gd.centre.last().unwrap()[0] as f64, want, 1e-4), "{:?}", gd.centre.last());
    assert!(near(gs.centre.last().unwrap()[0] as f64, want, 1e-4), "{:?}", gs.centre.last());
}

#[test]
fn the_same_gesture_at_any_zoom_is_a_scaled_copy() {
    let (ds, k) = (0.6, 0.25);
    let mut gesture: Vec<[f64; 3]> = (0..=14).map(|i| [i as f64 * 1.4, -(i as f64) * 1.4, 1.0]).collect();
    gesture.extend((1..=30).map(|i| [19.6 + i as f64 * 1.4, -19.6 + i as f64 * 1.4, 1.0]));
    let full = ribbon(&build(gesture.clone(), 6.0, false, 1.0, ds));
    let zoomed = ribbon(&Stroke {
        smooth_scale: k,
        ..build(gesture.iter().map(|p| [p[0] * k, p[1] * k, p[2]]).collect(), 6.0 * k, false, 1.0, ds)
    });
    assert_eq!(full.centre.len(), zoomed.centre.len());
    for i in 0..full.centre.len() {
        let kk = k as f32;
        assert!((full.half[i] * kk - zoomed.half[i]).abs() < 1e-5, "half width at {i}");
        assert!((full.centre[i][0] * kk - zoomed.centre[i][0]).abs() < 1e-4, "x at {i}");
        assert!((full.centre[i][1] * kk - zoomed.centre[i][1]).abs() < 1e-4, "y at {i}");
    }
    let (mx, mn) = full.half.iter().fold((f32::MIN, f32::MAX), |(a, b), h| (a.max(*h), b.min(*h)));
    assert!(mx > 1.8 * mn, "the stroke really does thicken");
}

fn taper(samples: Vec<[f64; 3]>, tip: f64) -> Stroke {
    Stroke { tool: "taper".into(), taper_enabled: true, taper_min_factor: tip, straight: true, ..build(samples, 4.0, false, 1.0, 0.0) }
}

#[test]
fn taper_spans_the_whole_stroke_from_head_to_tip() {
    let pts: Vec<[f64; 3]> = (0..=10).map(|i| [i as f64 * 10.0, 0.0, 1.0]).collect();
    let plain = ribbon(&build(pts.clone(), 4.0, false, 1.0, 0.0));
    let t = ribbon(&taper(pts, 0.0));
    assert!(near(plain.half[0] as f64, 2.0, 1e-6));
    assert!(near(t.half[0] as f64, 2.0, 1e-6), "head: full width");
    assert!(near(t.half[5] as f64, 1.0, 1e-6), "halfway: half of full");
    assert!(near(t.half[10] as f64, 0.0, 1e-6), "tail: a point");
    assert!(t.half.windows(2).all(|w| w[0] > w[1]), "eases monotonically");
}

#[test]
fn taper_ignores_very_short_strokes() {
    let g = ribbon(&Stroke { straight: false, ..taper(vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0]], 0.0) });
    assert!(near(g.half[0] as f64, 2.0, 1e-6));
}

#[test]
fn taper_profile_scales_with_stroke_length() {
    let a = ribbon(&taper((0..=10).map(|i| [i as f64 * 10.0, 0.0, 1.0]).collect(), 0.0));
    let b = ribbon(&taper((0..=20).map(|i| [i as f64 * 10.0, 0.0, 1.0]).collect(), 0.0));
    assert!(near(a.half[5] as f64, b.half[10] as f64, 1e-6));
    assert!(near(a.half[0] as f64, b.half[0] as f64, 1e-6));
    assert!(near(a.half[10] as f64, b.half[20] as f64, 1e-6));
}

#[test]
fn taper_bottoms_out_at_the_tip_width_floor() {
    let g = ribbon(&taper((0..=10).map(|i| [i as f64 * 10.0, 0.0, 1.0]).collect(), 0.25));
    assert!(near(g.half[0] as f64, 2.0, 1e-6), "head: full width");
    assert!(near(g.half[10] as f64, 0.5, 1e-6), "tail: 0.25 of full");
    assert!(near(g.half[5] as f64, 1.25, 1e-6), "halfway: 0.25 + 0.75·0.5 of full");
}
