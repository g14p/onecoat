//! Several devices on one synced vault (INTENTIONS 161, 163 and 178, md/sync_concept.md): a
//! simulation with no real timing. A "cloud" holds the files; every device has its own folder and
//! a sync client that up- or downloads one file per tick and makes a conflict copy when both
//! sides changed a file since they last agreed (as the Nextcloud client does). Up to ten OneCoat
//! sessions (a "tribe") and an xnotes-like writer edit the same note at random. xnotes keeps the
//! note in memory while it is open and writes it whole, so it can write over content that arrived
//! in the meantime.
//!
//! With [Quirks] the sync client also does what a real Nextcloud client does to a shared folder:
//! conflict copies named only by the time (so two devices can make the same name, and the second
//! upload becomes a copy of a copy), hidden files of its own (`.sync_*.db`, `.owncloudsync.log`,
//! `.Note.xnote.~1f` while downloading), devices that go offline for a while, and, as some
//! clients do, downloads written in place that are cut off for a tick.
//!
//! When the edits stop and every device has caught up, all of them must show the same note, no
//! conflict copy may be left, and every stroke that was drawn and not erased must still be there.

use std::collections::{BTreeMap, BTreeSet};

use onecoat_viewer::doc::Doc;
use onecoat_viewer::ops::Op;
use onecoat_viewer::sync::copies::original_of;
use onecoat_viewer::sync::merge::fnv;
use onecoat_viewer::sync::{History, Lineage, MemoryStore, Mode, Session};
use serde_json::{json, Value};

const NOTE: &str = "Note.xnote";
const LINEAGE: &str = ".onecoat/lineage";
const DEVICES: [&str; 10] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"];

/// A small fixed random generator (xorshift), so a seed always plays the same game.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// What the sync client does besides moving files (all off: the plain client of the first games).
#[derive(Clone, Copy, Default)]
struct Quirks {
    /// Nextcloud desktop: copies named by the time only, hidden temp and database files,
    /// devices offline for a while.
    nextcloud: bool,
    /// Downloads written in place, cut off for a tick (a reader sees half a file).
    in_place: bool,
}

/// A stroke that carries its number in its first point, so it can be told apart from every other.
fn stroke(id: u64) -> Value {
    let (x, y) = (100.0 + (id % 9) as f64 * 100.0, 100.0 + (id % 13) as f64 * 100.0);
    json!({"kind": "stroke", "tool": "pen", "config": {"rgba": [0, 0, 0, 255], "base_width": 3.0},
           "samples": [[x, y, 0.5], [x + 40.0, y + 12.0, 0.6], [x + id as f64, y - 5.0, 0.5]]})
}

fn id_of(it: &Value) -> u64 {
    let s = &it["samples"];
    (s[2][0].as_f64().unwrap() - s[0][0].as_f64().unwrap()).round() as u64
}

fn ids(d: &Doc) -> BTreeSet<u64> {
    (0..d.page_count()).flat_map(|p| d.items(p).iter().map(id_of).collect::<Vec<_>>()).collect()
}

fn start_note() -> Doc {
    Doc {
        manifest: std::sync::Arc::new(json!({"format": "xnote", "version": 1, "writer": 67, "pages": [
            {"width": 1240, "height": 1754, "pdf_page": null, "items": [stroke(1000), stroke(1001)]},
        ]})),
        entries: vec![],
    }
}

/// Whether the sync client leaves [file] alone: hidden files (its own database and temp files).
fn hidden(file: &str) -> bool {
    file.rsplit('/').next().is_some_and(|n| n.starts_with('.'))
}

/// The files in the cloud: bytes and a revision number. [clock] is the time of day in seconds
/// (it moves on with every step), which Nextcloud puts into the names of conflict copies.
#[derive(Default)]
struct Cloud {
    files: BTreeMap<String, (Vec<u8>, u64)>,
    rev: u64,
    clock: u64,
}

/// A download written in place and cut off: the file, the cut bytes written, and what comes.
struct Pending {
    file: String,
    cut: Vec<u8>,
    bytes: Vec<u8>,
    rev: u64,
}

