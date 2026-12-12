//! The command line (INTENTIONS 111): how it closes.
use eframe::egui::{Key, Modifiers as M};
use onecoat_viewer::commands::closes_palette;
use onecoat_viewer::settings::Binding;

#[test]
fn escape_and_the_palette_shortcut_close_the_command_line() {
    // Owner: "':' opens the command line but it doesnt close when pressing escape yet. please
    // implement that escape closes the command line as well as ctrl P".
    let ctrl_p = Binding::parse("Ctrl+P").unwrap();
    assert!(closes_palette(Key::Escape, M::NONE, &ctrl_p));
    assert!(closes_palette(Key::P, M::COMMAND, &ctrl_p));
    assert!(!closes_palette(Key::P, M::NONE, &ctrl_p), "a p is typed");
    assert!(!closes_palette(Key::Q, M::NONE, &ctrl_p));
    // A changed palette shortcut closes it instead.
    let f9 = Binding::parse("F9").unwrap();
    assert!(closes_palette(Key::F9, M::NONE, &f9));
    assert!(!closes_palette(Key::P, M::COMMAND, &f9));
    assert!(closes_palette(Key::Escape, M::NONE, &f9));
}

#[test]
fn w_saves_and_q_bang_discards() {
    // Owner: "when pressing :w it should give a small green message dont worry saving is done
    // automatically when the smart sync is turned on. However if it is turned of :w saves the
    // note and :q! discards changes".
    use onecoat_viewer::commands::{matching, parse, Command};
    assert_eq!(parse(":w"), Some(Command::Write));
    assert_eq!(parse(":write"), Some(Command::Write));
    assert_eq!(parse(":q!"), Some(Command::ForceClose));
    assert_eq!(parse(":quit!"), Some(Command::ForceClose));
    assert_eq!(parse(":q"), Some(Command::Close), ":q stays as it was");
    assert_eq!(parse(":wq"), Some(Command::WriteClose));
    assert_eq!(parse(":x"), Some(Command::WriteClose));
    assert_eq!(parse(":qa!"), Some(Command::QuitAll));
    assert!(matching(":w").contains(&Command::Write));
    assert!(matching(":q!").contains(&Command::ForceClose));
    assert!(!matching(":q").contains(&Command::Write));
    assert!(matching("save").contains(&Command::Write), "found by name too");
    assert!(matching("discard").contains(&Command::ForceClose));
    // What :w does: with smart sync only the green message.
    use onecoat_viewer::commands::{write_effect, WriteEffect};
    assert_eq!(write_effect(true), WriteEffect::AlreadySaving);
    assert_eq!(write_effect(false), WriteEffect::Save);
    assert!(Command::Write.label(false).contains("Save"));
}
