//! Dates shown in the note heading: the computer's time zone, the date written out in the
//! language of the settings, then the time to the minute.

use chrono::FixedOffset;
use onecoat_viewer::when::{heading_in, Language};

const DE: Language = Language::German;
const EN: Language = Language::English;

#[test]
fn the_date_is_written_out_in_german() {
    let cet = FixedOffset::east_opt(3600).unwrap();
    assert_eq!(heading_in("2022-11-08T13:05:00Z", &cet, DE).as_deref(), Some("Dienstag, 8. November 2022   14:05"));
    assert_eq!(heading_in("2026-03-01T08:00:00Z", &cet, DE).as_deref(), Some("Sonntag, 1. März 2026   09:00"));
    assert_eq!(heading_in("2026-12-31T10:00:00Z", &cet, DE).as_deref(), Some("Donnerstag, 31. Dezember 2026   11:00"));
}

#[test]
fn the_date_is_written_out_in_english_with_ordinals() {
    let utc = FixedOffset::east_opt(0).unwrap();
    let day = |d: u32| heading_in(&format!("2026-01-{d:02}T12:00:00Z"), &utc, EN).unwrap();
    assert_eq!(heading_in("2022-11-08T13:05:00Z", &utc, EN).as_deref(), Some("Tuesday, 8th November 2022   13:05"));
    assert!(day(1).contains(" 1st January"));
    assert!(day(2).contains(" 2nd January"));
    assert!(day(3).contains(" 3rd January"));
    assert!(day(4).contains(" 4th January"));
    assert!(day(11).contains(" 11th January") && day(12).contains(" 12th January") && day(13).contains(" 13th January"));
    assert!(day(21).contains(" 21st January") && day(22).contains(" 22nd January") && day(23).contains(" 23rd January"));
    assert!(day(31).starts_with("Saturday, 31st January 2026"));
}

#[test]
fn the_created_time_is_shown_to_the_minute_in_local_time() {
    let cet = FixedOffset::east_opt(3600).unwrap();
    assert_eq!(heading_in("2026-11-16T09:30:59.123Z", &cet, EN).as_deref(), Some("Monday, 16th November 2026   10:30"), "no seconds or milliseconds");
    assert_eq!(heading_in("2026-11-16T23:45:00Z", &cet, EN).as_deref(), Some("Tuesday, 17th November 2026   00:45"), "across midnight");
    let ny = FixedOffset::west_opt(5 * 3600).unwrap();
    assert_eq!(heading_in("2026-11-16T09:30:00+01:00", &ny, EN).as_deref(), Some("Monday, 16th November 2026   03:30"), "a time with its own zone");
    assert_eq!(heading_in("2026-11-16T09:30:00.5", &cet, EN).as_deref(), Some("Monday, 16th November 2026   10:30"), "no zone: UTC");
    assert_eq!(heading_in("yesterday", &cet, EN), None);
}

#[test]
fn the_language_follows_the_system_until_chosen() {
    assert_eq!(Language::from_locale("de_DE.UTF-8"), German());
    assert_eq!(Language::from_locale("de_AT"), German());
    assert_eq!(Language::from_locale("en_GB.UTF-8"), Language::English);
    assert_eq!(Language::from_locale("C"), Language::English);
    assert_eq!(Language::from_locale(""), Language::English);
    for l in Language::ALL {
        assert_eq!(Language::from_id(l.id()), Some(l));
    }
    assert_eq!(Language::from_id("fr"), None);
}

#[allow(non_snake_case)]
fn German() -> Language {
    Language::German
}