/// A device's folder and its sync client.
struct Folder {
    name: &'static str,
    quirks: Quirks,
    files: BTreeMap<String, MemoryStore>,
    /// Per file: the cloud revision and the local bytes' hash when the two last agreed.
    known: BTreeMap<String, (u64, u64)>,
    copies_made: u64,
    /// Ticks left offline.
    offline: usize,
    /// A temp file the last download left for a tick.
    temp: Option<String>,
    pending: Option<Pending>,
}

impl Folder {
    fn new(name: &'static str, quirks: Quirks) -> Folder {
        let mut f = Folder { name, quirks, files: BTreeMap::new(), known: BTreeMap::new(), copies_made: 0, offline: 0, temp: None, pending: None };
        if quirks.nextcloud {
            f.store(".sync_3f9a1c.db").set(b"SQLite format 3\0".to_vec());
            f.store(".owncloudsync.log").set(b"#=#=#=# Syncrun started\n".to_vec());
        }
        f
    }

    fn store(&mut self, file: &str) -> MemoryStore {
        self.files
            .entry(file.to_string())
            .or_insert_with(|| {
                let s = MemoryStore::new(vec![]);
                s.delete();
                s
            })
            .clone()
    }

    fn local(&self, file: &str) -> Option<Vec<u8>> {
        self.files.get(file).filter(|s| s.exists()).map(MemoryStore::bytes)
    }

    fn names(&self) -> Vec<String> {
        self.files.iter().filter(|(_, s)| s.exists()).map(|(n, _)| n.clone()).collect()
    }

    /// One tick of the sync client: one file that differs from the cloud is brought in step.
    /// Whether anything happened.
    fn tick(&mut self, cloud: &mut Cloud, rng: &mut Rng) -> bool {
        if self.offline > 0 {
            self.offline -= 1;
            return false;
        }
        if let Some(t) = self.temp.take() {
            self.store(&t).delete();
        }
        if let Some(p) = self.pending.take() {
            self.finish(p, cloud);
            return true;
        }
        let mut names: BTreeSet<String> = cloud.files.keys().cloned().collect();
        names.extend(self.files.keys().cloned());
        names.extend(self.known.keys().cloned());
        let out_of_step: Vec<String> = names.into_iter().filter(|n| !hidden(n) && self.differs(cloud, n)).collect();
        if out_of_step.is_empty() {
            return false;
        }
        let file = out_of_step[rng.below(out_of_step.len())].clone();
        self.sync(cloud, &file, rng);
        true
    }

    fn differs(&self, cloud: &Cloud, file: &str) -> bool {
        let local = self.local(file).map(|b| fnv(&b));
        let remote = cloud.files.get(file).map(|(_, r)| *r);
        match self.known.get(file) {
            Some(&(r, h)) => local != Some(h) || remote != Some(r),
            None => local.is_some() || remote.is_some(),
        }
    }

    fn agree(&mut self, file: &str, rev: Option<u64>, bytes: Option<&Vec<u8>>) {
        match (rev, bytes) {
            (Some(r), Some(b)) => {
                self.known.insert(file.to_string(), (r, fnv(b)));
            }
            _ => {
                self.known.remove(file);
            }
        }
    }

    /// The name of a conflict copy of [file].
    fn copy_name(&mut self, file: &str, cloud: &Cloud) -> String {
        self.copies_made += 1;
        let (stem, ext) = match file.rsplit_once('.') {
            Some((s, e)) if !e.contains('/') && !s.ends_with('/') && !s.is_empty() => (s, format!(".{e}")),
            _ => (file, String::new()),
        };
        if !self.quirks.nextcloud {
            return format!("{stem} (conflicted copy 2026-12-14 {}{:04}){ext}", self.name, self.copies_made);
        }
        // Only the time: two devices in the same second pick the same name. Here a name already
        // taken moves on a second, as the client does not write over a file.
        let mut t = cloud.clock;
        loop {
            let n = format!("{stem} (conflicted copy 2026-12-14 {:02}{:02}{:02}){ext}", t / 3600 % 24, t / 60 % 60, t % 60);
            if self.local(&n).is_none() {
                return n;
            }
            t += 1;
        }
    }

