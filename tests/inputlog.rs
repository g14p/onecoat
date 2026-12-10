//! The input log of debug mode: what the touchpad, wheel and pointer sent, for bug reports.

use onecoat_viewer::inputlog::InputLog;

#[test]
fn records_only_while_on_with_times_from_the_start() {
    let mut l = InputLog::new(100);
    l.push(1.0, "ignored: not recording".into());
    assert_eq!(l.len(), 0);
    l.set_recording(true, 10.0);
    l.push(10.25, "wheel Point dx=0 dy=-3".into());
    l.push(10.5, "pinch begin".into());
    l.set_recording(false, 11.0);
    l.push(11.5, "ignored again".into());
    assert_eq!(l.len(), 2);
    let text = l.text("header line");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "header line");
    assert!(lines[1].starts_with("   0.250 ") && lines[1].ends_with("wheel Point dx=0 dy=-3"), "{text}");
    assert!(lines[2].starts_with("   0.500 ") && lines[2].ends_with("pinch begin"));
}

#[test]
fn keeps_the_newest_lines_when_full() {
    let mut l = InputLog::new(3);
    l.set_recording(true, 0.0);
    for i in 0..5 {
        l.push(i as f64, format!("event {i}"));
    }
    assert_eq!(l.len(), 3);
    let t = l.text("");
    assert!(!t.contains("event 1") && t.contains("event 2") && t.contains("event 4"));
    assert!(t.contains("2 older lines dropped"));
    l.clear();
    assert_eq!(l.len(), 0);
    assert!(l.recording(), "clearing keeps recording");
}

#[test]
fn clicks_and_touches_have_lines() {
    use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};
    use onecoat_viewer::inputlog::describe;
    let press = Event::PointerButton { pos: Pos2::new(10.0, 20.5), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::SHIFT };
    assert_eq!(describe(&press).as_deref(), Some("button Primary down at 10.0,20.5 mods=S"));
    let up = Event::PointerButton { pos: Pos2::new(10.0, 20.5), button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE };
    assert_eq!(describe(&up).as_deref(), Some("button Secondary up at 10.0,20.5 mods=-"));
    let touch = Event::Touch { device_id: TouchDeviceId(1), id: TouchId(7), phase: TouchPhase::Start, pos: Pos2::new(1.0, 2.0), force: Some(0.5) };
    assert_eq!(describe(&touch).as_deref(), Some("touch 7 Start at 1.0,2.0 force=0.50"));
    assert_eq!(describe(&Event::PointerGone).as_deref(), Some("pointer gone"));
    assert_eq!(describe(&Event::PointerMoved(Pos2::ZERO)), None, "moves have their own lines");
    let _ = egui::Event::Copy;
}
