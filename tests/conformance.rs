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

// --- Speed pen (§1.1): StrokeEngineTest's speed vectors, ported unchanged. ---

/// `StrokeEngine.build(samples, base, false, 1.0, 0.0, speedStrength, speedScale, speedTop)`:
/// samples are `[x, y, pressure, ms]`.
fn speed(pts: &[[f64; 4]], base: f64, strength: f64, scale: f64, top: f64) -> Vec<f32> {
    let s = Stroke {
        tool: "speed".into(),
        samples: pts.iter().map(|p| [p[0], p[1], p[2]]).collect(),
        times: pts.iter().map(|p| p[3]).collect(),
        base_width: base,
        pressure_enabled: false,
        pressure_min_factor: 1.0,
        speed_strength: strength,
        speed_scale: scale,
        speed_top: top,
        ..Stroke::default()
    };
    ribbon(&s).half
}

fn max(v: &[f32]) -> f32 {
    v.iter().cloned().fold(f32::MIN, f32::max)
}
fn min(v: &[f32]) -> f32 {
    v.iter().cloned().fold(f32::MAX, f32::min)
}

#[test]
fn speed_thins_fast_strokes() {
    let slow: Vec<[f64; 4]> = (0..=5).map(|i| [i as f64 * 10.0, 0.0, 1.0, i as f64 * 100.0]).collect();
    let fast: Vec<[f64; 4]> = (0..=5).map(|i| [i as f64 * 10.0, 0.0, 1.0, i as f64 * 5.0]).collect();
    let g_slow = speed(&slow, 4.0, 0.8, 1.0, 0.6);
    let g_fast = speed(&fast, 4.0, 0.8, 1.0, 0.6);
    assert!(max(&g_slow) > 1.8);
    assert!(max(&g_fast) < 2.0);
    assert!(min(&g_fast) < 1.0);
}

#[test]
fn speed_off_ignores_timing() {
    let slow: Vec<[f64; 4]> = (0..=5).map(|i| [i as f64 * 10.0, 0.0, 1.0, i as f64 * 100.0]).collect();
    let fast: Vec<[f64; 4]> = (0..=5).map(|i| [i as f64 * 10.0, 0.0, 1.0, i as f64 * 5.0]).collect();
    assert_eq!(speed(&slow, 4.0, 0.0, 1.0, 0.6), speed(&fast, 4.0, 0.0, 1.0, 0.6));
}

#[test]
fn speed_scale_scales_perceived_speed() {
    let pts: Vec<[f64; 4]> = (0..=5).map(|i| [i as f64 * 10.0, 0.0, 1.0, i as f64 * 100.0]).collect();
    let unscaled = speed(&pts, 4.0, 0.8, 1.0, 0.6);
    let scaled = speed(&pts, 4.0, 0.8, 5.0, 0.6);
    assert!(max(&unscaled) > 1.8);
    assert!(max(&scaled) < max(&unscaled));
}

#[test]
fn speed_keeps_an_even_width_through_a_constant_speed_corner() {
    let mut pts: Vec<[f64; 4]> = (0..=10).map(|i| [i as f64 * 8.0, 0.0, 1.0, i as f64 * 8.0]).collect();
    pts.extend((1..=10).map(|i| [80.0, -(i as f64) * 8.0, 1.0, (10 + i) as f64 * 8.0]));
    let g = speed(&pts, 4.0, 0.8, 0.5, 0.6);
    let (hi, lo) = (max(&g) as f64, min(&g) as f64);
    assert!(hi < 1.9 && lo > 0.5, "partially thinned, not saturated: {lo}..{hi}");
    assert!(near(hi, lo, 1e-5), "even width through the corner: {lo}..{hi}");
}

const PX_PER_MM: f64 = 249.0 / 25.4;
const HAND_SCALE: f64 = 160.0 / 280.0;

fn min_jerk(u: f64) -> f64 {
    let t = u.clamp(0.0, 1.0);
    t * t * t * (10.0 - 15.0 * t + 6.0 * t * t)
}