    /// Bring [file] down from the cloud.
    fn download(&mut self, file: &str, bytes: Vec<u8>, rev: u64, rng: &mut Rng) {
        if self.quirks.in_place && bytes.len() > 8 && rng.chance(30) {
            let cut = bytes[..bytes.len() / 2].to_vec();
            self.store(file).set(cut.clone());
            self.pending = Some(Pending { file: file.to_string(), cut, bytes, rev });
            return;
        }
        if self.quirks.nextcloud && rng.chance(30) {
            let (dir, base) = file.rsplit_once('/').map_or(("", file), |(d, b)| (d, b));
            let t = format!("{}{}.{base}.~{:x}", dir, if dir.is_empty() { "" } else { "/" }, rev);
            self.store(&t).set(bytes[..bytes.len() / 2].to_vec());
            self.temp = Some(t);
        }
        self.store(file).set(bytes.clone());
        self.agree(file, Some(rev), Some(&bytes));
    }

    /// The rest of a download written in place. If someone wrote the file in between, theirs
    /// goes to a conflict copy.
    fn finish(&mut self, p: Pending, cloud: &Cloud) {
        if let Some(l) = self.local(&p.file).filter(|l| *l != p.cut) {
            let copy = self.copy_name(&p.file, cloud);
            self.store(&copy).set(l);
        }
        self.store(&p.file).set(p.bytes.clone());
        self.agree(&p.file, Some(p.rev), Some(&p.bytes));
    }

    fn sync(&mut self, cloud: &mut Cloud, file: &str, rng: &mut Rng) {
        let local = self.local(file);
        let remote = cloud.files.get(file).cloned();
        let known = self.known.get(file).copied();
        let local_changed = match known {
            Some((_, h)) => local.as_ref().map(|b| fnv(b)) != Some(h),
            None => local.is_some(),
        };
        let remote_changed = match known {
            Some((r, _)) => remote.as_ref().map(|x| x.1) != Some(r),
            None => remote.is_some(),
        };
        match (local_changed, remote_changed) {
            (true, false) => match local {
                Some(b) => {
                    cloud.rev += 1;
                    cloud.files.insert(file.to_string(), (b.clone(), cloud.rev));
                    let r = cloud.rev;
                    self.agree(file, Some(r), Some(&b));
                }
                None => {
                    cloud.files.remove(file);
                    self.agree(file, None, None);
                }
            },
            (false, true) => match remote {
                Some((b, r)) => self.download(file, b, r, rng),
                None => {
                    self.store(file).delete();
                    self.agree(file, None, None);
                }
            },
            (true, true) => {
                match (local, remote) {
                    (Some(l), Some((b, r))) if l == b => self.agree(file, Some(r), Some(&b)),
                    (Some(l), remote) => {
                        // Both changed: mine goes to a conflict copy, the cloud's is taken.
                        let copy = self.copy_name(file, cloud);
                        self.store(&copy).set(l);
                        match remote {
                            Some((b, r)) => {
                                self.store(file).set(b.clone());
                                self.agree(file, Some(r), Some(&b));
                            }
                            None => {
                                self.store(file).delete();
                                self.agree(file, None, None);
                            }
                        }
                    }
                    (None, Some((b, r))) => {
                        // Deleted here, changed there: the change wins.
                        self.store(file).set(b.clone());
                        self.agree(file, Some(r), Some(&b));
                    }
                    (None, None) => self.agree(file, None, None),
                }
            }
            (false, false) => {}
        }
    }
}

/// A OneCoat with the note open.
struct OneCoat {
    folder: Folder,
    session: Session,
}

impl OneCoat {
    fn open(mut folder: Folder, tribe: usize) -> OneCoat {
        let store = folder.store(NOTE);
        let mut session = Session::open_with(Box::new(store), History::memory(), Mode::Smart).unwrap();
        // Each OneCoat writes its own lineage file and reads all of them, as they arrive in its
        // folder (hidden temp files of the sync client left out, as Lineage::in_vault does).
        let own = folder.store(&format!("{}/{}", LINEAGE, folder.name));
        let all: Vec<(String, MemoryStore)> = DEVICES[..tribe].iter().map(|d| (d.to_string(), folder.store(&format!("{LINEAGE}/{d}")))).collect();
        let me = folder.name;
        session.set_lineage(Lineage::new(
            me,
            Box::new(own),
            Box::new(move || all.iter().filter(|(_, s)| s.exists()).map(|(d, s)| (d.clone(), s.bytes())).collect()),
        ));
        OneCoat { folder, session }
    }

