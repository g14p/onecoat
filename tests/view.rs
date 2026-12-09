//! Scrolling and zooming like the xnotes app: smooth wheel steps, touchpad and drag flings that
//! glide to a stop, zoom that keeps the point under the pointer in place, never past the ends.

use onecoat_viewer::view::View;

const CONTENT: [f32; 2] = [1000.0, 10_000.0];
const VIEWPORT: [f32; 2] = [800.0, 600.0];

/// Run the view for [secs] at 60 frames a second, from time [t]; returns the new time.
fn run(v: &mut View, t: f64, secs: f64) -> f64 {
    let mut now = t;
    let end = t + secs;
    while now < end {
        now += 1.0 / 60.0;
        v.step(now, CONTENT, VIEWPORT);
    }
    now
}

#[test]
fn a_wheel_notch_glides_instead_of_jumping() {
    let mut v = View::new();
    v.step(0.0, CONTENT, VIEWPORT);
    v.scroll_lines([0.0, 1.0]); // one notch down
    v.step(1.0 / 60.0, CONTENT, VIEWPORT);
    let first = v.offset[1];
    assert!(first > 0.0 && first < v.line_step() * 0.7, "moves part of the way in the first frame: {first}");
    run(&mut v, 1.0 / 60.0, 0.5);
    assert!((v.offset[1] - v.line_step()).abs() < 1.0, "and arrives: {}", v.offset[1]);
    assert!(v.line_step() >= 100.0, "a notch scrolls a useful distance");
    // Notches add up while gliding.
    v.scroll_lines([0.0, 3.0]);
    run(&mut v, 1.0, 0.6);
    assert!((v.offset[1] - 4.0 * v.line_step()).abs() < 1.0);
}

#[test]
fn a_flung_drag_keeps_gliding_and_slows_to_a_stop() {
    let mut v = View::new();
    v.set_offset([0.0, 3000.0]);
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    // Drag upward (content moves up = scroll down) at 1200 points a second for a tenth of a second.
    for _ in 0..6 {
        t += 1.0 / 60.0;
        v.drag([0.0, -20.0], t);
        v.step(t, CONTENT, VIEWPORT);
    }
    let at_release = v.offset[1];
    assert!((at_release - 3120.0).abs() < 1.0, "the page follows the drag exactly: {at_release}");
    v.release(t);
    let t2 = run(&mut v, t, 0.2);
    let after_short = v.offset[1];
    assert!(after_short > at_release + 100.0, "keeps moving after release: {after_short}");
    run(&mut v, t2, 4.0);
    let rest = v.offset[1];
    assert!(rest > after_short && rest < at_release + 1500.0, "glides a bounded distance: {rest}");
    let before = v.offset[1];
    run(&mut v, t2 + 4.0, 0.5);
    assert_eq!(v.offset[1], before, "and stops");
    assert!(!v.moving());
}

#[test]
fn touchpad_scrolling_follows_then_coasts_after_the_fingers_lift() {
    let mut v = View::new();
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    for _ in 0..10 {
        t += 1.0 / 60.0;
        v.scroll_points([0.0, 15.0], t); // fingers moving: 900 points a second
        v.step(t, CONTENT, VIEWPORT);
    }
    // Followed through a light low-pass filter (src/smooth.rs): a frame or two behind, never ahead.
    assert!(v.offset[1] <= 150.0 && v.offset[1] > 150.0 - 2.5 * 15.0, "follows the fingers closely: {}", v.offset[1]);
    assert_eq!(v.goal()[1], 150.0, "and is heading exactly where they went");
    // No more events: the fingers lifted. The page coasts on.
    run(&mut v, t, 0.3);
    assert!(v.offset[1] > 250.0, "coasts after the last event: {}", v.offset[1]);
}

#[test]
fn never_scrolls_past_the_ends() {
    let mut v = View::new();
    v.step(0.0, CONTENT, VIEWPORT);
    v.scroll_lines([0.0, -10.0]);
    run(&mut v, 0.0, 1.0);
    assert_eq!(v.offset[1], 0.0);
    v.scroll_lines([0.0, 1000.0]);
    run(&mut v, 1.0, 2.0);
    assert_eq!(v.offset[1], CONTENT[1] - VIEWPORT[1]);
    // A fling into the end stops there, without bouncing back.
    v.set_offset([0.0, CONTENT[1] - VIEWPORT[1] - 50.0]);
    v.drag([0.0, -40.0], 3.0);
    v.drag([0.0, -40.0], 3.02);
    v.release(3.02);
    run(&mut v, 3.02, 2.0);
    assert_eq!(v.offset[1], CONTENT[1] - VIEWPORT[1]);
    assert!(!v.moving());
    // Sideways: only as far as the content reaches past the window.
    v.drag([-300.0, 0.0], 5.0);
    run(&mut v, 5.0, 0.2);
    assert_eq!(v.offset[0], 200.0, "content 1000 wide in a 800 window can move at most 200");
    // Content narrower than the window does not scroll sideways at all.
    let mut narrow = View::new();
    narrow.drag([-300.0, 0.0], 0.0);
    narrow.step(0.1, [500.0, 10_000.0], VIEWPORT);
    assert_eq!(narrow.offset[0], 0.0);
}

