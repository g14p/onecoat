//! Usage metrics (off by default): how often each OneCoat event was used, and when last, by
//! date only. Nothing typed, no keys, no positions, no names of notes.

use onecoat_viewer::metrics::{bars, day_string, known, label, parse_day, Metrics};
use onecoat_viewer::settings::Action;
use serde_json::json;

const D: i64 = 20_000; // a day (days since 1970): 2024-10-04

#[test]
fn days_are_written_as_iso_dates() {
    assert_eq!(day_string(0), "1970-01-01");
    assert_eq!(day_string(D), "2024-10-04");
    assert_eq!(parse_day("2024-10-04"), Some(D));
    assert_eq!(parse_day("03.12.2026"), None);
}

#[test]
fn uses_are_counted_with_how_and_when() {
    let mut m = Metrics::default();
    m.record("bold", true, D);
    m.record("bold", false, D + 2);
    m.record("new_note", false, D + 1);
    let b = m.get("bold").unwrap();
    assert_eq!((b.uses, b.by_shortcut, b.last), (2, 1, D + 2));
    assert_eq!(m.since, Some(D), "counting since the first use");
    let v = m.to_json();
    assert_eq!(v["counting since"], json!("2024-10-04"));
    assert_eq!(v["events"]["bold"], json!({"usages since start": 2, "by shortcut": 1, "last usage": "2024-10-06"}));
    assert_eq!(Metrics::from_json(&v), m, "read back as written");
}

#[test]
fn the_file_holds_nothing_but_counts_and_dates() {
    let mut m = Metrics::default();
    m.record("rename_note", false, D);
    m.record("bold", true, D + 1);
    let v = m.to_json();
    let top: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(top, ["counting since", "events"]);
    for (_, e) in v["events"].as_object().unwrap() {
        let mut keys: Vec<&String> = e.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["by shortcut", "last usage", "usages since start"]);
        let day = e["last usage"].as_str().unwrap();
        assert!(day.len() == 10 && parse_day(day).is_some(), "a date, no time of day: {day}");
    }
}

#[test]
fn broken_entries_are_left_out() {
    let m = Metrics::from_json(&json!({"counting since": "x", "events": {"bold": "x", "pen": {"usages since start": 3, "last usage": "2024-10-04"}}}));
    assert!(m.get("bold").is_none());
    assert_eq!(m.get("pen").unwrap().uses, 3);
    assert_eq!(m.get("pen").unwrap().by_shortcut, 0);
}

#[test]
fn every_shortcut_is_a_known_event_with_names() {
    let ids: Vec<String> = known().into_iter().map(|k| k.0).collect();
    for a in Action::ALL {
        assert!(ids.iter().any(|i| i == a.id()), "{a:?}");
    }
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "no event twice");
    assert_eq!(label("bold", true), "Fett");
    assert_eq!(label("print_shortcuts", false), "Print shortcuts");
    assert_eq!(label("something_new", false), "something_new", "unknown ids show as they are");
}

#[test]
fn events_used_as_often_share_a_bar_most_used_first() {
    let mut m = Metrics::default();
    for _ in 0..5 {
        m.record("bold", true, D);
    }
    for id in ["pen", "italic"] {
        m.record(id, true, D);
        m.record(id, true, D);
    }
    m.record("help", false, D);
    let b = bars(&m, false);
    let counts: Vec<u32> = b.iter().map(|b| b.uses).collect();
    assert_eq!(counts, [5, 2, 1]);
    assert_eq!(b[1].events, ["italic", "pen"]);
    assert!(b.iter().all(|b| !b.unused));
    let with = bars(&m, true);
    let last = with.last().unwrap();
    assert!(last.unused && last.uses == 0, "the never-used ones last, marked");
    assert!(last.events.iter().any(|e| e == "eraser") && !last.events.iter().any(|e| e == "bold"));
}

#[test]
fn the_chart_filter_finds_the_bar_of_an_event_by_its_name_or_id() {
    let mut m = Metrics::default();
    m.record("bold", true, 1);
    m.record("bold", false, 2);
    m.record("fullscreen", false, 2);
    let b = bars(&m, false);
    assert!(b[0].holds("BOLD", false) && !b[1].holds("bold", false));
    assert!(b[1].holds("fullscreen", true), "by id");
    assert!(!b[0].holds("  ", false), "nothing typed: no bar highlighted");
}

/// Every event the app counts by name is one the chart knows (no typos, nothing unnamed).
#[test]
fn every_event_the_app_counts_is_a_known_one() {
    let known: Vec<String> = onecoat_viewer::metrics::known().into_iter().map(|k| k.0).collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = 0;
    for f in ["app.rs", "app/customize.rs", "app/settingsui.rs", "app/metricsui.rs", "app/splitui.rs"] {
        let src = std::fs::read_to_string(dir.join(f)).unwrap();
        for part in src.split("self.count(\"").skip(1) {
            let id = &part[..part.find('"').unwrap()];
            assert!(known.iter().any(|k| k == id), "{f}: {id} is not in metrics::known()");
            found += 1;
        }
    }
    assert!(found > 40, "the buttons and menus count their events ({found})");
}