    /// What the app does on its own: merge conflict copies in (and put them away), then save.
    /// A copy that is not a note (yet) is left alone, as `Session::merge_copies` does.
    fn catch_up(&mut self) {
        for name in self.folder.names() {
            if name != NOTE && original_of(&name).as_deref() == Some(NOTE) {
                let bytes = self.folder.local(&name).unwrap();
                if Doc::from_bytes(&bytes).is_err() {
                    continue;
                }
                self.session.merge_copy(&bytes);
                self.folder.store(&name).delete();
            }
        }
        self.session.save();
    }
}

/// The xnotes app: reads the note when it opens it, edits it in memory, writes it whole.
struct Xnotes {
    folder: Folder,
    open: Option<Doc>,
}

struct World {
    rng: Rng,
    cloud: Cloud,
    quirks: Quirks,
    ocs: Vec<OneCoat>,
    x: Xnotes,
    next_id: u64,
    drawn: BTreeSet<u64>,
    erased: BTreeSet<u64>,
}

impl World {
    fn new(seed: u64, tribe: usize, quirks: Quirks) -> World {
        let bytes = start_note().to_bytes().unwrap();
        let mut cloud = Cloud { rev: 1, clock: 9 * 3600, ..Default::default() };
        cloud.files.insert(NOTE.into(), (bytes.clone(), 1));
        let mut folders: Vec<Folder> = DEVICES[..tribe].iter().chain(&["X"]).map(|n| Folder::new(n, quirks)).collect();
        for f in &mut folders {
            f.store(NOTE).set(bytes.clone());
            f.known.insert(NOTE.into(), (1, fnv(&bytes)));
        }
        let fx = folders.pop().unwrap();
        World {
            rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            cloud,
            quirks,
            ocs: folders.into_iter().map(|f| OneCoat::open(f, tribe)).collect(),
            x: Xnotes { folder: fx, open: None },
            next_id: 1,
            drawn: [1000, 1001].into(),
            erased: BTreeSet::new(),
        }
    }

    fn new_stroke(&mut self) -> Value {
        self.next_id += 1;
        self.drawn.insert(self.next_id);
        stroke(self.next_id)
    }

    /// An edit in one OneCoat: draw a stroke or erase one, then save.
    fn onecoat_edits(&mut self, which: usize) {
        let it = self.new_stroke();
        let draw = self.rng.chance(70);
        let pick = self.rng.next();
        let oc = &mut self.ocs[which];
        let items = oc.session.doc().items(0).to_vec();
        if draw || items.is_empty() {
            oc.session.edit(vec![Op::Add { page: 0, at: items.len(), item: it }]).unwrap();
        } else {
            self.drawn.remove(&self.next_id);
            let at = (pick % items.len() as u64) as usize;
            self.erased.insert(id_of(&items[at]));
            oc.session.edit(vec![Op::Remove { page: 0, at, item: items[at].clone() }]).unwrap();
        }
        oc.catch_up();
    }

    fn xnotes_acts(&mut self) {
        match self.rng.below(4) {
            0 => self.x.open = None, // closes the note
            _ => {
                if self.x.open.is_none() {
                    let Some(bytes) = self.x.folder.local(NOTE) else { return };
                    self.x.open = Doc::from_bytes(&bytes).ok();
                    if std::env::var_os("WATCH").is_some() {
                        let ids: Vec<u64> = self.x.open.as_ref().map_or(vec![], |d| d.items(0).iter().map(id_of).collect());
                        eprintln!("    xnotes opens {ids:?}");
                    }
                }
                // A half-downloaded file does not open, and nothing is drawn into it then.
                if self.x.open.is_none() {
                    return;
                }
                let it = self.new_stroke();
                let draw = self.rng.chance(70);
                let pick = self.rng.next();
                let Some(doc) = self.x.open.as_mut() else { return };
                let items = doc.manifest_mut()["pages"][0]["items"].as_array_mut().unwrap();
                if draw || items.is_empty() {
                    items.push(it);
                } else {
                    self.drawn.remove(&self.next_id);
                    let at = (pick % items.len() as u64) as usize;
                    self.erased.insert(id_of(&items[at]));
                    items.remove(at);
                }
                // xnotes writes its copy over the file, whatever came in since it opened it: what
                // it drops so is gone before any OneCoat sees this version (erased by xnotes).
                let ids: BTreeSet<u64> = doc.items(0).iter().map(id_of).collect();
                if let Some(old) = self.x.folder.local(NOTE).and_then(|b| Doc::from_bytes(&b).ok()) {
                    self.erased.extend(old.items(0).iter().map(id_of).filter(|i| !ids.contains(i)));
                }
                if std::env::var_os("WATCH").is_some() {
                    eprintln!("    xnotes writes {:?}", doc.items(0).iter().map(id_of).collect::<Vec<_>>());
                }
                let bytes = doc.to_bytes().unwrap();
                self.x.folder.store(NOTE).set(bytes);
            }
        }
    }