#[test]
fn zoom_keeps_the_point_under_the_pointer_in_place() {
    let mut v = View::new();
    v.set_offset([100.0, 2000.0]);
    let pointer = [300.0, 200.0];
    // The content point under the pointer, in 100 % units.
    let before = [(v.offset[0] + pointer[0]) / v.zoom, (v.offset[1] + pointer[1]) / v.zoom];
    v.zoom_at(1.5, pointer);
    let after = [(v.offset[0] + pointer[0]) / v.zoom, (v.offset[1] + pointer[1]) / v.zoom];
    assert!((v.zoom - 1.5).abs() < 1e-6);
    assert!((before[0] - after[0]).abs() < 1e-3 && (before[1] - after[1]).abs() < 1e-3, "{before:?} vs {after:?}");
    v.zoom_at(100.0, pointer);
    assert_eq!(v.zoom, 4.0, "zoom stops at 400 %");
    v.zoom_at(0.0001, pointer);
    assert_eq!(v.zoom, 0.2, "and at 20 %");
}

#[test]
fn page_keys_move_by_most_of_a_screen() {
    let mut v = View::new();
    v.step(0.0, CONTENT, VIEWPORT);
    v.page(1.0);
    run(&mut v, 0.0, 0.6);
    assert!((v.offset[1] - 0.9 * VIEWPORT[1]).abs() < 1.0, "{}", v.offset[1]);
    v.to_end();
    run(&mut v, 1.0, 0.6);
    assert_eq!(v.offset[1], CONTENT[1] - VIEWPORT[1]);
    v.to_start();
    run(&mut v, 2.0, 0.6);
    assert_eq!(v.offset[1], 0.0);
}

#[test]
fn quick_wheel_notches_accelerate() {
    // Ten notches in quick succession go further than ten slow ones.
    let mut quick = View::new();
    let mut t = 0.0;
    quick.step(t, CONTENT, VIEWPORT);
    for _ in 0..10 {
        t += 0.03;
        quick.scroll_lines_at([0.0, 1.0], t);
        quick.step(t, CONTENT, VIEWPORT);
    }
    run(&mut quick, t, 1.0);
    let mut slow = View::new();
    let mut t = 0.0;
    slow.step(t, CONTENT, VIEWPORT);
    for _ in 0..10 {
        t += 0.5;
        slow.scroll_lines_at([0.0, 1.0], t);
        t = run(&mut slow, t, 0.45);
    }
    assert!((slow.offset[1] - 10.0 * slow.line_step()).abs() < 2.0, "slow notches: exactly one step each: {}", slow.offset[1]);
    assert!(quick.offset[1] > slow.offset[1] * 1.5, "quick {} vs slow {}", quick.offset[1], slow.offset[1]);
    assert!(quick.offset[1] < slow.offset[1] * 3.5, "but not wildly: {}", quick.offset[1]);
}

#[test]
fn a_fling_glides_like_on_the_phone() {
    // A 1000 points/s flick travels about half a second's worth before stopping.
    let mut v = View::new();
    v.set_offset([0.0, 2000.0]);
    let mut t = 0.0;
    v.step(t, CONTENT, VIEWPORT);
    for _ in 0..6 {
        t += 1.0 / 60.0;
        v.drag([0.0, -1000.0 / 60.0], t);
        v.step(t, CONTENT, VIEWPORT);
    }
    let start = v.offset[1];
    v.release(t);
    run(&mut v, t, 5.0);
    let glide = v.offset[1] - start;
    assert!(glide > 400.0 && glide < 700.0, "glide {glide}");
}

