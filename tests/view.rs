//! Scrolling and zooming behave as in Firefox on Linux (INTENTIONS 112). The numbers are
//! Firefox 161's, measured in Xvfb (a page recording `scrollY` every frame) and read from its
//! source (ScrollAnimationBezierPhysics, StaticPrefList): a wheel notch is 114 px, an arrow key
//! 57 px, Page Down the window less two lines; wheel steps glide for twice the time between
//! notches (50 to 200 ms), keys for 150 ms; full zoom steps through fixed levels at once.
use onecoat_viewer::view::{View, ZOOM_STEPS};

const VP: [f32; 2] = [1000.0, 650.0];
const CONTENT: [f32; 2] = [1000.0, 100_000.0];

/// Frames of 1/60 s from [t] for [secs]; the time after.
fn run(v: &mut View, t: f64, secs: f64) -> f64 {
    let mut t = t;
    let end = t + secs;
    while t < end - 1e-9 {
        t += 1.0 / 60.0;
        v.step(t, CONTENT, VP);
    }
    t
}

fn fresh() -> (View, f64) {
    let mut v = View::new();
    v.step(0.0, CONTENT, VP);
    (v, 0.0)
}

#[test]
fn a_wheel_notch_scrolls_114_px_and_glides_for_200_ms() {
    let (mut v, t) = fresh();
    v.scroll_lines_at([0.0, 1.0], t);
    let t1 = run(&mut v, t, 0.1);
    let mid = v.offset[1];
    assert!(mid > 30.0 && mid < 114.0, "half-way it is on its way: {mid}");
    let t2 = run(&mut v, t1, 0.12);
    assert!((v.offset[1] - 114.0).abs() < 0.01, "arrived after 200 ms: {}", v.offset[1]);
    run(&mut v, t2, 0.5);
    assert_eq!(v.offset[1], 114.0, "and stays: no acceleration, no overshoot");
    assert!(!v.moving());
}

#[test]
fn the_glide_starts_slowly_and_ends_softly_as_firefox_s_curve() {
    let (mut v, t) = fresh();
    v.scroll_lines_at([0.0, 1.0], t);
    // Firefox's timing function with no speed before: control points (0, 0) and (0.6, 1).
    let mut t = t;
    let mut seen = vec![];
    for _ in 0..12 {
        t = run(&mut v, t, 1.0 / 60.0);
        seen.push(v.offset[1]);
    }
    let steps: Vec<f32> = seen.windows(2).map(|w| w[1] - w[0]).collect();
    let fastest = steps.iter().cloned().fold(0.0, f32::max);
    assert!(steps[0] < fastest && *steps.last().unwrap() < fastest * 0.5, "eases in and out: {steps:?}");
    assert!(seen.windows(2).all(|w| w[1] >= w[0]), "never goes back: {seen:?}");
}

#[test]
fn quick_notches_add_up_exactly_and_glide_shorter() {
    // Three notches 30 ms apart: 342 px in all, at rest about 120 ms after the last (Firefox).
    let (mut v, mut t) = fresh();
    for _ in 0..3 {
        v.scroll_lines_at([0.0, 1.0], t);
        t = run(&mut v, t, 0.03);
    }
    assert!(v.moving());
    let t = run(&mut v, t, 0.12);
    assert!((v.offset[1] - 342.0).abs() < 0.5, "{}", v.offset[1]);
    run(&mut v, t, 0.3);
    assert_eq!(v.offset[1], 342.0, "exactly three notches, no acceleration");
}

#[test]
fn a_new_notch_mid_glide_keeps_the_speed() {
    let (mut v, t) = fresh();
    v.scroll_lines_at([0.0, 1.0], t);
    let t = run(&mut v, t, 0.1);
    let before = v.offset[1];
    let t = run(&mut v, t, 1.0 / 60.0);
    let speed = v.offset[1] - before;
    v.scroll_lines_at([0.0, 1.0], t);
    let at = v.offset[1];
    run(&mut v, t, 1.0 / 60.0);
    let after = v.offset[1] - at;
    assert!(after > speed * 0.5, "no stop at the new notch: {speed} then {after}");
}