    /// One thing happens. For two OneCoats the order of the first games is kept: A edits, B
    /// edits, xnotes, A syncs twice, B syncs twice, X syncs twice.
    fn step(&mut self) {
        let n = self.ocs.len();
        if self.quirks.nextcloud {
            self.cloud.clock += 1 + self.rng.below(3) as u64;
            if self.rng.chance(3) {
                let ticks = 5 + self.rng.below(30);
                let who = self.rng.below(n + 1);
                if who < n { self.ocs[who].folder.offline = ticks } else { self.x.folder.offline = ticks }
            }
        }
        let k = self.rng.below(3 * n + 3);
        if std::env::var_os("WATCH").is_some() {
            eprintln!("  step {k}");
        }
        if k < n {
            self.onecoat_edits(k);
        } else if k == n {
            self.xnotes_acts();
        } else if k <= 3 * n {
            let oc = &mut self.ocs[(k - n - 1) / 2];
            oc.folder.tick(&mut self.cloud, &mut self.rng);
            oc.catch_up();
        } else {
            self.x.folder.tick(&mut self.cloud, &mut self.rng);
        }
    }

    /// The edits have stopped: xnotes closes the note, every device comes online, and everyone
    /// syncs until nothing changes. The number of rounds it took, or None when it never settled.
    fn settle(&mut self) -> Option<usize> {
        self.x.open = None;
        self.x.folder.offline = 0;
        for oc in &mut self.ocs {
            oc.folder.offline = 0;
        }
        for round in 0..200 {
            let mut busy = false;
            for _ in 0..20 {
                for oc in &mut self.ocs {
                    busy |= oc.folder.tick(&mut self.cloud, &mut self.rng);
                    oc.catch_up();
                }
                busy |= self.x.folder.tick(&mut self.cloud, &mut self.rng);
                self.cloud.clock += 1;
            }
            let folders = self.ocs.iter().map(|o| &o.folder).chain([&self.x.folder]);
            busy |= folders.into_iter().any(|f| f.pending.is_some() || f.names().iter().any(|n| !hidden(n) && f.differs(&self.cloud, n)));
            if !busy {
                return Some(round);
            }
            if std::env::var_os("TRACE").is_some() && round < 4 {
                self.trace(round);
            }
        }
        None
    }

    fn trace(&self, round: usize) {
        let show = |b: Option<Vec<u8>>| {
            b.map(|b| match Doc::from_bytes(&b) {
                Ok(d) => {
                    let order: Vec<u64> = (0..d.page_count()).flat_map(|p| d.items(p).iter().map(id_of).collect::<Vec<_>>()).collect();
                    format!("{order:?} pages {} hash {:x}", d.page_count(), fnv(&b))
                }
                Err(_) => "(not a note)".into(),
            })
            .unwrap_or("-".into())
        };
        eprintln!("round {round}: cloud rev {} files {:?}", self.cloud.rev, self.cloud.files.keys().collect::<Vec<_>>());
        eprintln!("  cloud {}", show(self.cloud.files.get(NOTE).map(|f| f.0.clone())));
        for f in self.ocs.iter().map(|o| &o.folder).chain([&self.x.folder]) {
            eprintln!("  {} {} files {:?}", f.name, show(f.local(NOTE)), f.names());
        }
        for (oc, d) in self.ocs.iter().zip(DEVICES) {
            eprintln!("  {d} shows {:?} dirty {}", ids(oc.session.doc()), oc.session.dirty());
        }
    }
}

