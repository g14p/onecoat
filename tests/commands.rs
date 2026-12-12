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
