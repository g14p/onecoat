//! Smooth scrolling and zooming from uneven touchpad input: the low-pass filter (src/smooth.rs)
//! and the view that uses it (src/view.rs). Touchpads report in bursts (two events in one frame,
//! none in the next), frames come at uneven intervals, pinch scales jitter. The page must still move
//! evenly, arrive exactly where the input says, never overshoot and come to rest.

use onecoat_viewer::smooth::Lowpass;
use onecoat_viewer::view::View;

const CONTENT: [f32; 2] = [1000.0, 100_000.0];
const VIEWPORT: [f32; 2] = [800.0, 600.0];
const FRAME: f64 = 1.0 / 60.0;

/// A small deterministic random number generator.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % 1_000_000) as f64 / 1_000_000.0
    }
}

fn settle(v: &mut View, mut t: f64, secs: f64) -> f64 {
    let end = t + secs;
    while t < end {
        t += FRAME;
        v.step(t, CONTENT, VIEWPORT);
    }
    t
}

/// The largest change of per-frame movement from one frame to the next (how jerky it looks).
fn jerk(pos: &[f32]) -> f32 {
    let d: Vec<f32> = pos.windows(2).map(|w| w[1] - w[0]).collect();
    d.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn no_smoothing_passes_straight_through() {
    let mut f = Lowpass::new(0.0, 2, 0.0);
    assert_eq!(f.step(10.0, FRAME), 10.0);
    let mut v = View::new();
    v.scroll_tau = 0.0;
    v.step(0.0, CONTENT, VIEWPORT);
    v.scroll_points([0.0, 37.0], FRAME);
    v.step(FRAME, CONTENT, VIEWPORT);
    assert_eq!(v.offset[1], 37.0, "smoothing off (Settings, debug): 1:1 at once");
}

#[test]
fn a_step_is_followed_without_overshoot_and_arrives() {
    for stages in 1..=3 {
        let mut f = Lowpass::new(0.02, stages, 0.0);
        let mut last = 0.0;
        for _ in 0..60 {
            let y = f.step(100.0, FRAME);
            assert!(y >= last - 1e-9, "{stages} stages: only ever forward");
            assert!(y <= 100.0 + 1e-9, "{stages} stages: never past the target");
            last = y;
        }
        assert!((last - 100.0).abs() < 0.01, "{stages} stages: arrives within a second: {last}");
    }
}

#[test]
fn the_filter_does_not_care_how_frames_are_cut() {
    // One frame of 2 dt or two of dt: the same, for one stage exactly, for two closely.
    let mut a = Lowpass::new(0.03, 1, 0.0);
    let mut b = a.clone();
    a.step(50.0, 2.0 * FRAME);
    b.step(50.0, FRAME);
    b.step(50.0, FRAME);
    assert!((a.value() - b.value()).abs() < 1e-9);
    let mut a = Lowpass::new(0.03, 2, 0.0);
    let mut b = a.clone();
    for _ in 0..10 {
        a.step(50.0, 2.0 * FRAME);
    }
    for _ in 0..20 {
        b.step(50.0, FRAME);
    }
    assert!((a.value() - b.value()).abs() < 1.5, "{} vs {}", a.value(), b.value());
}

#[test]
fn bad_input_and_stalls_do_nothing_strange() {
    let mut f = Lowpass::new(0.02, 2, 5.0);
    assert_eq!(f.step(f64::NAN, FRAME), 5.0);
    assert_eq!(f.step(f64::INFINITY, FRAME), 5.0);
    let y = f.step(10.0, 30.0); // the app stalled for half a minute
    assert!(y.is_finite() && y <= 10.0 && y > 9.9);
    let y = f.step(20.0, -1.0); // the clock went backwards
    assert!(y.is_finite() && (y - 10.0).abs() < 0.2);
    let mut v = View::new();
    v.scroll_points([f32::NAN, 10.0], 0.0);
    v.step(FRAME, CONTENT, VIEWPORT);
    assert!(v.offset[0].is_finite() && v.offset[1].is_finite());
}

/// Touchpad events in bursts: 60 points every third frame (an even 20 points a frame on average).
#[test]
fn bursty_touchpad_scrolling_moves_the_page_evenly() {
    let mut v = View::new();
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    let mut input = vec![];
    let mut shown = vec![];
    let mut sent = 0.0;
    for frame in 0..60 {
        t += FRAME;
        if frame % 3 == 0 {
            v.scroll_points([0.0, 60.0], t);
            sent += 60.0;
        }
        v.step(t, CONTENT, VIEWPORT);
        input.push(sent);
        shown.push(v.offset[1]);
    }
    let (ji, js) = (jerk(&input), jerk(&shown));
    assert!(js < ji * 0.5, "the page moves far more evenly than the input: jerk {js} vs {ji}");
    // It keeps up: never more than a few frames' worth behind.
    for (i, s) in input.iter().zip(&shown) {
        assert!(i - s <= 60.0 + 25.0, "lag {} at {i}", i - s);
        assert!(s <= &(i + 0.01), "never ahead of the input");
    }
}

#[test]
fn uneven_frame_times_still_give_an_even_speed() {
    let mut rng = Rng(7);
    let mut v = View::new();
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    // Fingers moving at 1200 points a second; events come with each frame, frames every 8..33 ms.
    let mut speeds = vec![];
    let mut last = (t, v.offset[1]);
    for n in 0..120 {
        let dt = 0.008 + 0.025 * rng.next();
        t += dt;
        v.scroll_points([0.0, (1200.0 * dt) as f32], t);
        v.step(t, CONTENT, VIEWPORT);
        if n > 20 && n % 10 == 0 {
            speeds.push((v.offset[1] - last.1) as f64 / (t - last.0));
            last = (t, v.offset[1]);
        } else if n == 20 {
            last = (t, v.offset[1]);
        }
    }
    for s in &speeds {
        assert!((s - 1200.0).abs() < 1200.0 * 0.15, "speed {s} (want 1200)");
    }
}

#[test]
fn every_point_scrolled_arrives_none_is_lost_and_it_comes_to_rest() {
    let mut rng = Rng(99);
    let mut v = View::new();
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    let mut total = 0.0f32;
    for _ in 0..50 {
        t += FRAME * (0.5 + rng.next());
        let d = (rng.next() * 40.0) as f32;
        total += d;
        v.scroll_points([0.0, d], t);
        v.step(t, CONTENT, VIEWPORT);
    }
    let lifted = v.goal()[1];
    assert!((lifted - total).abs() < 0.01, "the goal is exactly the sum: {lifted} vs {total}");
    let t = settle(&mut v, t, 5.0);
    assert!(v.offset[1] >= total, "then coasts on from there: {}", v.offset[1]);
    let before = v.offset[1];
    settle(&mut v, t, 0.5);
    assert_eq!(v.offset[1], before);
    assert!(!v.moving(), "and rests: no endless repainting");
}

#[test]
fn turning_back_quickly_does_not_overshoot() {
    let mut v = View::new();
    v.set_offset([0.0, 5000.0]);
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    let mut furthest = 5000.0f32;
    let mut goal_max = 5000.0f32;
    for i in 0..30 {
        t += FRAME;
        let d = if i < 10 { 30.0 } else { -30.0 };
        v.scroll_points([0.0, d], t);
        goal_max = goal_max.max(v.goal()[1]);
        v.step(t, CONTENT, VIEWPORT);
        furthest = furthest.max(v.offset[1]);
    }
    assert!(furthest <= goal_max + 0.01, "never further than the fingers went: {furthest} vs {goal_max}");
}

#[test]
fn scroll_speed_scales_wheel_touchpad_and_keys() {
    for speed in [0.5f32, 1.0, 2.0] {
        let mut v = View::new();
        v.speed = speed;
        v.step(0.0, CONTENT, VIEWPORT);
        v.scroll_lines([0.0, 1.0]);
        let t = settle(&mut v, 0.0, 1.0);
        let wheel = v.offset[1];
        assert!((wheel - 140.0 * speed).abs() < 1.0, "speed {speed}: a notch goes {wheel}");
        v.scroll_points([0.0, 10.0], t + FRAME);
        assert!((v.goal()[1] - wheel - 10.0 * speed).abs() < 0.01);
    }
}

/// A pinch whose scale jitters by ±3 % around a steady widening, events in bursts.
#[test]
fn a_jittery_pinch_zooms_smoothly_and_keeps_the_point_under_the_fingers() {
    let mut rng = Rng(3);
    let mut v = View::new();
    // Off the edges: at an edge, zooming out (a wobble) rightly pushes against it.
    v.set_offset([100.0, 3000.0]);
    let anchor = [300.0f32, 250.0];
    let content_at = |v: &View| [(v.offset[0] + anchor[0]) / v.zoom, (v.offset[1] + anchor[1]) / v.zoom];
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    let start = content_at(&v);
    let mut last_scale = 1.0f64;
    let mut zooms = vec![];
    let mut raw = vec![];
    for frame in 0..90 {
        t += FRAME;
        let events = [0usize, 2, 1][frame % 3];
        for _ in 0..events {
            let trend = 1.0 + 0.6 * (frame as f64 / 90.0);
            let s = trend * (1.0 + 0.06 * (rng.next() - 0.5));
            v.zoom_by((s / last_scale) as f32, anchor);
            last_scale = s;
            raw.push(s as f32);
        }
        // As the app does: the content measured at the zoom shown.
        v.step(t, [CONTENT[0] * v.zoom, CONTENT[1] * v.zoom], VIEWPORT);
        zooms.push(v.zoom);
        let now = content_at(&v);
        assert!((now[0] - start[0]).abs() < 0.5 && (now[1] - start[1]).abs() < 0.5, "frame {frame}: the point under the fingers stays: {start:?} -> {now:?}");
    }
    // Back-and-forth wobble of the raw scale is mostly filtered away.
    let back = |z: &[f32]| -> f32 { z.windows(2).map(|w| (w[1] - w[0]).min(0.0).abs()).sum() };
    let (wobble, raw_wobble) = (back(&zooms), back(&raw));
    assert!(wobble < raw_wobble * 0.1, "the zoom hardly ever steps back: {wobble} (the fingers: {raw_wobble})");
    settle(&mut v, t, 1.0);
    assert!((v.zoom as f64 - last_scale).abs() < 0.002, "and arrives at the pinch's scale: {} vs {last_scale}", v.zoom);
    assert!(!v.moving());
}

#[test]
fn smooth_zoom_stops_at_the_limits_without_bouncing() {
    let mut v = View::new();
    v.step(0.0, CONTENT, VIEWPORT);
    for _ in 0..20 {
        v.zoom_by(1.5, [100.0, 100.0]);
    }
    let mut t = 0.0;
    let mut last = v.zoom;
    for _ in 0..120 {
        t += FRAME;
        v.step(t, CONTENT, VIEWPORT);
        assert!(v.zoom >= last - 1e-6 && v.zoom <= 4.0 + 1e-6);
        last = v.zoom;
    }
    assert_eq!(v.zoom, 4.0);
    v.zoom_by(1e-6, [0.0, 0.0]);
    settle(&mut v, t, 2.0);
    assert!((v.zoom - 0.2).abs() < 1e-4);
}

#[test]
fn zooming_and_scrolling_at_once_stay_consistent() {
    let mut v = View::new();
    v.set_offset([0.0, 1000.0]);
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    for _ in 0..30 {
        t += FRAME;
        v.zoom_by(1.01, [400.0, 300.0]);
        v.scroll_points([0.0, 10.0], t);
        v.step(t, CONTENT, VIEWPORT);
        assert!(v.offset[1].is_finite() && v.offset[1] >= 0.0);
    }
    settle(&mut v, t, 3.0);
    assert!(!v.moving());
    assert!((v.zoom - 1.01f32.powi(30)).abs() < 0.01);
}

/// Zooming in at the right edge of the content: the point under the pointer stays, though the
/// content size the app passed was measured before this frame's zoom.
#[test]
fn zooming_in_at_an_edge_keeps_the_point_under_the_pointer() {
    let mut v = View::new();
    v.step(0.0, CONTENT, VIEWPORT);
    v.set_offset([200.0, 500.0]); // right edge: 1000 wide in 800
    let anchor = [700.0f32, 300.0];
    let at = |v: &View| [(v.offset[0] + anchor[0]) / v.zoom, (v.offset[1] + anchor[1]) / v.zoom];
    let start = at(&v);
    v.zoom_by(1.5, anchor);
    let mut t = 0.0;
    for _ in 0..60 {
        t += FRAME;
        let measured = [CONTENT[0] * v.zoom, CONTENT[1] * v.zoom];
        v.step(t, measured, VIEWPORT);
        let now = at(&v);
        assert!((now[0] - start[0]).abs() < 0.5 && (now[1] - start[1]).abs() < 0.5, "{start:?} -> {now:?} at zoom {}", v.zoom);
    }
    assert!((v.zoom - 1.5).abs() < 0.01);
}
