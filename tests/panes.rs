//! Ctrl+W h / Ctrl+W l move between the three panes (folders, notes, page), as vim moves
//! between windows (INTENTIONS 85).
use eframe::egui::{Key, Modifiers};
use onecoat_viewer::panes::{Chord, Pane, Step};

const CTRL: Modifiers = Modifiers::COMMAND;
const NONE: Modifiers = Modifiers::NONE;

#[test]
fn h_and_l_step_between_the_three_panes_and_stop_at_the_ends() {
    assert_eq!(Pane::Content.step(Step::Left), Pane::Notes);
    assert_eq!(Pane::Notes.step(Step::Left), Pane::Folders);
    assert_eq!(Pane::Folders.step(Step::Left), Pane::Folders, "no wrapping, as in vim");
    assert_eq!(Pane::Folders.step(Step::Right), Pane::Notes);
    assert_eq!(Pane::Notes.step(Step::Right), Pane::Content);
    assert_eq!(Pane::Content.step(Step::Right), Pane::Content);
}

#[test]
fn ctrl_w_then_h_or_l_is_a_step() {
    let mut c = Chord::default();
    assert_eq!(c.feed(Key::W, CTRL), (true, None), "Ctrl+W waits for the next key");
    assert!(c.armed());
    assert_eq!(c.feed(Key::H, NONE), (true, Some(Step::Left)));
    assert!(!c.armed());
    c.feed(Key::W, CTRL);
    assert_eq!(c.feed(Key::L, NONE), (true, Some(Step::Right)));
    // Ctrl held on: Ctrl+W Ctrl+H, as vim takes it too.
    c.feed(Key::W, CTRL);
    assert_eq!(c.feed(Key::H, CTRL), (true, Some(Step::Left)));
}

#[test]
fn another_key_after_ctrl_w_ends_the_chord_and_is_its_own() {
    let mut c = Chord::default();
    c.feed(Key::W, CTRL);
    assert_eq!(c.feed(Key::J, NONE), (true, None), "eaten, as vim does with an unknown window command");
    assert!(!c.armed());
    assert_eq!(c.feed(Key::H, NONE), (false, None), "h alone is the page's again");
    assert_eq!(c.feed(Key::W, NONE), (false, None), "w without Ctrl is no chord");
}

#[test]
fn modifier_keys_on_the_way_do_not_end_the_chord() {
    let mut c = Chord::default();
    c.feed(Key::W, CTRL);
    // Some systems report no key for Ctrl itself; Escape gives up.
    assert_eq!(c.feed(Key::Escape, NONE), (true, None));
    assert!(!c.armed());
}

use onecoat_viewer::panes::{ListCmd, ListKeys};

fn run(vim: bool, keys: &[(Key, Modifiers)]) -> Vec<(bool, Option<ListCmd>)> {
    let mut l = ListKeys::default();
    keys.iter().map(|(k, m)| l.feed(*k, *m, vim)).collect()
}

#[test]
fn in_the_lists_j_k_browse_and_h_l_dedent_and_indent_with_vim_keys() {
    let got = run(true, &[(Key::J, NONE), (Key::K, NONE), (Key::H, NONE), (Key::L, NONE)]);
    assert_eq!(got, [(true, Some(ListCmd::Down)), (true, Some(ListCmd::Up)), (true, Some(ListCmd::Out)), (true, Some(ListCmd::In))]);
    // Without vim keys the letters are not the list's.
    assert_eq!(run(false, &[(Key::J, NONE), (Key::H, NONE)]), [(false, None), (false, None)]);
    // Ctrl or Alt with them is something else (Ctrl+W h is the window chord, not this).
    assert_eq!(run(true, &[(Key::J, CTRL)]), [(false, None)]);
}

#[test]
fn ciw_renames_with_vim_keys_and_f2_always() {
    let got = run(true, &[(Key::C, NONE), (Key::I, NONE), (Key::W, NONE)]);
    assert_eq!(got, [(true, None), (true, None), (true, Some(ListCmd::Rename))]);
    assert_eq!(run(false, &[(Key::F2, NONE)]), [(true, Some(ListCmd::Rename))]);
    assert_eq!(run(true, &[(Key::F2, NONE)]), [(true, Some(ListCmd::Rename))]);
    // c then something else: no rename, and that key counts on its own.
    let got = run(true, &[(Key::C, NONE), (Key::J, NONE), (Key::I, NONE), (Key::W, NONE)]);
    assert_eq!(got, [(true, None), (true, Some(ListCmd::Down)), (false, None), (false, None)]);
    // Without vim keys c i w are nobody's here.
    assert_eq!(run(false, &[(Key::C, NONE)]), [(false, None)]);
}

#[test]
fn the_arrows_browse_with_or_without_vim_keys() {
    for vim in [false, true] {
        assert_eq!(run(vim, &[(Key::ArrowDown, NONE), (Key::ArrowUp, NONE)]), [(true, Some(ListCmd::Down)), (true, Some(ListCmd::Up))]);
    }
}

/// A or % in a list asks for a new note of the default kind (INTENTIONS 93), with and without
/// vim's keys; Shift+A and Ctrl+A do not.
#[test]
fn a_or_percent_asks_for_a_new_note() {
    for vim in [true, false] {
        let mut l = ListKeys::default();
        assert_eq!(l.feed(Key::A, NONE, vim), (true, Some(ListCmd::New)), "vim {vim}");
        assert_eq!(l.feed_text("%"), Some(ListCmd::New));
        assert_eq!(l.feed_text("a"), None, "the key A is enough, its letter is not a second note");
        assert_eq!(l.feed(Key::A, Modifiers::SHIFT, vim).1, None);
        assert_eq!(l.feed(Key::A, CTRL, vim).1, None);
    }
}

#[test]
fn v_in_a_list_opens_the_note_beside_only_with_vim_keys() {
    let mut k = ListKeys::default();
    assert_eq!(k.feed(Key::V, Modifiers::NONE, true), (true, Some(ListCmd::Split)));
    assert_eq!(k.feed(Key::V, Modifiers::NONE, false), (false, None));
    assert_eq!(k.feed(Key::V, Modifiers::CTRL, true), (false, None), "Ctrl+V pastes");
}

#[test]
fn ctrl_b_then_a_adds_a_page_marker() {
    // Owner: "a keyboard shortcut to make a new bookmark at the current page in navigation mode
    // as well as in split view; set Ctrl + B A for Bookmarks Add".
    use onecoat_viewer::panes::BookmarkChord;
    let mut c = BookmarkChord::default();
    assert_eq!(c.feed(Key::B, CTRL), (true, false), "Ctrl+B waits");
    assert!(c.armed());
    assert_eq!(c.feed(Key::A, NONE), (true, true), "then A adds");
    assert!(!c.armed());
    // Ctrl still held on A counts too.
    c.feed(Key::B, CTRL);
    assert_eq!(c.feed(Key::A, CTRL), (true, true));
    // Another key after Ctrl+B ends it and adds nothing.
    c.feed(Key::B, CTRL);
    assert_eq!(c.feed(Key::J, NONE), (true, false));
    assert_eq!(c.feed(Key::A, NONE), (false, false), "A alone is not the shortcut");
    // Ctrl+Shift+B stays the sidebar's.
    assert_eq!(c.feed(Key::B, Modifiers { shift: true, ..CTRL }), (false, false));
}
