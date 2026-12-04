//! Dates shown in the note heading: the computer's time zone, to the minute.

use chrono::FixedOffset;
use onecoat_viewer::when::heading_in;

#[test]
fn the_created_time_is_shown_to_the_minute_in_local_time() {
    let cet = FixedOffset::east_opt(3600).unwrap();
    assert_eq!(heading_in("2026-11-16T09:30:00Z", &cet).as_deref(), Some("2026-11-16 10:30"));
    assert_eq!(heading_in("2026-11-16T09:30:59.123Z", &cet).as_deref(), Some("2026-11-16 10:30"), "no seconds or milliseconds");
    assert_eq!(heading_in("2026-11-16T23:45:00Z", &cet).as_deref(), Some("2026-11-17 00:45"), "across midnight");
    let ny = FixedOffset::west_opt(5 * 3600).unwrap();
    assert_eq!(heading_in("2026-11-16T09:30:00+01:00", &ny).as_deref(), Some("2026-11-16 03:30"), "a time with its own zone");
    assert_eq!(heading_in("2026-11-16T09:30:00.5", &cet).as_deref(), Some("2026-11-16 10:30"), "no zone: UTC");
    assert_eq!(heading_in("yesterday", &cet), None);
}
