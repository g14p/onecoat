// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a version of a note came from, shared between the OneCoats on one vault (INTENTIONS 163,
//! md/sync_concept.md §5.4). Without it two OneCoats cannot tell an old version coming back (keep
//! what was added since) from a version that went on and removed something (remove it too), and
//! they keep writing their own back and forth.
//!
//! Every OneCoat writes, for each version of a note it saves, one line into its **own** file:
//! the new file's hash, then the hashes of the file versions it grew from. One file per device
//! (`.onecoat/lineage/<device>`), so two devices never write the same file and sync clients never
//! make conflict copies of these. Versions written by xnotes (or anything else) have no line: for
//! them the closest version in the history is taken as before. The note format is unchanged.
//!
//! A line ends with `@<ms>`, the time the version was written (INTENTIONS 178): that is how a
//! OneCoat knows who in the tribe last edited a note and when. Older OneCoats skip the token, as
//! it is no hash. A new note (no parents) gets a line too, so its writer is known.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use super::store::Store;

/// Lines kept in the own file: older ones are dropped (the oldest versions no longer matter).
pub const KEEP: usize = 4000;
/// The folder in the vault the lineage files are in.
pub const FOLDER: &str = ".onecoat/lineage";

/// Every device's lineage file: the device (the file's name) and the file's bytes.
pub type ReadAll = Box<dyn Fn() -> Vec<(String, Vec<u8>)> + Send>;

pub struct Lineage {
    /// This device's id, the name of its file.
    device: String,
    /// This device's file.
    own: Box<dyn Store>,
    /// Reads every device's file (this one's included).
    all: ReadAll,
}

/// The lines of a lineage file: version, then what it grew from.
pub fn parse(bytes: &[u8]) -> Vec<(u64, Vec<u64>)> {
    parse_timed(bytes).into_iter().map(|(v, from, _)| (v, from)).collect()
}

/// The lines of a lineage file with the time each was written (None in lines of older OneCoats).
pub fn parse_timed(bytes: &[u8]) -> Vec<(u64, Vec<u64>, Option<u64>)> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let v = u64::from_str_radix(words.next()?, 16).ok()?;
            let (mut from, mut at) = (vec![], None);
            for w in words {
                match w.strip_prefix('@') {
                    Some(ms) => at = ms.parse().ok().or(at),
                    None => from.extend(u64::from_str_radix(w, 16).ok()),
                }
            }
            Some((v, from, at))
        })
        .collect()
}

impl Lineage {
    pub fn new(device: &str, own: Box<dyn Store>, all: ReadAll) -> Lineage {
        Lineage { device: device.to_string(), own, all }
    }

    /// The lineage files in [vault], this device's named [device].
    pub fn in_vault(vault: &Path, device: &str) -> Lineage {
        let dir = vault.join(FOLDER);
        let own = super::store::FileStore::new(dir.join(device));
        Lineage::new(
            device,
            Box::new(own),
            Box::new(move || {
                let Ok(rd) = std::fs::read_dir(&dir) else { return vec![] };
                rd.flatten()
                    .map(|e| e.path())
                    .filter_map(|p: PathBuf| {
                        // Hidden files are the sync client's (half-downloaded copies), no device.
                        let name = p.file_name()?.to_str()?.to_string();
                        if name.starts_with('.') {
                            return None;
                        }
                        Some((name, std::fs::read(&p).ok()?))
                    })
                    .collect()
            }),
        )
    }

    /// Note a file this device wrote directly, not through a save (a new note, an imported
    /// PDF), as a version with no parents: else it would look written by xnotes (INTENTIONS 184).
    pub fn claim(&mut self, bytes: &[u8], at_ms: u64) {
        self.record(crate::sync::merge::fnv(bytes), &[], at_ms);
    }

