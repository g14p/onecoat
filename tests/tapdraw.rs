//! Drawing after a tap (INTENTIONS 102): tap, then move on the touchpad without pressing.
use onecoat_viewer::tapdraw::{Step, TapDraw, ARM_MS, PAUSE_MS};

#[test]
fn moving_soon_after_a_tap_starts_a_stroke_at_the_tap() {
    let mut t = TapDraw::default();
    assert_eq!(t.tap(0.0, [10.0, 20.0]), Step::None);
    assert_eq!(t.moved(100.0, [12.0, 21.0]), Step::Start([10.0, 20.0]));
    assert!(t.drawing());
    assert_eq!(t.moved(110.0, [14.0, 22.0]), Step::Follow);
}

#[test]
fn a_tap_with_no_move_after_it_leaves_a_dot() {
    let mut t = TapDraw::default();
    t.tap(0.0, [5.0, 5.0]);
    assert_eq!(t.tick(ARM_MS - 1.0), Step::None);
    assert_eq!(t.tick(ARM_MS + 1.0), Step::Dot([5.0, 5.0]));
    assert_eq!(t.moved(ARM_MS + 50.0, [6.0, 6.0]), Step::None, "moving later only moves the pointer");
}

#[test]
fn a_pause_ends_the_stroke() {
    let mut t = TapDraw::default();
    t.tap(0.0, [0.0, 0.0]);
    t.moved(50.0, [1.0, 0.0]);
    assert_eq!(t.tick(50.0 + PAUSE_MS - 1.0), Step::None);
    assert_eq!(t.tick(50.0 + PAUSE_MS + 1.0), Step::End);
    assert!(!t.drawing());
    assert_eq!(t.moved(50.0 + PAUSE_MS + 10.0, [2.0, 0.0]), Step::None);
}

#[test]
fn a_tap_while_drawing_ends_the_stroke_and_arms_the_next() {
    let mut t = TapDraw::default();
    t.tap(0.0, [0.0, 0.0]);
    t.moved(50.0, [1.0, 0.0]);
    assert_eq!(t.tap(100.0, [1.0, 0.0]), Step::End);
    assert_eq!(t.moved(150.0, [2.0, 0.0]), Step::Start([1.0, 0.0]));
}

#[test]
fn a_second_tap_before_moving_leaves_the_first_dot() {
    let mut t = TapDraw::default();
    t.tap(0.0, [0.0, 0.0]);
    assert_eq!(t.tap(100.0, [3.0, 3.0]), Step::Dot([0.0, 0.0]));
    assert_eq!(t.moved(150.0, [4.0, 3.0]), Step::Start([3.0, 3.0]));
}

#[test]
fn a_button_press_takes_over() {
    let mut t = TapDraw::default();
    t.tap(0.0, [0.0, 0.0]);
    assert_eq!(t.press(), Step::None, "a press right after a tap is the system's own tap-and-drag");
    assert_eq!(t.moved(50.0, [1.0, 0.0]), Step::None);
    t.tap(100.0, [0.0, 0.0]);
    t.moved(150.0, [1.0, 0.0]);
    assert_eq!(t.press(), Step::End);
}

#[test]
fn the_deadline_is_when_tick_has_something_to_do() {
    let mut t = TapDraw::default();
    assert_eq!(t.deadline(), None);
    t.tap(0.0, [0.0, 0.0]);
    assert_eq!(t.deadline(), Some(ARM_MS));
    t.moved(40.0, [1.0, 0.0]);
    assert_eq!(t.deadline(), Some(40.0 + PAUSE_MS));
}

#[test]
fn cancel_ends_a_stroke_and_forgets_a_tap() {
    let mut t = TapDraw::default();
    t.tap(0.0, [0.0, 0.0]);
    assert_eq!(t.cancel(), Step::None);
    assert_eq!(t.moved(10.0, [1.0, 0.0]), Step::None);
    t.tap(20.0, [0.0, 0.0]);
    t.moved(30.0, [1.0, 0.0]);
    assert_eq!(t.cancel(), Step::End);
}

#[test]
fn both_delays_can_be_set() {
    // Owner: "make both tap-draw delays adjustable in settings".
    let mut t = TapDraw::with_times(1000.0, 800.0);
    t.tap(0.0, [1.0, 1.0]);
    assert_eq!(t.moved(900.0, [2.0, 2.0]), Step::Start([1.0, 1.0]), "a slow start still draws");
    assert_eq!(t.deadline(), Some(900.0 + 800.0));
    assert_eq!(t.tick(900.0 + 700.0), Step::None, "a longer rest keeps the stroke");
    assert_eq!(t.tick(900.0 + 801.0), Step::End);
    let mut short = TapDraw::with_times(200.0, 100.0);
    short.tap(0.0, [1.0, 1.0]);
    assert_eq!(short.moved(300.0, [2.0, 2.0]), Step::Dot([1.0, 1.0]), "too late: only the dot");
    // Changing the times keeps what is under way.
    let mut c = TapDraw::default();
    c.tap(0.0, [1.0, 1.0]);
    c.set_times(2000.0, 300.0);
    assert_eq!(c.moved(1500.0, [2.0, 2.0]), Step::Start([1.0, 1.0]));
    assert_eq!(TapDraw::default().times(), (ARM_MS, PAUSE_MS));
}
