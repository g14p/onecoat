//! Marking notes for the split view with s in the notes pane (INTENTIONS 118).
use onecoat_viewer::panes::ListCmd;
use onecoat_viewer::split::Side;
use onecoat_viewer::splitmarks::SplitMarks;
use std::path::PathBuf;

fn p(s: &str) -> PathBuf {
    PathBuf::from(format!("/v/{s}.xnote"))
}

#[test]
fn the_first_s_marks_right_the_second_on_the_same_note_unmarks() {
    let mut m = SplitMarks::default();
    m.toggle(p("a"));
    assert_eq!(m.side_of(&p("a")), Some(Side::Right));
    m.toggle(p("a"));
    assert_eq!(m.side_of(&p("a")), None);
    assert!(m.is_empty());
}

#[test]
fn a_second_note_is_marked_left_and_v_opens_the_pair() {
    let mut m = SplitMarks::default();
    m.toggle(p("raytracing"));
    // From another folder: the marks are by path, not by list.
    m.toggle(p("other/texturen"));
    assert_eq!(m.side_of(&p("other/texturen")), Some(Side::Left));
    assert_eq!(m.pair(Some(&p("x"))), Some((p("other/texturen"), p("raytracing"))), "(left, right)");
}

#[test]
fn v_with_one_mark_puts_the_cursor_note_on_the_other_side() {
    let mut m = SplitMarks::default();
    assert_eq!(m.pair(Some(&p("a"))), None, "no marks: v opens beside as before");
    m.toggle(p("a"));
    assert_eq!(m.pair(Some(&p("b"))), Some((p("b"), p("a"))));
    assert_eq!(m.pair(Some(&p("a"))), None, "the marked note itself: nothing beside it");
}

#[test]
fn only_two_notes_are_marked_a_third_takes_the_left() {
    let mut m = SplitMarks::default();
    m.toggle(p("a"));
    m.toggle(p("b"));
    m.toggle(p("c"));
    assert_eq!(m.side_of(&p("b")), None);
    assert_eq!(m.side_of(&p("c")), Some(Side::Left));
    assert_eq!(m.pair(None), Some((p("c"), p("a"))));
}

#[test]
fn unmarking_the_right_leaves_the_left_marked() {
    let mut m = SplitMarks::default();
    m.toggle(p("a"));
    m.toggle(p("b"));
    m.toggle(p("a"));
    assert_eq!(m.side_of(&p("b")), Some(Side::Left));
    // The next one fills the free right side.
    m.toggle(p("c"));
    assert_eq!(m.pair(None), Some((p("b"), p("c"))));
}

#[test]
fn ms_s_and_shift_j_k_are_list_keys_with_vim() {
    use eframe::egui::{Key, Modifiers as M};
    use onecoat_viewer::keyseq::{Fed, Sequencer};
    use onecoat_viewer::panes::{list_cmd, live_actions, Pane};
    use onecoat_viewer::settings::Settings;
    let run = |vim: bool, keys: &[(Key, M)]| {
        let mut s = Settings::default();
        s.vim_paging = vim;
        let live = s.live(&live_actions(Pane::Notes, true, false));
        let mut q = Sequencer::default();
        keys.iter().map(|(k, m)| match q.feed(*k, *m, &live) { Fed::Fire(a) => list_cmd(a), _ => None }).collect::<Vec<_>>()
    };
    let got = run(true, &[(Key::M, M::NONE), (Key::S, M::NONE), (Key::S, M::NONE), (Key::V, M::NONE), (Key::J, M::SHIFT), (Key::K, M::SHIFT)]);
    assert_eq!(got, [None, Some(ListCmd::MarkSelect), Some(ListCmd::MarkSplit), Some(ListCmd::Split), Some(ListCmd::SelectDown), Some(ListCmd::SelectUp)], "v opens the split");
    assert_eq!(run(false, &[(Key::M, M::NONE), (Key::S, M::NONE)]), [None, None], "without vim keys m and s are nothing");
}
