// SPDX-License-Identifier: GPL-3.0-or-later
//! Dates and times as shown: in the computer's own time zone, to the minute.

use chrono::{DateTime, FixedOffset, Local, TimeZone, Utc};

/// A note's `created` (ISO 8601, usually UTC, maybe with milliseconds) as "2026-11-16 10:30" in
/// the time zone [tz].
pub fn heading_in<Tz: TimeZone>(created: &str, tz: &Tz) -> Option<String>
where
    Tz::Offset: std::fmt::Display,
{
    let t: DateTime<FixedOffset> = DateTime::parse_from_rfc3339(created.trim()).ok().or_else(|| {
        // Without a zone: taken as UTC, as xnotes writes Instants.
        chrono::NaiveDateTime::parse_from_str(created.trim(), "%Y-%m-%dT%H:%M:%S%.f").ok().map(|n| Utc.from_utc_datetime(&n).fixed_offset())
    })?;
    Some(t.with_timezone(tz).format("%Y-%m-%d %H:%M").to_string())
}

/// [heading_in] the computer's time zone.
pub fn heading(created: &str) -> Option<String> {
    heading_in(created, &Local)
}

/// A file time as a heading date (for notes without `created`).
pub fn heading_of(t: std::time::SystemTime) -> String {
    DateTime::<Local>::from(t).format("%Y-%m-%d %H:%M").to_string()
}

/// The time now, for "updated 14:03:12".
pub fn clock() -> String {
    Local::now().format("%H:%M:%S").to_string()
}