    /// Note that the file version [v] grew from [from], written at [at_ms]. A version with no
    /// parents (a new note) is noted too; one that only grew from itself (the same bytes saved
    /// again) is not: this device did not write anything new.
    pub fn record(&mut self, v: u64, from: &[u64], at_ms: u64) {
        let grown: Vec<u64> = from.iter().copied().filter(|&f| f != v).collect();
        if grown.is_empty() && !from.is_empty() {
            return;
        }
        let from = grown;
        let old = self.own.read().unwrap_or_default();
        let mut lines: Vec<String> = String::from_utf8_lossy(&old).lines().map(str::to_string).collect();
        let mut line = format!("{v:016x}");
        for f in &from {
            line.push_str(&format!(" {f:016x}"));
        }
        // The same version from the same parents again: not worth a line, whatever the time.
        if lines.last().is_some_and(|l| l.split(" @").next() == Some(line.as_str())) {
            return;
        }
        line.push_str(&format!(" @{at_ms}"));
        lines.push(line);
        let cut = lines.len().saturating_sub(KEEP);
        let mut text = lines[cut..].join("\n");
        text.push('\n');
        if let Some(dir) = self.own.path().and_then(Path::parent) {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = self.own.write(text.as_bytes());
    }

    /// Every version's parents, from all devices.
    fn graph(&self) -> HashMap<u64, Vec<u64>> {
        let mut g: HashMap<u64, Vec<u64>> = HashMap::new();
        for (_, bytes) in (self.all)() {
            for (v, from) in parse(&bytes) {
                let e = g.entry(v).or_default();
                for f in from {
                    if !e.contains(&f) {
                        e.push(f);
                    }
                }
            }
        }
        g
    }

    /// [v] and the versions this device wrote before it, back to where it took in a version
    /// from elsewhere or one another device's lineage mentions (so the others had it). When [v]
    /// turns up as a conflict copy, these never left the device either.
    pub fn local_run(&self, v: u64) -> Vec<u64> {
        let own_bytes = self.own.read().unwrap_or_default();
        let own: HashMap<u64, Vec<u64>> = parse(&own_bytes).into_iter().collect();
        let mut elsewhere = HashSet::new();
        for (_, b) in (self.all)().into_iter().filter(|(n, _)| *n != self.device) {
            for (h, from) in parse(&b) {
                elsewhere.insert(h);
                elsewhere.extend(from);
            }
        }
        let (mut out, mut queue) = (vec![], vec![v]);
        while let Some(h) = queue.pop() {
            if out.contains(&h) || elsewhere.contains(&h) {
                continue;
            }
            out.push(h);
            queue.extend(own.get(&h).into_iter().flatten().filter(|p| own.contains_key(p)));
        }
        out
    }

    /// The device that last wrote file version [v], and when (None for lines of older OneCoats).
    /// None when no OneCoat wrote it (xnotes did). If several wrote the same bytes, the latest.
    pub fn last_writer(&self, v: u64) -> Option<(String, Option<u64>)> {
        let mut best: Option<(String, Option<u64>)> = None;
        for (device, bytes) in (self.all)() {
            for (h, _, at) in parse_timed(&bytes) {
                if h == v && best.as_ref().is_none_or(|(d, t)| (at, &device) > (*t, d)) {
                    best = Some((device.clone(), at));
                }
            }
        }
        best
    }

    /// The version to merge [theirs] against: [mine] (the file as last read or written here) when
    /// theirs grew from it, else the nearest version theirs grew from that [known] holds. None when
    /// the lineage knows nothing that helps (versions from xnotes).
    pub fn ancestor(&self, theirs: u64, mine: u64, known: &dyn Fn(u64) -> bool) -> Option<u64> {
        let g = self.graph();
        let mut seen = HashSet::new();
        let mut queue: VecDeque<u64> = g.get(&theirs).into_iter().flatten().copied().collect();
        let mut nearest = None;
        while let Some(h) = queue.pop_front() {
            if !seen.insert(h) {
                continue;
            }
            if h == mine {
                return Some(mine);
            }
            if nearest.is_none() && known(h) {
                nearest = Some(h);
            }
            queue.extend(g.get(&h).into_iter().flatten().copied());
        }
        nearest
    }
}