/// One game: [tribe] OneCoats and xnotes, [steps] things happening.
#[derive(Clone, Copy)]
struct Game {
    seed: u64,
    steps: usize,
    tribe: usize,
    quirks: Quirks,
}

/// Plays one game; what went wrong, if anything.
fn play(g: Game) -> Result<(), String> {
    let mut w = World::new(g.seed, g.tribe, g.quirks);
    let watch: Option<u64> = std::env::var("WATCH").ok().and_then(|v| v.parse().ok());
    let mut last = String::new();
    for n in 0..g.steps {
        w.step();
        if let Some(id) = watch {
            let has = |b: Option<Vec<u8>>| b.map_or('-', |b| match Doc::from_bytes(&b) { Ok(d) if ids(&d).contains(&id) => 'Y', Ok(_) => 'n', Err(_) => 'L' });
            let sessions: String = w.ocs.iter().zip(DEVICES).map(|(o, d)| format!("{d}{}{} ", if ids(o.session.doc()).contains(&id) { 'Y' } else { 'n' }, if o.session.dirty() { "*" } else { "" })).collect();
            let files: String = w.ocs.iter().map(|o| &o.folder).chain([&w.x.folder]).map(|f| format!("{}{} ", f.name, has(f.local(NOTE)))).collect();
            let line = format!(
                "sessions {sessions}| files {files}cloud{} | xnotes open {}",
                has(w.cloud.files.get(NOTE).map(|f| f.0.clone())),
                w.x.open.as_ref().map_or('-', |d| if ids(d).contains(&id) { 'Y' } else { 'n' }),
            );
            if line != last {
                eprintln!("step {n}: {line}");
                last = line;
            }
        }
    }
    let rounds = w.settle().ok_or("the devices never settled: some keep writing")?;
    let cloud = w.cloud.files.get(NOTE).map(|f| f.0.clone()).unwrap_or_default();
    for f in w.ocs.iter().map(|o| &o.folder).chain([&w.x.folder]) {
        if f.local(NOTE).unwrap_or_default() != cloud {
            return Err(format!("{}'s note differs from the cloud's after {rounds} rounds", f.name));
        }
    }
    for (oc, d) in w.ocs.iter().zip(DEVICES) {
        if oc.session.dirty() || ids(oc.session.doc()) != ids(&Doc::from_bytes(&cloud).unwrap()) {
            return Err(format!("OneCoat {d} shows something other than the file"));
        }
    }
    let lineage: Vec<String> = DEVICES[..g.tribe].iter().map(|d| format!("{LINEAGE}/{d}")).collect();
    let left: Vec<&String> = w.cloud.files.keys().filter(|n| n.as_str() != NOTE && !lineage.contains(n)).collect();
    if !left.is_empty() {
        return Err(format!("files left besides the note and the lineage: {left:?}"));
    }
    let have = ids(&Doc::from_bytes(&cloud).unwrap());
    let lost: Vec<u64> = w.drawn.difference(&w.erased).filter(|id| !have.contains(id)).copied().collect();
    if !lost.is_empty() {
        return Err(format!("strokes lost: {lost:?}"));
    }
    let doubled = Doc::from_bytes(&cloud).unwrap().items(0).len() - have.len();
    if doubled > 0 {
        return Err(format!("{doubled} strokes are there twice"));
    }
    Ok(())
}

