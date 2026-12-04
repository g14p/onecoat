// SPDX-License-Identifier: GPL-3.0-or-later
//! Dates and times as shown: in the computer's own time zone, the date written out in the
//! language of the settings ("Dienstag, 8. November 2022", "Tuesday, 8th November 2022"), the
//! time to the minute.

use chrono::{DateTime, Datelike, FixedOffset, Local, TimeZone, Timelike, Utc};

/// The language dates are written in (Settings → Language).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    German,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::German];

    /// Its name in settings.json.
    pub fn id(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::German => "de",
        }
    }

    pub fn from_id(s: &str) -> Option<Language> {
        Language::ALL.into_iter().find(|l| l.id() == s)
    }

    /// Its name in the settings window, in itself.
    pub fn label(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::German => "Deutsch",
        }
    }

    /// From a locale such as `de_DE.UTF-8`: German for any `de`, English otherwise.
    pub fn from_locale(locale: &str) -> Language {
        if locale.to_ascii_lowercase().starts_with("de") { Language::German } else { Language::English }
    }

    /// The system's, as the desktop sets it (LC_ALL, LC_TIME, LANG).
    pub fn system() -> Language {
        let var = ["LC_ALL", "LC_TIME", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()));
        Language::from_locale(var.as_deref().unwrap_or(""))
    }
}

const DAYS_DE: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS_DE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// 1st, 2nd, 3rd, 4th … 11th, 12th, 13th … 21st.
fn ordinal(n: u32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// "Dienstag, 8. November 2022   14:05" or "Tuesday, 8th November 2022   14:05".
fn format<Tz: TimeZone>(t: &DateTime<Tz>, lang: Language) -> String {
    let (wd, m, d, y) = (t.weekday().num_days_from_monday() as usize, t.month0() as usize, t.day(), t.year());
    let date = match lang {
        Language::German => format!("{}, {d}. {} {y}", DAYS_DE[wd], MONTHS_DE[m]),
        Language::English => format!("{}, {} {} {y}", DAYS_EN[wd], ordinal(d), MONTHS_EN[m]),
    };
    format!("{date}   {:02}:{:02}", t.hour(), t.minute())
}

/// A note's `created` (ISO 8601, usually UTC, maybe with milliseconds) as a heading date in the
/// time zone [tz].
pub fn heading_in<Tz: TimeZone>(created: &str, tz: &Tz, lang: Language) -> Option<String> {
    let t: DateTime<FixedOffset> = DateTime::parse_from_rfc3339(created.trim()).ok().or_else(|| {
        // Without a zone: taken as UTC, as xnotes writes Instants.
        chrono::NaiveDateTime::parse_from_str(created.trim(), "%Y-%m-%dT%H:%M:%S%.f").ok().map(|n| Utc.from_utc_datetime(&n).fixed_offset())
    })?;
    Some(format(&t.with_timezone(tz), lang))
}

/// [heading_in] the computer's time zone.
pub fn heading(created: &str, lang: Language) -> Option<String> {
    heading_in(created, &Local, lang)
}

/// A file time as a heading date (for notes without `created`).
pub fn heading_of(t: std::time::SystemTime, lang: Language) -> String {
    format(&DateTime::<Local>::from(t), lang)
}

/// The time now, for "updated 14:03:12".
pub fn clock() -> String {
    Local::now().format("%H:%M:%S").to_string()
}
