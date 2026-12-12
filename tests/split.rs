// The note pane with two notes side by side, and the command line's commands (INTENTIONS 111).
use onecoat_viewer::commands::{close_effect, matching, parse, CloseEffect, Command};
use onecoat_viewer::panes::{Pane, Step};
use onecoat_viewer::split::{Side, Split};

#[test]
fn a_note_opened_in_parallel_goes_left_and_has_the_keys() {
    let s = Split::new();
    assert_eq!(s.active(), Side::Left);
    assert_eq!(s.other(), Side::Right);
}

#[test]
fn ctrl_w_h_and_l_move_between_the_two_notes_and_stop_at_the_ends() {
    let mut s = Split::new();
    assert!(!s.step(Step::Left), "the left note has nothing further left");
    assert_eq!(s.active(), Side::Left);
    assert!(s.step(Step::Right));
    assert_eq!(s.active(), Side::Right);
    assert!(!s.step(Step::Right));
    assert!(s.step(Step::Left));
    assert_eq!(s.active(), Side::Left);
}

#[test]
fn colon_commands_are_read_as_in_vim() {
    assert_eq!(parse(":q"), Some(Command::Close));
    assert_eq!(parse(":quit"), Some(Command::Close));
    assert_eq!(parse(":close"), Some(Command::Close));
    assert_eq!(parse(" :q "), Some(Command::Close));
    assert_eq!(parse(":q!"), Some(Command::ForceClose), "since INTENTIONS 139: discard and close");
    assert_eq!(parse(":qa"), Some(Command::QuitAll));
    assert_eq!(parse(":qall"), Some(Command::QuitAll));
    assert_eq!(parse(":quitall"), Some(Command::QuitAll));
    assert_eq!(parse(":qa!"), Some(Command::QuitAll));
    assert_eq!(parse("q"), None, "without the colon it is a search");
    assert_eq!(parse(":zz"), None);
    assert_eq!(parse(":"), None);
}

#[test]
fn the_palette_offers_commands_by_colon_or_by_name() {
    assert_eq!(matching(":"), Command::ALL.to_vec());
    assert_eq!(matching(":q"), vec![Command::Close, Command::QuitAll, Command::ForceClose]);
    assert_eq!(matching(":qa"), vec![Command::QuitAll]);
    assert_eq!(matching(":zz"), vec![]);
    // Without vim: found by their names, in both languages.
    assert_eq!(matching("quit"), vec![Command::QuitAll]);
    assert_eq!(matching("close pane"), vec![Command::Close]);
    assert_eq!(matching("beenden"), vec![Command::QuitAll]);
    assert_eq!(matching("schließen"), vec![Command::Close, Command::ForceClose, Command::WriteClose]);
    assert_eq!(matching(""), vec![], "an empty palette shows the settings");
    assert_eq!(matching("pen"), vec![]);
}

#[test]
fn q_closes_the_pane_it_is_typed_in() {
    assert_eq!(close_effect(Pane::Content, true), CloseEffect::CloseSide);
    assert_eq!(close_effect(Pane::Content, false), CloseEffect::CloseNote);
    assert_eq!(close_effect(Pane::Notes, false), CloseEffect::HideLists);
    assert_eq!(close_effect(Pane::Folders, false), CloseEffect::HideLists);
}

#[test]
fn every_command_has_names_and_its_colon_form() {
    for c in Command::ALL {
        assert!(!c.label(false).is_empty() && !c.label(true).is_empty());
        assert_eq!(parse(&format!(":{}", c.ex())), Some(c));
    }
}

#[test]
fn moving_the_mouse_onto_the_other_note_gives_it_the_keys() {
    // Owner: "in split view alone moving the mouse should let initiate a focus switch".
    use onecoat_viewer::split::hover_switch;
    let (left, right) = ([0.0f32, 500.0], [504.0f32, 1000.0]);
    let s = Split::new(); // the left has the keys
    // The pointer moved over the right note, nothing held: the keys go there.
    assert_eq!(hover_switch(&s, Some(700.0), true, false, left, right), Some(Step::Right));
    // Over the note that has them, or not moved, or a button held (a stroke, a drag), or not
    // over a note (toolbar, the gap between): nothing.
    assert_eq!(hover_switch(&s, Some(200.0), true, false, left, right), None);
    assert_eq!(hover_switch(&s, Some(700.0), false, false, left, right), None);
    assert_eq!(hover_switch(&s, Some(700.0), true, true, left, right), None);
    assert_eq!(hover_switch(&s, Some(502.0), true, false, left, right), None);
    assert_eq!(hover_switch(&s, None, true, false, left, right), None);
    // And back.
    let mut s = Split::new();
    s.step(Step::Right);
    assert_eq!(hover_switch(&s, Some(100.0), true, false, left, right), Some(Step::Left));
}

#[test]
fn switch_swaps_the_two_notes_places_and_the_keys_stay_with_their_note() {
    // Owner: "switching windows in split mode should be doable by :switch windows in split mode
    // or pressing Ctrl+w s".
    use onecoat_viewer::split::{Side, Split};
    let mut s = Split::new();
    assert_eq!(s.active(), Side::Left);
    s.exchange();
    assert_eq!(s.active(), Side::Right, "the note with the keys is now on the right");
    s.exchange();
    assert_eq!(s.active(), Side::Left);
    assert_eq!(parse(":switch"), Some(Command::Switch));
    assert_eq!(parse(":swap"), Some(Command::Switch));
    assert!(matching(":sw").contains(&Command::Switch));
    assert!(matching("tauschen").contains(&Command::Switch));
    // Ctrl+W S, changeable like the others.
    use onecoat_viewer::settings::{Action, Settings};
    assert_eq!(Settings::default().binding(Action::PaneSwitch).label(), "Ctrl+W S");
    assert!(onecoat_viewer::panes::live_actions(onecoat_viewer::panes::Pane::Content, true, false).contains(&Action::PaneSwitch));
}
