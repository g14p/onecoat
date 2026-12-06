//! Fast strokes stay round: every pointer sample is kept, and where samples are far apart the
//! stroke is curved through them (INTENTIONS 54).

use onecoat_viewer::inkcapture::Capture;

fn circle(samples: usize, r: f64) -> Vec<[f64; 3]> {
    (0..=samples).map(|i| {
        let a = i as f64 / samples as f64 * std::f64::consts::TAU;
        [100.0 + r * a.cos(), 100.0 + r * a.sin(), 0.5]
    }).collect()
}

fn capture(samples: &[[f64; 3]], gap: f64) -> Vec<[f64; 3]> {
    let mut c = Capture::default();
    let mut points = vec![samples[0]];
    c.start(samples[0]);
    for p in &samples[1..] {
        c.add(&mut points, *p, gap);
    }
    c.finish(&mut points, gap);
    points
}

#[test]
fn a_fast_circle_with_few_samples_comes_out_round() {
    let r = 50.0;
    let samples = circle(10, r); // a fast circle: a sample every 36°
    let points = capture(&samples, 2.0);
    // Straight lines between the samples would cut 50·(1−cos 18°) ≈ 2.4 in; the curve stays close.
    let worst = points.iter().map(|p| ((p[0] - 100.0).hypot(p[1] - 100.0) - r).abs()).fold(0.0, f64::max);
    assert!(worst < 0.6, "off the circle by {worst}");
    let gap = points.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).fold(0.0, f64::max);
    assert!(gap <= 2.0 + 1e-9, "points at most 2 apart, got {gap}");
    for s in &samples {
        assert!(points.iter().any(|p| p[0] == s[0] && p[1] == s[1]), "every sample stays in the stroke");
    }
}

#[test]
fn close_samples_are_kept_as_they_are() {
    let samples: Vec<[f64; 3]> = (0..20).map(|i| [i as f64 * 0.5, 0.0, 0.5]).collect();
    assert_eq!(capture(&samples, 2.0), samples);
}

#[test]
fn pressure_is_blended_along_the_curve_and_a_single_tap_stays_a_dot() {
    let samples = vec![[0.0, 0.0, 0.2], [10.0, 0.0, 0.8]];
    let points = capture(&samples, 1.0);
    assert!(points.len() > 5);
    assert!(points.windows(2).all(|w| w[1][2] >= w[0][2]), "pressure goes up evenly");
    assert_eq!(capture(&[[3.0, 4.0, 0.5]], 1.0), vec![[3.0, 4.0, 0.5]]);
}

#[test]
fn repeated_samples_at_one_spot_do_not_make_nan() {
    let samples = vec![[0.0, 0.0, 0.5], [0.0, 0.0, 0.5], [10.0, 0.0, 0.5], [10.0, 0.0, 0.5], [20.0, 5.0, 0.5]];
    let points = capture(&samples, 1.0);
    assert!(points.iter().all(|p| p.iter().all(|v| v.is_finite())));
}