/// A hand's 'V': two 10 mm min-jerk legs of 150 ms, through a 240 Hz pen, whole-ms times and a 1 px gate.
fn hand_v(pause: f64, rest: f64) -> Vec<[f64; 4]> {
    let leg = 150.0;
    let (dx, dy) = (5.0 * PX_PER_MM, 8.66 * PX_PER_MM);
    let total = rest + leg + pause + leg;
    let at = |t: f64| {
        let u = t - rest;
        if u <= 0.0 {
            (0.0, 0.0)
        } else if u < leg {
            let m = min_jerk(u / leg);
            (dx * m, dy * m)
        } else if u < leg + pause {
            (dx, dy)
        } else {
            let m = min_jerk((u - leg - pause) / leg);
            (dx + dx * m, dy - dy * m)
        }
    };
    let mut out: Vec<[f64; 4]> = vec![];
    let mut k = 0;
    while k as f64 * 1000.0 / 240.0 <= total {
        let t = k as f64 * 1000.0 / 240.0;
        let (x, y) = at(t);
        if out.last().is_none_or(|l| (l[0] - x).abs() + (l[1] - y).abs() >= 1.0) {
            out.push([x, y, 1.0, t.floor()]);
        }
        k += 1;
    }
    let (ex, ey) = at(total);
    out.push([ex, ey, 1.0, total.floor()]);
    out
}

fn speed_v(w: f64, pause: f64, rest: f64) -> onecoat_viewer::ink::Ribbon {
    let pts = hand_v(pause, rest);
    ribbon(&Stroke {
        tool: "speed".into(),
        samples: pts.iter().map(|p| [p[0], p[1], p[2]]).collect(),
        times: pts.iter().map(|p| p[3]).collect(),
        base_width: w,
        pressure_enabled: false,
        pressure_min_factor: 1.0,
        speed_strength: 0.8,
        speed_scale: HAND_SCALE,
        ..Stroke::default()
    })
}

fn steepest(r: &onecoat_viewer::ink::Ribbon) -> f64 {
    let mut worst = 0.0f64;
    for i in 0..r.centre.len() - 1 {
        let d = ((r.centre[i + 1][0] - r.centre[i][0]) as f64).hypot((r.centre[i + 1][1] - r.centre[i][1]) as f64);
        let dr = (r.half[i + 1] - r.half[i]).abs() as f64;
        worst = worst.max(if d > 1e-9 { dr / d } else if dr > 1e-9 { f64::MAX } else { 0.0 });
    }
    worst
}

#[test]
fn speed_edges_stay_gentle_at_every_width() {
    for w in [4.0, 10.0, 20.0, 40.0] {
        for pause in [0.0, 80.0] {
            let edge = steepest(&speed_v(w, pause, 0.0));
            assert!(edge < 0.5, "width {w}, pause {pause}: steepest edge {edge}");
        }
    }
}

#[test]
fn holding_still_neither_widens_nor_thins() {
    let plain = speed_v(20.0, 0.0, 0.0);
    let corner = max(&plain.half) as f64;
    let paused = max(&speed_v(20.0, 300.0, 0.0).half) as f64;
    assert!(near(corner, paused, 0.05 * corner), "a paused corner {corner} vs {paused}");
    let rested = speed_v(20.0, 0.0, 300.0).half[0] as f64;
    assert!(near(plain.half[0] as f64, rested, 0.05 * plain.half[0] as f64), "a rest at pen-down");
}

#[test]
fn stored_speed_widths_are_what_the_engine_applies() {
    let pts = hand_v(0.0, 0.0);
    let base = Stroke {
        tool: "speed".into(),
        samples: pts.iter().map(|p| [p[0], p[1], p[2]]).collect(),
        times: pts.iter().map(|p| p[3]).collect(),
        base_width: 20.0,
        pressure_enabled: false,
        pressure_min_factor: 1.0,
        speed_strength: 0.8,
        speed_scale: HAND_SCALE,
        ..Stroke::default()
    };
    let f = onecoat_viewer::ink::speed_widths(&base);
    let kept = Stroke { widths: f, ..base.clone() };
    assert_eq!(ribbon(&base).half, ribbon(&kept).half);
}

#[test]
fn top_speed_sets_where_the_line_is_thinnest() {
    let pts: Vec<[f64; 4]> = (0..=40).map(|i| [i as f64 * 2.0, 0.0, 1.0, i as f64 * 4.0]).collect();
    let partial = speed(&pts, 4.0, 0.8, 1.0, 0.6);
    let full = speed(&pts, 4.0, 0.8, 1.0, 0.4);
    assert!(near(full[20] as f64, 0.4, 1e-6), "{}", full[20]);
    assert!(partial[20] > 0.5);
}
