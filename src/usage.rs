// SPDX-License-Identifier: GPL-3.0-or-later
//! Reminders of learnt shortcuts ("Ich führe Buch darüber, wie oft du welche Tastenkombination
//! genutzt hast"), for the Rentner: now and then a shortcut learnt in the tutorial and not used
//! for a while is recalled, before it is forgotten. The gap before a reminder doubles with each
//! use (1 day unused, 2 days after one use, ... 32 days after five), like flash cards.
//!
//! How often and when a shortcut was used comes from the usage metrics ([crate::metrics]), so
//! the reminders need them on; this file keeps only when each shortcut was learnt and last
//! recalled, by date, in `usage.json` beside `settings.json`.

use crate::metrics::{day_string, parse_day, Day, Metrics};
use crate::settings::Action;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The gap stops doubling after this many uses.
const MAX_DOUBLINGS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Entry {
    learned: Option<Day>,
    reminded: Option<Day>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Usage {
    entries: BTreeMap<Action, Entry>,
}

impl Usage {
    pub fn default_file() -> Option<PathBuf> {
        crate::settings::Settings::default_file().map(|f| f.with_file_name("usage.json"))
    }

    /// [a]'s shortcut was learnt in the tutorial on [day]: from now on it may be recalled.
    pub fn learned(&mut self, a: Action, day: Day) {
        self.entries.entry(a).or_default().learned = Some(day);
    }

    /// The reminder was shown for [a] on [day]: not again before the gap is over.
    pub fn reminded(&mut self, a: Action, day: Day) {
        self.entries.entry(a).or_default().reminded = Some(day);
    }

    /// The learnt shortcut due to be recalled on [today] (uses from [m]), the longest unused first.
    pub fn reminder(&self, today: Day, m: &Metrics) -> Option<Action> {
        self.entries
            .iter()
            .filter_map(|(a, e)| {
                let learned = e.learned?;
                let c = m.get(a.id()).unwrap_or_default();
                let used = c.last.max(learned);
                let since = used.max(e.reminded.unwrap_or(Day::MIN));
                let gap = 1i64 << c.uses.min(MAX_DOUBLINGS);
                (today - since >= gap).then_some((*a, today - used))
            })
            .max_by_key(|(_, idle)| *idle)
            .map(|(a, _)| a)
    }

    pub fn to_json(&self) -> Value {
        let m: Map<String, Value> = self.entries.iter().map(|(a, e)| (a.id().to_string(), json!({"learned": e.learned.map(day_string), "reminded": e.reminded.map(day_string)}))).collect();
        Value::Object(m)
    }

    /// From JSON; broken entries are left out. Reads the file of before 0.30 too (times in
    /// seconds, counts of every shortcut): only what reminders need is kept.
    pub fn from_json(v: &Value) -> Usage {
        let day = |x: Option<&Value>| match x {
            Some(Value::String(s)) => parse_day(s),
            Some(Value::Number(n)) => n.as_i64().map(|s| s.div_euclid(86_400)),
            _ => None,
        };
        let mut u = Usage::default();
        for (id, e) in v.as_object().into_iter().flatten() {
            let (Some(a), Some(o)) = (Action::from_id(id), e.as_object()) else { continue };
            let entry = Entry { learned: day(o.get("learned")), reminded: day(o.get("reminded")) };
            if entry.learned.is_some() || entry.reminded.is_some() {
                u.entries.insert(a, entry);
            }
        }
        u
    }

    /// The counts the file of before 0.30 kept go into the usage metrics [m] (once, while they
    /// are still empty), so a Rentner's reminders go on as they were.
    pub fn carry_over(old: &Value, m: &mut Metrics) {
        if !m.is_empty() {
            return;
        }
        for (id, e) in old.as_object().into_iter().flatten() {
            let (Some(_), Some(o)) = (Action::from_id(id), e.as_object()) else { continue };
            let count = o.get("count").and_then(Value::as_u64).unwrap_or(0);
            let last = o.get("last").and_then(Value::as_i64).unwrap_or(0).div_euclid(86_400);
            for _ in 0..count.min(10_000) {
                m.record(id, true, last);
            }
        }
    }

    pub fn load(path: &Path) -> Usage {
        Usage::from_json(&Self::read(path))
    }

    /// The file as JSON (empty when missing or broken).
    pub fn read(path: &Path) -> Value {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("json.part");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.to_json()).unwrap_or_default())?;
        std::fs::rename(tmp, path)
    }
}

/// How long nothing must be touched before a due reminder shows (owner: "his / her workflow should
/// not be interrupted", INTENTIONS 145): no key, click, pointer move, scroll or touch.
pub const REMINDER_IDLE: std::time::Duration = std::time::Duration::from_secs(5);

/// After [idle] without input: `None` when a due reminder may show now, else the time still to wait.
pub fn idle_wait(idle: std::time::Duration) -> Option<std::time::Duration> {
    REMINDER_IDLE.checked_sub(idle).filter(|rest| !rest.is_zero())
}