#[test]
fn keys_move_by_lines_and_pages_and_glide_for_150_ms() {
    let (mut v, t) = fresh();
    v.scroll_lines([0.0, 1.0]); // Arrow Down: three lines
    let t = run(&mut v, t, 0.16);
    assert!((v.offset[1] - 57.0).abs() < 0.01, "{}", v.offset[1]);
    v.page(1.0); // Page Down, Space: the window less two lines
    let t = run(&mut v, t, 0.1);
    assert!(v.offset[1] < 57.0 + 612.0, "still on the way at 100 ms");
    run(&mut v, t, 0.06);
    assert!((v.offset[1] - (57.0 + 650.0 - 38.0)).abs() < 0.01, "{}", v.offset[1]);
}

#[test]
fn touchpad_scrolling_follows_the_fingers_at_once_then_coasts() {
    let (mut v, mut t) = fresh();
    for _ in 0..10 {
        t += 1.0 / 60.0;
        v.scroll_points([0.0, 20.0], t);
        v.step(t, CONTENT, VP);
    }
    assert!((v.offset[1] - 200.0).abs() < 0.01, "no smoothing, no lag: {}", v.offset[1]);
    let t = run(&mut v, t, 0.3);
    let coasted = v.offset[1];
    assert!(coasted > 260.0, "flings on after the fingers lift: {coasted}");
    run(&mut v, t, 4.0);
    assert!(!v.moving(), "and stops");
    // 1200 px/s slowing with Firefox's friction (0.002 per ms) goes about 600 px.
    assert!(v.offset[1] > 600.0 && v.offset[1] < 900.0, "{}", v.offset[1]);
}

#[test]
fn never_scrolls_past_the_ends() {
    let (mut v, t) = fresh();
    v.scroll_lines_at([0.0, -3.0], t);
    let t = run(&mut v, t, 0.3);
    assert_eq!(v.offset[1], 0.0);
    v.to_end();
    run(&mut v, t, 0.3);
    assert_eq!(v.offset[1], CONTENT[1] - VP[1]);
}

#[test]
fn zoom_steps_through_firefox_s_levels_at_once() {
    assert_eq!(ZOOM_STEPS.first(), Some(&0.2));
    assert_eq!(ZOOM_STEPS.last(), Some(&5.0));
    let (mut v, t) = fresh();
    v.zoom_step(1, [500.0, 0.0]);
    assert_eq!(v.zoom, 1.1, "at once, no glide");
    v.zoom_step(1, [500.0, 0.0]);
    assert_eq!(v.zoom, 1.2);
    v.zoom_step(-3, [500.0, 0.0]);
    assert_eq!(v.zoom, 0.9);
    v.zoom_step(-100, [500.0, 0.0]);
    assert_eq!(v.zoom, 0.2);
    v.zoom_step(100, [500.0, 0.0]);
    assert_eq!(v.zoom, 5.0);
    run(&mut v, t, 0.2);
    assert_eq!(v.zoom, 5.0);
    // Between two levels (a pinch left it there): the next one up or down.
    v.set_zoom(1.15);
    v.zoom_step(1, [0.0; 2]);
    assert_eq!(v.zoom, 1.2);
    v.set_zoom(1.15);
    v.zoom_step(-1, [0.0; 2]);
    assert_eq!(v.zoom, 1.1);
    v.zoom_reset([0.0; 2]);
    assert_eq!(v.zoom, 1.0);
}

#[test]
fn a_zoom_step_keeps_the_anchor_point_in_place() {
    let (mut v, t) = fresh();
    v.set_offset([0.0, 1000.0]);
    let t = run(&mut v, t, 0.05);
    let anchor = [500.0, 0.0];
    let content_y = (v.offset[1] + anchor[1]) / v.zoom;
    v.zoom_step(1, anchor);
    run(&mut v, t, 0.05);
    assert!(((v.offset[1] + anchor[1]) / v.zoom - content_y).abs() < 0.5, "the top line stays at the top");
}