#[test]
fn a_shift_moves_the_view_with_the_content_even_mid_glide() {
    let mut v = View::new();
    v.set_offset([0.0, 500.0]);
    v.step(0.0, [4000.0, 9000.0], [800.0, 600.0]);
    v.scroll_lines([0.0, 3.0]); // gliding down
    v.step(0.016, [4000.0, 9000.0], [800.0, 600.0]);
    let (before, goal) = (v.offset, v.goal());
    v.shift([300.0, 200.0]); // the page grew left and up: everything on it moved right and down
    assert_eq!(v.offset, [before[0] + 300.0, before[1] + 200.0]);
    assert_eq!(v.goal(), [goal[0] + 300.0, goal[1] + 200.0]);
    let t = run(&mut v, 0.016, 2.0);
    assert!(t > 0.0);
    assert!((v.offset[1] - (goal[1] + 200.0)).abs() < 1.0, "the glide ends where it was going, shifted: {:?}", v.offset);
}

/// Where content point [c] (points at zoom 1, from the content's left/top) is on screen.
fn on_screen(v: &View, c: [f32; 2]) -> [f32; 2] {
    [c[0] * v.zoom - v.offset[0], c[1] * v.zoom - v.offset[1]]
}

#[test]
fn a_page_narrower_than_the_window_opens_centred() {
    let mut v = View::new();
    v.reset();
    v.step(0.0, [600.0, 5000.0], [1000.0, 700.0]);
    assert_eq!(v.offset[0], -200.0, "centred: drawn 200 points in from the left");
    assert_eq!(v.offset[1], 0.0);
}

#[test]
fn a_pinch_on_a_narrow_page_keeps_the_point_under_the_fingers() {
    // The 0.9.1 log: a page narrower than the window, pinched far right of its middle.
    let (content, viewport) = ([800.0, 6000.0], [1300.0, 900.0]);
    let mut v = View::new();
    v.reset();
    v.step(0.0, content, viewport);
    let fingers = [900.0, 500.0]; // on the page (it spans 250..1050)
    let under = [(fingers[0] + v.offset[0]) / v.zoom, (fingers[1] + v.offset[1]) / v.zoom];
    let mut t = 0.0;
    let mut size = content;
    for f in [1.1, 1.05, 1.05, 1.04, 1.04, 0.9, 0.9, 0.95] {
        v.zoom_by(f, fingers);
        let z0 = v.zoom;
        t += 1.0 / 60.0;
        v.step(t, size, viewport);
        size = [size[0] * v.zoom / z0, size[1] * v.zoom / z0];
        let p = on_screen(&v, under);
        assert!((p[0] - fingers[0]).abs() < 0.5 && (p[1] - fingers[1]).abs() < 0.5, "zoom {}: the point is at {p:?}", v.zoom);
    }
}

#[test]
fn a_narrow_page_stays_in_the_window_when_zooming_out() {
    let (content, viewport) = ([1200.0, 6000.0], [1000.0, 700.0]);
    let mut v = View::new();
    v.reset();
    v.step(0.0, content, viewport);
    v.zoom_at(0.5, [10.0, 10.0]); // far left: the page would slide out to the right
    v.step(0.1, [600.0, 3000.0], viewport);
    assert!(v.offset[0] <= 0.0 && v.offset[0] >= 600.0 - 1000.0, "{:?}", v.offset);
}

#[test]
fn a_pinch_stops_a_glide() {
    let mut v = View::new();
    v.set_offset([0.0, 500.0]);
    let mut t = 0.0;
    for _ in 0..5 {
        t += 1.0 / 60.0;
        v.scroll_points([0.0, 30.0], t);
        v.step(t, CONTENT, VIEWPORT);
    }
    t += 0.1;
    v.step(t, CONTENT, VIEWPORT); // fingers lifted: it coasts
    assert!(v.moving());
    v.hold(); // a pinch begins
    let y = v.offset[1];
    run(&mut v, t, 1.0);
    assert!((v.offset[1] - y).abs() < 1.0, "it stopped where it was: {} → {}", y, v.offset[1]);
}

/// A new canvas opens zoomed in (INTENTIONS 92): a zoom set outright stays put, it does not glide back.
#[test]
fn a_zoom_set_outright_stays_after_frames() {
    let mut v = View::new();
    v.set_zoom(1.25);
    v.reset();
    let mut t = 0.0;
    for _ in 0..120 {
        t += 1.0 / 60.0;
        v.step(t, [800.0, 600.0], [1000.0, 800.0]);
    }
    assert!((v.zoom - 1.25).abs() < 1e-4, "zoom {}", v.zoom);
    assert!((v.zoom_target() - 1.25).abs() < 1e-4);
}
