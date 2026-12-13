//! Ctrl+W h / Ctrl+W l move between the three panes (folders, notes, page), as vim moves
//! between windows (INTENTIONS 85).
use eframe::egui::{Key, Modifiers};
use onecoat_viewer::panes::{Pane, Step};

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

use onecoat_viewer::keyseq::{Fed, Sequencer};
use onecoat_viewer::panes::{list_cmd, live_actions, ListCmd};
use onecoat_viewer::settings::{Action, Settings};

/// The keys fed one by one in [pane] with the default shortcuts: what each asked for.
fn feed(pane: Pane, vim: bool, keys: &[(Key, Modifiers)]) -> Vec<Fed> {
    let mut s = Settings::default();
    s.vim_paging = vim;
    let live = s.live(&live_actions(pane, true, false));
    let mut q = Sequencer::default();
    keys.iter().map(|(k, m)| q.feed(*k, *m, &live)).collect()
}

fn cmds(pane: Pane, vim: bool, keys: &[(Key, Modifiers)]) -> Vec<Option<ListCmd>> {
    feed(pane, vim, keys).into_iter().map(|f| if let Fed::Fire(a) = f { list_cmd(a) } else { None }).collect()
}

#[test]
fn ctrl_w_then_h_or_l_is_a_step() {
    let got = feed(Pane::Content, true, &[(Key::W, CTRL), (Key::H, NONE), (Key::W, CTRL), (Key::L, NONE)]);
    assert_eq!(got, [Fed::Wait, Fed::Fire(Action::PaneLeft), Fed::Wait, Fed::Fire(Action::PaneRight)]);
    // Ctrl held on: Ctrl+W Ctrl+H, as vim takes it too.
    assert_eq!(feed(Pane::Content, true, &[(Key::W, CTRL), (Key::H, CTRL)])[1], Fed::Fire(Action::PaneLeft));
    // Without vim keys Ctrl+W only leads to the desks (INTENTIONS 147), H is no step there.
    assert_eq!(feed(Pane::Content, false, &[(Key::W, CTRL), (Key::H, NONE)]), [Fed::Wait, Fed::Swallowed]);
    assert_eq!(feed(Pane::Content, false, &[(Key::W, CTRL), (Key::Num3, NONE)]), [Fed::Wait, Fed::Desk(Action::DeskLoad, 3)]);
}

#[test]
fn another_key_after_ctrl_w_ends_the_chord_and_is_eaten() {
    let got = feed(Pane::Content, true, &[(Key::W, CTRL), (Key::J, NONE), (Key::H, NONE), (Key::W, NONE)]);
    assert_eq!(got, [Fed::Wait, Fed::Swallowed, Fed::Pass, Fed::Pass], "as vim does; then h alone and w alone are the page's");
    // Escape gives up.
    assert_eq!(feed(Pane::Content, true, &[(Key::W, CTRL), (Key::Escape, NONE)])[1], Fed::Swallowed);
    // Shift on the way does not end it.
    assert_eq!(feed(Pane::Content, true, &[(Key::W, CTRL), (Key::ShiftLeft, Modifiers::SHIFT), (Key::H, NONE)])[2], Fed::Fire(Action::PaneLeft));
}

#[test]
fn in_the_lists_j_k_browse_and_h_l_dedent_and_indent_with_vim_keys() {
    let got = cmds(Pane::Notes, true, &[(Key::J, NONE), (Key::K, NONE), (Key::H, NONE), (Key::L, NONE)]);
    assert_eq!(got, [Some(ListCmd::Down), Some(ListCmd::Up), Some(ListCmd::Out), Some(ListCmd::In)]);
    // Without vim keys the letters are not the list's.
    assert_eq!(feed(Pane::Notes, false, &[(Key::J, NONE), (Key::H, NONE)]), [Fed::Pass, Fed::Pass]);
    // Ctrl with them is something else.
    assert_eq!(feed(Pane::Notes, true, &[(Key::J, CTRL)]), [Fed::Pass]);
}

