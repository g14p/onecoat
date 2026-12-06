//! Settings (Ctrl+,): shortcuts, sync mode, scrolling; kept as JSON, forgiving when edited by hand.

use eframe::egui::{Key, Modifiers};
use onecoat_viewer::settings::{Action, Binding, Settings};
use serde_json::json;

#[test]
fn the_default_shortcuts_are_the_agreed_ones() {
    let s = Settings::default();
    let b = |a| s.binding(a).label();
    assert_eq!(b(Action::Hand), "V");
    assert_eq!(b(Action::Lasso), "S");
    assert_eq!(b(Action::Text), "T");
    assert_eq!(b(Action::InsertPicture), "I");
    assert_eq!(b(Action::InsertPage), "Shift+I");
    assert_eq!([b(Action::ScrollLeft), b(Action::ScrollDown), b(Action::ScrollUp), b(Action::ScrollRight)], ["H", "J", "K", "L"]);
    assert_eq!(b(Action::Search), "Ctrl+F");
    assert_eq!(b(Action::SearchSlash), "/");
    assert_eq!(b(Action::Settings), "Ctrl+,");
    assert_eq!(b(Action::Fullscreen), "F11");
    assert_eq!([b(Action::Pen), b(Action::Pencil), b(Action::Highlighter)], ["P", "Shift+P", "Shift+H"]);
    assert_eq!(b(Action::Eraser), "E");
    // No two actions share a key.
    let all: Vec<String> = Action::ALL.iter().map(|a| b(*a)).collect();
    let mut dedup = all.clone();
    dedup.sort();
    dedup.dedup();
    assert_eq!(all.len(), dedup.len());
}

#[test]
fn shortcuts_parse_and_print_back() {
    for s in ["V", "Shift+I", "Ctrl+F", "Ctrl+,", "/", "Ctrl+Shift+Z", "Alt+F4", "Ctrl++"] {
        let b = Binding::parse(s).unwrap_or_else(|| panic!("{s}"));
        assert_eq!(Binding::parse(&b.label()), Some(b), "{s} -> {}", b.label());
    }
    assert_eq!(Binding::parse("ctrl+shift+i"), Binding::parse("Ctrl+Shift+I"));
    assert_eq!(Binding::parse("Hyper+X"), None);
    assert_eq!(Binding::parse("Ctrl+NoSuchKey"), None);
    assert_eq!(Binding::parse(""), None);
}

#[test]
fn a_key_triggers_exactly_its_action() {
    let s = Settings::default();
    assert_eq!(s.action_for(Key::I, Modifiers::NONE), Some(Action::InsertPicture));
    assert_eq!(s.action_for(Key::I, Modifiers::SHIFT), Some(Action::InsertPage), "Shift+I is not I");
    assert_eq!(s.action_for(Key::S, Modifiers::NONE), Some(Action::Lasso));
    assert_eq!(s.action_for(Key::S, Modifiers::CTRL), Some(Action::Save), "Ctrl+S is not S");
    assert_eq!(s.action_for(Key::Comma, Modifiers::CTRL), Some(Action::Settings));
    assert_eq!(s.action_for(Key::Comma, Modifiers::COMMAND), Some(Action::Settings), "Cmd on a Mac");
    // "/" is Shift+7 on a German keyboard: Shift does not stop it.
    assert_eq!(s.action_for(Key::Slash, Modifiers::SHIFT), Some(Action::SearchSlash));
    assert_eq!(s.action_for(Key::Q, Modifiers::NONE), None);
}

#[test]
fn giving_a_taken_key_swaps_the_two() {
    let mut s = Settings::default();
    let lasso = s.binding(Action::Lasso);
    let hand = s.binding(Action::Hand);
    let other = s.set_binding(Action::Hand, lasso);
    assert_eq!(other, Some(Action::Lasso));
    assert_eq!(s.binding(Action::Hand), lasso);
    assert_eq!(s.binding(Action::Lasso), hand, "the lasso takes the hand's old key");
    s.reset_keys();
    assert_eq!(s, Settings::default());
}

#[test]
fn settings_survive_a_round_trip_and_bad_files() {
    let mut s = Settings::default();
    s.smart_sync = false;
    s.scroll_speed = 1.75;
    s.debug = true;
    s.scroll_smoothing_ms = 25.0;
    s.set_binding(Action::Hand, Binding::parse("Ctrl+Alt+H").unwrap());
    let dir = std::env::temp_dir().join(format!("ocv-settings-{}", std::process::id()));
    let f = dir.join("settings.json");
    s.save(&f).unwrap();
    assert_eq!(Settings::load(&f), s);
    // Broken or missing values fall back; known ones are kept; out of range is clamped.
    let v = json!({"smart_sync": "yes", "scroll_speed": 99, "shortcuts": {"hand": "Nonsense+Q", "lasso": "W", "nope": "X"}, "smoothing_stages": 0});
    let t = Settings::from_json(&v);
    assert!(t.smart_sync);
    assert_eq!(t.scroll_speed, 4.0);
    assert_eq!(t.binding(Action::Hand).label(), "V");
    assert_eq!(t.binding(Action::Lasso).label(), "W");
    assert_eq!(t.smoothing_stages, 1);
    std::fs::write(&f, b"{ not json").unwrap();
    assert_eq!(Settings::load(&f), Settings::default());
    assert_eq!(Settings::load(&dir.join("missing.json")), Settings::default());
}

#[test]
fn the_language_is_kept_and_a_broken_one_falls_back() {
    use onecoat_viewer::when::Language;
    let mut s = Settings::default();
    s.language = Language::German;
    let back = Settings::from_json(&s.to_json());
    assert_eq!(back.language, Language::German);
    s.language = Language::English;
    assert_eq!(Settings::from_json(&s.to_json()).language, Language::English);
    let t = Settings::from_json(&json!({"language": "klingon"}));
    assert_eq!(t.language, Settings::default().language, "unknown: the system's");
}

#[test]
fn gpu_strokes_are_off_until_switched_on_and_kept() {
    // The owner's card may not support it: off by default, and a settings file without it stays off.
    assert!(!Settings::default().gpu_strokes);
    assert!(!Settings::from_json(&json!({"version": 1})).gpu_strokes);
    let mut s = Settings::default();
    s.gpu_strokes = true;
    assert!(Settings::from_json(&s.to_json()).gpu_strokes);
    assert!(!Settings::from_json(&json!({"gpu_strokes": "yes"})).gpu_strokes);
}

#[test]
fn formatting_shortcuts_take_the_part_of_the_line_by_default_and_the_choice_is_kept() {
    assert!(Settings::default().format_whole_part);
    let mut s = Settings::default();
    s.format_whole_part = false;
    assert!(!Settings::from_json(&s.to_json()).format_whole_part);
    assert!(Settings::from_json(&json!({})).format_whole_part, "older settings files: on");
}

#[test]
fn f1_opens_the_help() {
    assert_eq!(Settings::default().binding(Action::Help), Binding { key: Key::F1, ctrl: false, shift: false, alt: false });
}
