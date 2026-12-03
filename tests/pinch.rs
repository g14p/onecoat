//! Touchpad pinch: Wayland (pointer-gestures) and X11 (XInput 2.4) report the scale since the
//! fingers went down; the view wants the change since the last frame.

use onecoat_viewer::pinch::{Pinch, PinchEvent};

#[test]
fn cumulative_scales_become_steps_that_multiply_back_up() {
    let mut p = Pinch::default();
    assert_eq!(p.feed(PinchEvent::Begin), None);
    let mut total = 1.0f32;
    for s in [1.1, 1.25, 1.5, 1.4, 2.0] {
        total *= p.feed(PinchEvent::Scale(s)).unwrap();
    }
    assert!((total - 2.0).abs() < 1e-5, "the steps add up to the gesture: {total}");
    assert_eq!(p.feed(PinchEvent::End), None);
    // A new gesture starts again from 1.
    p.feed(PinchEvent::Begin);
    let f = p.feed(PinchEvent::Scale(0.5)).unwrap();
    assert!((f - 0.5).abs() < 1e-6, "{f}");
}

#[test]
fn nonsense_from_the_compositor_does_not_zoom() {
    let mut p = Pinch::default();
    assert_eq!(p.feed(PinchEvent::Scale(1.3)), None, "an update without a begin is ignored");
    p.feed(PinchEvent::Begin);
    assert_eq!(p.feed(PinchEvent::Scale(f64::NAN)), None);
    assert_eq!(p.feed(PinchEvent::Scale(0.0)), None);
    assert_eq!(p.feed(PinchEvent::Scale(-2.0)), None);
    assert_eq!(p.feed(PinchEvent::Scale(1.0)), None, "no change, no zoom");
    let f = p.feed(PinchEvent::Scale(100.0)).unwrap();
    assert!(f <= 2.0, "one jump is capped: {f}");
}
