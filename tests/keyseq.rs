//! Shortcuts of one to three presses ("Ctrl+W H", "C I W"): owner, "make all shortcuts of
//! onecoat variable in the settings".
use eframe::egui::{Event, Key, Modifiers as M};
use onecoat_viewer::keyseq::{take, Fed, Sequencer};
use onecoat_viewer::settings::{Action, Binding};

fn b(s: &str) -> Binding {
    Binding::parse(s).unwrap()
}

#[test]
fn a_sequence_fires_on_its_last_press() {
    let c = [(Action::PaneLeft, b("Ctrl+W H")), (Action::PaneRight, b("Ctrl+W L"))];
    let mut q = Sequencer::default();
    assert_eq!(q.feed(Key::W, M::COMMAND, &c), Fed::Wait);
    assert!(q.pending());
    assert_eq!(q.feed(Key::L, M::NONE, &c), Fed::Fire(Action::PaneRight));
    assert!(!q.pending());
    // Shift or Ctrl on the way does not break it.
    q.feed(Key::W, M::COMMAND, &c);
    assert_eq!(q.feed(Key::ShiftLeft, M::SHIFT, &c), Fed::Pass);
    assert!(q.pending());
}

#[test]
fn a_wrong_key_after_ctrl_w_is_swallowed_and_after_a_letter_starts_over() {
    let c = [(Action::PaneLeft, b("Ctrl+W H")), (Action::ListRenameVim, b("C I W")), (Action::ListDown, b("J"))];
    let mut q = Sequencer::default();
    q.feed(Key::W, M::COMMAND, &c);
    assert_eq!(q.feed(Key::J, M::NONE, &c), Fed::Swallowed, "as vim: Ctrl+W then a stray key does nothing");
    assert_eq!(q.feed(Key::C, M::NONE, &c), Fed::Wait);
    assert_eq!(q.feed(Key::I, M::NONE, &c), Fed::Wait);
    assert_eq!(q.feed(Key::W, M::NONE, &c), Fed::Fire(Action::ListRenameVim));
    q.feed(Key::C, M::NONE, &c);
    assert_eq!(q.feed(Key::J, M::NONE, &c), Fed::Fire(Action::ListDown), "c then j: j counts on its own");
    assert_eq!(q.feed(Key::X, M::NONE, &c), Fed::Pass);
}

#[test]
fn single_presses_fire_at_once() {
    let c = [(Action::ListDown, b("J")), (Action::ListSelectDown, b("Shift+J"))];
    let mut q = Sequencer::default();
    assert_eq!(q.feed(Key::J, M::NONE, &c), Fed::Fire(Action::ListDown));
    assert_eq!(q.feed(Key::J, M::SHIFT, &c), Fed::Fire(Action::ListSelectDown));
}

#[test]
fn take_removes_the_press_of_a_one_press_shortcut() {
    let press = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let mut ev = vec![press(Key::Q, M::COMMAND), press(Key::A, M::NONE)];
    assert!(!take(&mut ev, &b("Ctrl+O")));
    assert!(take(&mut ev, &b("Ctrl+Q")));
    assert_eq!(ev.len(), 1);
    assert!(!take(&mut ev, &b("Ctrl+W H")), "a sequence is never one press");
}

#[test]
fn a_new_shortcut_is_recorded_press_by_press_and_ends_after_a_pause() {
    use onecoat_viewer::keyseq::{Recorder, Recorded, RECORD_PAUSE_MS};
    let mut r = Recorder::default();
    assert_eq!(r.feed(Key::W, M::COMMAND, 0.0), Recorded::Going);
    assert_eq!(r.feed(Key::ShiftLeft, M::SHIFT, 100.0), Recorded::Going, "a modifier on the way is not a press");
    assert_eq!(r.feed(Key::H, M::NONE, 200.0), Recorded::Going);
    assert_eq!(r.tick(200.0 + RECORD_PAUSE_MS - 1.0), Recorded::Going);
    assert_eq!(r.tick(200.0 + RECORD_PAUSE_MS + 1.0), Recorded::Done(b("Ctrl+W H")));
    // A third press ends it at once.
    let mut r = Recorder::default();
    r.feed(Key::C, M::NONE, 0.0);
    r.feed(Key::I, M::NONE, 10.0);
    assert_eq!(r.feed(Key::W, M::NONE, 20.0), Recorded::Done(b("C I W")));
    // Escape first keeps the old shortcut; nothing pressed, nothing ends.
    let mut r = Recorder::default();
    assert_eq!(r.tick(5000.0), Recorded::Going);
    assert_eq!(r.feed(Key::Escape, M::NONE, 0.0), Recorded::Cancelled);
    // A single key, then the pause: a one-press shortcut.
    let mut r = Recorder::default();
    r.feed(Key::F4, M::NONE, 0.0);
    assert_eq!(r.tick(RECORD_PAUSE_MS + 1.0), Recorded::Done(b("F4")));
    assert_eq!(r.so_far(), "", "starts over after");
}

#[test]
fn desk_shortcuts_take_a_digit_after_their_presses() {
    let c = vec![
        (Action::PaneRight, Binding::parse("Ctrl+W L").unwrap()),
        (Action::DeskSave, Binding::parse("Ctrl+W A").unwrap()),
        (Action::DeskLoad, Binding::parse("Ctrl+W").unwrap()),
    ];
    let mut q = Sequencer::default();
    assert_eq!(q.feed(Key::W, M::COMMAND, &c), Fed::Wait);
    assert_eq!(q.feed(Key::A, M::NONE, &c), Fed::Wait);
    assert_eq!(q.feed(Key::Num4, M::NONE, &c), Fed::Desk(Action::DeskSave, 4));
    assert_eq!(q.feed(Key::W, M::COMMAND, &c), Fed::Wait);
    assert_eq!(q.feed(Key::Num5, M::NONE, &c), Fed::Desk(Action::DeskLoad, 5));
    assert_eq!(q.feed(Key::W, M::COMMAND, &c), Fed::Wait);
    assert_eq!(q.feed(Key::L, M::NONE, &c), Fed::Fire(Action::PaneRight), "Ctrl+W L still moves right");
    assert_eq!(q.feed(Key::W, M::COMMAND, &c), Fed::Wait);
    assert_eq!(q.feed(Key::A, M::NONE, &c), Fed::Wait);
    assert_eq!(q.feed(Key::J, M::NONE, &c), Fed::Swallowed, "no digit: nothing happens");
}