#[test]
fn ciw_renames_with_vim_keys_and_f2_always() {
    assert_eq!(feed(Pane::Notes, true, &[(Key::C, NONE), (Key::I, NONE), (Key::W, NONE)]), [Fed::Wait, Fed::Wait, Fed::Fire(Action::ListRenameVim)]);
    assert_eq!(cmds(Pane::Notes, false, &[(Key::F2, NONE)]), [Some(ListCmd::Rename)]);
    assert_eq!(cmds(Pane::Folders, true, &[(Key::F2, NONE)]), [Some(ListCmd::Rename)]);
    // c then something else: no rename, and that key counts on its own.
    assert_eq!(cmds(Pane::Notes, true, &[(Key::C, NONE), (Key::J, NONE), (Key::I, NONE)]), [None, Some(ListCmd::Down), None]);
    // Without vim keys c i w are nobody's here.
    assert_eq!(feed(Pane::Notes, false, &[(Key::C, NONE)]), [Fed::Pass]);
}

/// A in the notes list asks for a new note of the default kind (INTENTIONS 93), with and without
/// vim's keys; Shift+A and Ctrl+A do not ("%" is typed text, see [onecoat_viewer::panes::is_new_note_text]).
#[test]
fn a_or_percent_asks_for_a_new_note() {
    for vim in [true, false] {
        assert_eq!(cmds(Pane::Notes, vim, &[(Key::A, NONE)]), [Some(ListCmd::New)], "vim {vim}");
        assert_eq!(cmds(Pane::Notes, vim, &[(Key::A, Modifiers::SHIFT)]), [None]);
        assert_ne!(cmds(Pane::Notes, vim, &[(Key::A, CTRL)]), [Some(ListCmd::New)], "Ctrl+A picks every note");
        assert_eq!(cmds(Pane::Folders, vim, &[(Key::A, NONE)]), [None], "not from the folders");
    }
    assert!(onecoat_viewer::panes::is_new_note_text("%"));
    assert!(!onecoat_viewer::panes::is_new_note_text("a"), "the key A is enough, its letter is not a second note");
}

#[test]
fn v_in_a_list_opens_the_note_beside_only_with_vim_keys() {
    assert_eq!(cmds(Pane::Notes, true, &[(Key::V, NONE)]), [Some(ListCmd::Split)]);
    assert_eq!(feed(Pane::Notes, false, &[(Key::V, NONE)]), [Fed::Pass]);
    assert_eq!(feed(Pane::Notes, true, &[(Key::V, CTRL)]), [Fed::Pass], "Ctrl+V pastes");
}

#[test]
fn ctrl_b_then_a_adds_a_page_marker() {
    // Owner: "a keyboard shortcut to make a new bookmark at the current page in navigation mode
    // as well as in split view; set Ctrl + B A for Bookmarks Add".
    for vim in [true, false] {
        assert_eq!(feed(Pane::Content, vim, &[(Key::B, CTRL), (Key::A, NONE)]), [Fed::Wait, Fed::Fire(Action::BookmarkAdd)]);
        // Ctrl still held on A counts too.
        assert_eq!(feed(Pane::Content, vim, &[(Key::B, CTRL), (Key::A, CTRL)])[1], Fed::Fire(Action::BookmarkAdd));
        // Another key after Ctrl+B ends it and adds nothing.
        assert_eq!(feed(Pane::Content, vim, &[(Key::B, CTRL), (Key::J, NONE), (Key::A, NONE)]), [Fed::Wait, Fed::Swallowed, Fed::Pass]);
        // Ctrl+Shift+B stays the sidebar's.
        assert_eq!(feed(Pane::Content, vim, &[(Key::B, Modifiers { shift: true, ..CTRL })]), [Fed::Pass]);
    }
    // In the text Ctrl+B stays bold: the page has no Ctrl+B A while the text owns the keys.
    assert!(!live_actions(Pane::Content, true, true).contains(&Action::BookmarkAdd));
    assert!(!live_actions(Pane::Content, false, false).contains(&Action::BookmarkAdd), "no note, no marker");
}
