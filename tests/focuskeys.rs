//! Tab stays OneCoat's while nothing has the keyboard focus; Alt tapped alone is a tap.

use eframe::egui::{Event, Key, Modifiers, Pos2};
use onecoat_viewer::focuskeys::{is_other_input, take_tabs, AltTap};

fn key(k: Key, pressed: bool) -> Event {
    Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }
}

#[test]
fn tab_is_taken_from_egui_while_nothing_has_the_focus() {
    let mut events = vec![key(Key::A, true), key(Key::Tab, true), Event::PointerMoved(Pos2::ZERO), key(Key::Tab, false)];
    let tabs = take_tabs(&mut events, false);
    assert_eq!(tabs.len(), 2, "press and release");
    assert_eq!(events.len(), 2, "the rest stays, in order");
    assert!(matches!(events[0], Event::Key { key: Key::A, .. }));
}

#[test]
fn tab_moves_the_focus_as_usual_in_a_text_field() {
    let mut events = vec![key(Key::Tab, true)];
    assert!(take_tabs(&mut events, true).is_empty());
    assert_eq!(events.len(), 1);
}

#[test]
fn alt_tapped_alone_is_a_tap_and_alt_with_something_else_is_not() {
    let mut a = AltTap::default();
    assert!(!a.feed(true, false));
    assert!(!a.feed(true, false), "held");
    assert!(a.feed(false, false), "let go: a tap");
    assert!(!a.feed(false, false), "once");
    // Alt+Backspace (a word back) is not a tap.
    assert!(!a.feed(true, false));
    assert!(!a.feed(true, true));
    assert!(!a.feed(false, false));
    // Alt+click neither.
    assert!(!a.feed(true, true));
    assert!(!a.feed(false, false));
}

#[test]
fn a_moving_pointer_does_not_spoil_an_alt_tap() {
    assert!(!is_other_input(&Event::PointerMoved(Pos2::ZERO)));
    assert!(is_other_input(&key(Key::K, true)));
    assert!(is_other_input(&Event::Text("x".into())));
}

#[test]
fn alt_taps_are_read_from_the_modifier_events_even_within_one_frame() {
    let alt = |on: bool| Event::ModifiersChanged(Modifiers { alt: on, ..Modifiers::NONE });
    let mut a = AltTap::default();
    assert!(a.feed_events(&[alt(true), Event::PointerMoved(Pos2::ZERO), alt(false)]));
    assert!(!a.feed_events(&[alt(true), key(Key::Backspace, true), alt(false)]), "Alt+Backspace");
    assert!(!a.feed_events(&[alt(true)]));
    assert!(a.feed_events(&[alt(false)]), "across frames");
    let ctrl = Event::ModifiersChanged(Modifiers { ctrl: true, ..Modifiers::NONE });
    assert!(!a.feed_events(&[ctrl]), "Ctrl alone is no Alt tap");
}

#[test]
fn the_alt_key_event_itself_does_not_spoil_the_tap() {
    let alt = |on: bool| Event::ModifiersChanged(Modifiers { alt: on, ..Modifiers::NONE });
    let mut a = AltTap::default();
    assert!(a.feed_events(&[key(Key::AltLeft, true), alt(true), key(Key::AltLeft, false), alt(false)]));
    assert!(!is_other_input(&key(Key::ShiftLeft, true)));
}

mod flow_keys {
    use eframe::egui::{Key, Modifiers as M};
    use onecoat_viewer::flowtype::Key as K;
    use onecoat_viewer::focuskeys::flow_key;

    #[test]
    fn ctrl_backspace_deletes_a_word_back() {
        assert_eq!(flow_key(Key::Backspace, M::COMMAND), Some(K::WordBackspace));
        assert_eq!(flow_key(Key::Backspace, M::ALT), Some(K::WordBackspace));
        assert_eq!(flow_key(Key::Backspace, M::NONE), Some(K::Backspace));
    }

    #[test]
    fn ctrl_u_deletes_to_the_line_start_and_ctrl_k_to_its_end() {
        assert_eq!(flow_key(Key::U, M::COMMAND), Some(K::LineBackspace));
        assert_eq!(flow_key(Key::K, M::COMMAND), Some(K::LineDelete));
        assert_eq!(flow_key(Key::U, M::COMMAND | M::SHIFT), None, "Ctrl+Shift+U underlines");
        assert_eq!(flow_key(Key::U, M::NONE), None, "a plain u is typed");
    }

    #[test]
    fn moving_and_the_rest() {
        assert_eq!(flow_key(Key::ArrowLeft, M::COMMAND), Some(K::WordLeft));
        assert_eq!(flow_key(Key::Delete, M::COMMAND), Some(K::WordDelete));
        assert_eq!(flow_key(Key::Home, M::COMMAND), Some(K::Top));
        assert_eq!(flow_key(Key::Tab, M::SHIFT), Some(K::Outdent));
        assert_eq!(flow_key(Key::Enter, M::NONE), Some(K::Enter));
        assert_eq!(flow_key(Key::A, M::NONE), None);
    }
}

#[test]
fn the_texts_indent_and_line_delete_keys_can_be_changed() {
    use eframe::egui::{Key, Modifiers as M};
    use onecoat_viewer::flowtype::Key as K;
    use onecoat_viewer::focuskeys::flow_key_in;
    use onecoat_viewer::settings::{Action, Binding, Settings};
    let mut s = Settings::default();
    assert_eq!(flow_key_in(Key::Tab, M::NONE, &s), Some(K::Indent));
    assert_eq!(flow_key_in(Key::Tab, M::SHIFT, &s), Some(K::Outdent));
    assert_eq!(flow_key_in(Key::U, M::COMMAND, &s), Some(K::LineBackspace));
    assert_eq!(flow_key_in(Key::K, M::COMMAND, &s), Some(K::LineDelete));
    s.set_binding(Action::DeleteToLineEnd, Binding::parse("Ctrl+Alt+K").unwrap());
    s.set_binding(Action::Indent, Binding::parse("Ctrl+M").unwrap());
    assert_eq!(flow_key_in(Key::K, M::COMMAND, &s), None, "the old key is free");
    assert_eq!(flow_key_in(Key::K, M::COMMAND | M::ALT, &s), Some(K::LineDelete));
    assert_eq!(flow_key_in(Key::M, M::COMMAND, &s), Some(K::Indent));
    assert_eq!(flow_key_in(Key::Tab, M::NONE, &s), None);
    assert_eq!(flow_key_in(Key::Enter, M::NONE, &s), Some(K::Enter), "the rest as before");
}