fn play_many(name: &str, seeds: std::ops::RangeInclusive<u64>, steps: usize, tribe: usize, quirks: Quirks) {
    let n = seeds.clone().count();
    let failed: Vec<String> = seeds.filter_map(|seed| play(Game { seed, steps, tribe, quirks }).err().map(|e| format!("seed {seed}: {e}"))).collect();
    assert!(failed.is_empty(), "{name}: {} of {n} games went wrong:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn two_onecoats_and_xnotes_on_one_synced_vault_agree_and_lose_nothing() {
    play_many("two", 1..=150, 60, 2, Quirks::default());
}

#[test]
fn a_tribe_of_five_onecoats_on_a_nextcloud_folder_agrees_and_loses_nothing() {
    play_many("five", 1..=60, 150, 5, Quirks { nextcloud: true, in_place: false });
}

#[test]
fn a_tribe_of_ten_onecoats_on_a_nextcloud_folder_agrees_and_loses_nothing() {
    play_many("ten", 1..=30, 300, 10, Quirks { nextcloud: true, in_place: false });
}

#[test]
fn a_tribe_survives_downloads_written_in_place_and_cut_off() {
    play_many("in place", 1..=40, 150, 4, Quirks { nextcloud: true, in_place: true });
}

/// `SEED=3 STEPS=150 TRIBE=5 NEXTCLOUD=1 INPLACE=1 cargo test --test syncsim one_game -- --ignored --nocapture`
#[test]
#[ignore]
fn one_game() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let g = Game {
        seed: env("SEED", 1),
        steps: env("STEPS", 60) as usize,
        tribe: env("TRIBE", 2).clamp(1, 10) as usize,
        quirks: Quirks { nextcloud: env("NEXTCLOUD", 0) == 1, in_place: env("INPLACE", 0) == 1 },
    };
    let t = std::time::Instant::now();
    let r = play(g);
    eprintln!("seed {}: {r:?} in {:?}", g.seed, t.elapsed());
}

#[test]
fn the_simulated_sync_client_makes_a_conflict_copy_when_both_sides_changed() {
    let mut cloud = Cloud::default();
    let mut rng = Rng(7);
    let mut f = Folder::new("A", Quirks::default());
    f.store(NOTE).set(b"one".to_vec());
    assert!(f.tick(&mut cloud, &mut rng));
    assert_eq!(cloud.files[NOTE].0, b"one");
    cloud.rev += 1;
    let rev = cloud.rev;
    cloud.files.insert(NOTE.into(), (b"two".to_vec(), rev));
    f.store(NOTE).set(b"three".to_vec());
    assert!(f.tick(&mut cloud, &mut rng));
    assert_eq!(f.local(NOTE).unwrap(), b"two", "the cloud's version is taken");
    let copy = f.names().into_iter().find(|n| n != NOTE).expect("a copy");
    assert_eq!(original_of(&copy).as_deref(), Some(NOTE));
    assert_eq!(f.local(&copy).unwrap(), b"three");
    assert!(f.tick(&mut cloud, &mut rng), "the copy is uploaded");
    assert!(!f.tick(&mut cloud, &mut rng));
}

#[test]
fn two_nextcloud_devices_in_the_same_second_make_a_copy_of_a_copy() {
    let q = Quirks { nextcloud: true, in_place: false };
    let mut cloud = Cloud { rev: 1, clock: 9 * 3600 + 30 * 60 + 12, ..Default::default() };
    cloud.files.insert(NOTE.into(), (b"one".to_vec(), 1));
    let mut rng = Rng(7);
    let (mut a, mut b) = (Folder::new("A", q), Folder::new("B", q));
    for f in [&mut a, &mut b] {
        f.store(NOTE).set(b"one".to_vec());
        f.known.insert(NOTE.into(), (1, fnv(b"one")));
    }
    cloud.rev = 2;
    cloud.files.insert(NOTE.into(), (b"two".to_vec(), 2));
    a.store(NOTE).set(b"a".to_vec());
    b.store(NOTE).set(b"b".to_vec());
    // Each makes "Note (conflicted copy 2026-12-14 093012).xnote" and uploads it; B's upload
    // meets A's and becomes a copy of the copy.
    while a.tick(&mut cloud, &mut rng) {}
    while b.tick(&mut cloud, &mut rng) {}
    let names: Vec<String> = b.names().into_iter().filter(|n| !hidden(n)).collect();
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(names.contains(&"Note (conflicted copy 2026-12-14 093012).xnote".to_string()), "{names:?}");
    assert!(names.iter().all(|n| n == NOTE || original_of(n).as_deref() == Some(NOTE)), "{names:?}");
    assert!(names.iter().any(|n| n.matches("conflicted copy").count() == 2), "{names:?}");
    assert!(b.names().contains(&".sync_3f9a1c.db".to_string()) && !cloud.files.contains_key(".sync_3f9a1c.db"), "its own files stay local");
}
