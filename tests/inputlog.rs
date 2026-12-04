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
