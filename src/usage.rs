// SPDX-License-Identifier: GPL-3.0-or-later
//! The log of shortcuts used ("Ich führe Buch darüber, wie oft du welche Tastenkombination
//! genutzt hast"): how often and when each was last used, and when it was learnt in the
//! tutorial. From it, now and then, a reminder of a learnt shortcut not used for a while, before
//! it is forgotten. The gap before a reminder doubles with each use (1 day unused, 2 days after one
//! use, ... 32 days after five), like flash cards. Kept in `usage.json` beside `settings.json`.

use crate::settings::Action;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DAY: i64 = 86_400;
/// The gap stops doubling after this many uses.
const MAX_DOUBLINGS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Entry {
    count: u32,
    /// When last used (or learnt), seconds since 1970.
    last: i64,
    learned: Option<i64>,
    reminded: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Usage {
    entries: BTreeMap<Action, Entry>,
}

impl Usage {
    pub fn default_file() -> Option<PathBuf> {
        crate::settings::Settings::default_file().map(|f| f.with_file_name("usage.json"))
    }

    /// [a] was used through its shortcut at [now].
    pub fn record(&mut self, a: Action, now: i64) {
        let e = self.entries.entry(a).or_default();
        e.count += 1;
        e.last = e.last.max(now);
    }

    /// [a]'s shortcut was learnt in the tutorial at [now]: from now on it may be recalled.
    pub fn learned(&mut self, a: Action, now: i64) {
        let e = self.entries.entry(a).or_default();
        e.learned = Some(now);
        e.last = e.last.max(now);
    }

    /// The reminder was shown for [a] at [now]: not again before the gap is over.
    pub fn reminded(&mut self, a: Action, now: i64) {
        self.entries.entry(a).or_default().reminded = Some(now);
    }

    pub fn count(&self, a: Action) -> u32 {
        self.entries.get(&a).map_or(0, |e| e.count)
    }

    /// The learnt shortcut due to be recalled at [now], the longest unused first.
    pub fn reminder(&self, now: i64) -> Option<Action> {
        self.entries
            .iter()
            .filter(|(_, e)| e.learned.is_some())
            .filter_map(|(a, e)| {
                let since = e.last.max(e.reminded.unwrap_or(i64::MIN));
                let gap = DAY << e.count.min(MAX_DOUBLINGS);
                (now - since >= gap).then_some((*a, now - e.last))
            })
            .max_by_key(|(_, idle)| *idle)
            .map(|(a, _)| a)
    }

    pub fn to_json(&self) -> Value {
        let m: Map<String, Value> = self
            .entries
            .iter()
            .map(|(a, e)| (a.id().to_string(), json!({"count": e.count, "last": e.last, "learned": e.learned, "reminded": e.reminded})))
            .collect();
        Value::Object(m)
    }

    /// The log from JSON; broken entries are left out.
    pub fn from_json(v: &Value) -> Usage {
        let mut u = Usage::default();
        for (id, e) in v.as_object().into_iter().flatten() {
            let (Some(a), Some(o)) = (Action::from_id(id), e.as_object()) else { continue };
            let n = |k: &str| o.get(k).and_then(Value::as_i64);
            u.entries.insert(a, Entry { count: n("count").unwrap_or(0).clamp(0, u32::MAX as i64) as u32, last: n("last").unwrap_or(0), learned: n("learned"), reminded: n("reminded") });
        }
        u
    }

    pub fn load(path: &Path) -> Usage {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| Usage::from_json(&v)).unwrap_or_default()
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

/// Seconds since 1970, now.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