#[test]
fn a_pinch_zooms_about_the_fingers_at_once() {
    let (mut v, t) = fresh();
    v.set_offset([0.0, 1000.0]);
    let t = run(&mut v, t, 0.05);
    let p = [300.0, 200.0];
    let c = [(v.offset[0] + p[0]) / v.zoom, (v.offset[1] + p[1]) / v.zoom];
    v.zoom_by(1.3, p);
    assert!((v.zoom - 1.3).abs() < 1e-5, "no smoothing");
    run(&mut v, t, 0.05);
    assert!(((v.offset[1] + p[1]) / v.zoom - c[1]).abs() < 0.5);
}

#[test]
fn a_shift_moves_the_view_with_the_content_even_mid_glide() {
    let (mut v, t) = fresh();
    v.scroll_lines_at([0.0, 2.0], t);
    let t = run(&mut v, t, 0.05);
    let before = v.offset[1];
    v.shift([0.0, 100.0]);
    assert_eq!(v.offset[1], before + 100.0);
    run(&mut v, t, 0.5);
    assert!((v.offset[1] - 328.0).abs() < 0.01, "the glide ends 100 further: {}", v.offset[1]);
}

fn on_screen(v: &View, c: [f32; 2]) -> [f32; 2] {
    [c[0] * v.zoom - v.offset[0], c[1] * v.zoom - v.offset[1]]
}

#[test]
fn a_page_narrower_than_the_window_opens_centred() {
    let mut v = View::new();
    v.reset();
    v.step(0.0, [600.0, 3000.0], [1000.0, 700.0]);
    assert_eq!(v.offset[0], -200.0);
    assert_eq!(on_screen(&v, [300.0, 0.0])[0], 500.0);
}

#[test]
fn a_narrow_page_stays_in_the_window_when_zooming_out() {
    let mut v = View::new();
    v.reset();
    v.step(0.0, [600.0, 3000.0], [1000.0, 700.0]);
    v.zoom_step(-2, [900.0, 0.0]);
    v.step(0.1, [600.0, 3000.0], [1000.0, 700.0]);
    let w = 600.0 * v.zoom;
    assert!(-v.offset[0] >= 0.0 && -v.offset[0] + w <= 1000.0 + 0.01, "{:?}", v.offset);
}

#[test]
fn a_pinch_stops_a_glide() {
    let (mut v, t) = fresh();
    v.scroll_lines_at([0.0, 3.0], t);
    let t = run(&mut v, t, 0.05);
    v.hold();
    let held = v.offset[1];
    run(&mut v, t, 0.5);
    assert_eq!(v.offset[1], held);
}

#[test]
fn a_zoom_set_outright_stays_after_frames() {
    let (mut v, t) = fresh();
    v.set_zoom(1.25);
    run(&mut v, t, 1.0);
    assert_eq!(v.zoom, 1.25);
}

#[test]
fn fitting_a_page_zooms_at_once_and_glides_there() {
    let (mut v, t) = fresh();
    v.fly_to(0.5, [0.0, 2000.0]);
    assert_eq!(v.zoom, 0.5);
    assert_eq!(v.rest(), (0.5, [0.0, 2000.0]));
    run(&mut v, t, 0.3);
    assert_eq!(v.offset[1], 2000.0);
}

#[test]
fn scroll_speed_scales_every_step() {
    let (mut v, t) = fresh();
    v.speed = 2.0;
    v.scroll_lines_at([0.0, 1.0], t);
    run(&mut v, t, 0.3);
    assert_eq!(v.offset[1], 228.0);
}

#[test]
fn a_key_after_a_long_idle_still_glides() {
    // The app sleeps between frames; a key pressed seconds later must glide from that moment,
    // not finish at once because the view's last frame was long ago.
    let (mut v, _) = fresh();
    v.set_clock(5.0);
    v.page(1.0);
    v.step(5.016, CONTENT, VP);
    assert!(v.offset[1] > 0.0 && v.offset[1] < 200.0, "one frame in: {}", v.offset[1]);
    let t = run(&mut v, 5.016, 0.2);
    assert!(t > 5.1);
    assert!((v.offset[1] - (VP[1] - 38.0)).abs() < 0.01, "{}", v.offset[1]);
}
