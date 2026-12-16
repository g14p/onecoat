//! Several devices on one synced vault (INTENTIONS 161 and 163, md/sync_concept.md): a simulation
//! with no real timing. A "cloud" holds the files; every device has its own folder and a sync
//! client that up- or downloads one file per tick and makes a conflict copy when both sides changed
//! a file since they last agreed (as the Nextcloud client does). Two OneCoat sessions and an
//! xnotes-like writer edit the same note at random. xnotes keeps the note in memory while it is
//! open and writes it whole, so it can write over content that arrived in the meantime.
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

/// The files in the cloud: bytes and a revision number.
#[derive(Default)]
struct Cloud {
    files: BTreeMap<String, (Vec<u8>, u64)>,
    rev: u64,
}

/// A device's folder and its sync client.
struct Folder {
    name: &'static str,
    files: BTreeMap<String, MemoryStore>,
    /// Per file: the cloud revision and the local bytes' hash when the two last agreed.
    known: BTreeMap<String, (u64, u64)>,
    copies_made: u64,
}

impl Folder {
    fn new(name: &'static str) -> Folder {
        Folder { name, files: BTreeMap::new(), known: BTreeMap::new(), copies_made: 0 }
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
        let mut names: BTreeSet<String> = cloud.files.keys().cloned().collect();
        names.extend(self.files.keys().cloned());
        names.extend(self.known.keys().cloned());
        let out_of_step: Vec<String> = names.into_iter().filter(|n| self.differs(cloud, n)).collect();
        if out_of_step.is_empty() {
            return false;
        }
        let file = out_of_step[rng.below(out_of_step.len())].clone();
        self.sync(cloud, &file);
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

    fn sync(&mut self, cloud: &mut Cloud, file: &str) {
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
        let agree = |me: &mut Folder, rev: Option<u64>, bytes: Option<&Vec<u8>>| match (rev, bytes) {
            (Some(r), Some(b)) => {
                me.known.insert(file.to_string(), (r, fnv(b)));
            }
            _ => {
                me.known.remove(file);
            }
        };
        match (local_changed, remote_changed) {
            (true, false) => match local {
                Some(b) => {
                    cloud.rev += 1;
                    cloud.files.insert(file.to_string(), (b.clone(), cloud.rev));
                    let r = cloud.rev;
                    agree(self, Some(r), Some(&b));
                }
                None => {
                    cloud.files.remove(file);
                    agree(self, None, None);
                }
            },
            (false, true) => match remote {
                Some((b, r)) => {
                    self.store(file).set(b.clone());
                    agree(self, Some(r), Some(&b));
                }
                None => {
                    self.store(file).delete();
                    agree(self, None, None);
                }
            },
            (true, true) => {
                match (local, remote) {
                    (Some(l), Some((b, r))) if l == b => agree(self, Some(r), Some(&b)),
                    (Some(l), remote) => {
                        // Both changed: mine goes to a conflict copy, the cloud's is taken.
                        self.copies_made += 1;
                        let stem = file.trim_end_matches(".xnote");
                        let copy = format!("{stem} (conflicted copy 2026-12-14 {}{:04}).xnote", self.name, self.copies_made);
                        self.store(&copy).set(l);
                        match remote {
                            Some((b, r)) => {
                                self.store(file).set(b.clone());
                                agree(self, Some(r), Some(&b));
                            }
                            None => {
                                self.store(file).delete();
                                agree(self, None, None);
                            }
                        }
                    }
                    (None, Some((b, r))) => {
                        // Deleted here, changed there: the change wins.
                        self.store(file).set(b.clone());
                        agree(self, Some(r), Some(&b));
                    }
                    (None, None) => agree(self, None, None),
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
    fn open(mut folder: Folder) -> OneCoat {
        let store = folder.store(NOTE);
        let mut session = Session::open_with(Box::new(store), History::memory(), Mode::Smart).unwrap();
        // Each OneCoat writes its own lineage file and reads both, as they arrive in its folder.
        let own = folder.store(&format!("{}/{}", LINEAGE, folder.name));
        let all: Vec<MemoryStore> = ["A", "B"].iter().map(|d| folder.store(&format!("{LINEAGE}/{d}"))).collect();
        session.set_lineage(Lineage::new(Box::new(own), Box::new(move || all.iter().filter(|s| s.exists()).map(MemoryStore::bytes).collect())));
        OneCoat { folder, session }
    }

    /// What the app does on its own: merge conflict copies in (and put them away), then save.
    fn catch_up(&mut self) {
        for name in self.folder.names() {
            if name != NOTE && original_of(&name).as_deref() == Some(NOTE) {
                let bytes = self.folder.local(&name).unwrap();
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
    a: OneCoat,
    b: OneCoat,
    x: Xnotes,
    next_id: u64,
    drawn: BTreeSet<u64>,
    erased: BTreeSet<u64>,
}

impl World {
    fn new(seed: u64) -> World {
        let bytes = start_note().to_bytes().unwrap();
        let mut cloud = Cloud { rev: 1, ..Default::default() };
        cloud.files.insert(NOTE.into(), (bytes.clone(), 1));
        let mut folders = ["A", "B", "X"].map(Folder::new);
        for f in &mut folders {
            f.store(NOTE).set(bytes.clone());
            f.known.insert(NOTE.into(), (1, fnv(&bytes)));
        }
        let [fa, fb, fx] = folders;
        World {
            rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            cloud,
            a: OneCoat::open(fa),
            b: OneCoat::open(fb),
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
        let oc = if which == 0 { &mut self.a } else { &mut self.b };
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

    fn step(&mut self) {
        let k = self.rng.below(9);
        if std::env::var_os("WATCH").is_some() {
            eprintln!("  {}", ["A edits", "B edits", "xnotes", "A syncs", "A syncs", "B syncs", "B syncs", "X syncs", "X syncs"][k]);
        }
        match k {
            0 => self.onecoat_edits(0),
            1 => self.onecoat_edits(1),
            2 => self.xnotes_acts(),
            3 | 4 => {
                self.a.folder.tick(&mut self.cloud, &mut self.rng);
                self.a.catch_up();
            }
            5 | 6 => {
                self.b.folder.tick(&mut self.cloud, &mut self.rng);
                self.b.catch_up();
            }
            _ => {
                self.x.folder.tick(&mut self.cloud, &mut self.rng);
            }
        }
    }

    /// The edits have stopped: xnotes closes the note, and everyone syncs until nothing changes.
    /// The number of rounds it took, or None when it never settled.
    fn settle(&mut self) -> Option<usize> {
        self.x.open = None;
        for round in 0..200 {
            let mut busy = false;
            for _ in 0..20 {
                busy |= self.a.folder.tick(&mut self.cloud, &mut self.rng);
                self.a.catch_up();
                busy |= self.b.folder.tick(&mut self.cloud, &mut self.rng);
                self.b.catch_up();
                busy |= self.x.folder.tick(&mut self.cloud, &mut self.rng);
            }
            busy |= [&self.a.folder, &self.b.folder, &self.x.folder].iter().any(|f| f.names().iter().any(|n| f.differs(&self.cloud, n)));
            if !busy {
                return Some(round);
            }
            if std::env::var_os("TRACE").is_some() && round < 4 {
                let show = |b: Option<Vec<u8>>| {
                    b.map(|b| {
                        let d = Doc::from_bytes(&b).unwrap();
                        let order: Vec<u64> = (0..d.page_count()).flat_map(|p| d.items(p).iter().map(id_of).collect::<Vec<_>>()).collect();
                        format!("{order:?} pages {} hash {:x}", d.page_count(), fnv(&b))
                    })
                    .unwrap_or("-".into())
                };
                eprintln!("round {round}: cloud rev {} files {:?}", self.cloud.rev, self.cloud.files.keys().collect::<Vec<_>>());
                eprintln!("  cloud {}", show(self.cloud.files.get(NOTE).map(|f| f.0.clone())));
                for f in [&self.a.folder, &self.b.folder, &self.x.folder] {
                    eprintln!("  {} {} files {:?}", f.name, show(f.local(NOTE)), f.names());
                }
                eprintln!("  A shows {:?} dirty {}; B shows {:?} dirty {}", ids(self.a.session.doc()), self.a.session.dirty(), ids(self.b.session.doc()), self.b.session.dirty());
            }
        }
        None
    }
}

/// Plays one game; what went wrong, if anything.
fn play(seed: u64, steps: usize) -> Result<(), String> {
    let mut w = World::new(seed);
    let watch: Option<u64> = std::env::var("WATCH").ok().and_then(|v| v.parse().ok());
    let mut last = String::new();
    for n in 0..steps {
        w.step();
        if let Some(id) = watch {
            let has = |b: Option<Vec<u8>>| b.map_or('-', |b| match Doc::from_bytes(&b) { Ok(d) if ids(&d).contains(&id) => 'Y', Ok(_) => 'n', Err(_) => 'L' });
            let line = format!(
                "sessions A{} B{} (B dirty {}) | files A{} B{} X{} cloud{} | xnotes open {} | B has {:?}",
                if ids(w.a.session.doc()).contains(&id) { 'Y' } else { 'n' },
                if ids(w.b.session.doc()).contains(&id) { 'Y' } else { 'n' },
                w.b.session.dirty(),
                has(w.a.folder.local(NOTE)),
                has(w.b.folder.local(NOTE)),
                has(w.x.folder.local(NOTE)),
                has(w.cloud.files.get(NOTE).map(|f| f.0.clone())),
                w.x.open.as_ref().map_or('-', |d| if ids(d).contains(&id) { 'Y' } else { 'n' }),
                w.b.folder.names().iter().map(|n| (n.clone(), has(w.b.folder.local(n)).to_string() + &w.b.folder.local(n).map(|b| format!("{:x}", fnv(&b) & 0xffff)).unwrap_or_default())).collect::<Vec<_>>(),
            );
            if line != last {
                eprintln!("step {n}: {line}");
                last = line;
            }
        }
    }
    let rounds = w.settle().ok_or("the devices never settled: some keep writing")?;
    let notes: Vec<(&str, Vec<u8>)> = [("A", &w.a.folder), ("B", &w.b.folder), ("X", &w.x.folder)]
        .into_iter()
        .map(|(n, f)| (n, f.local(NOTE).unwrap_or_default()))
        .collect();
    let cloud = w.cloud.files.get(NOTE).map(|f| f.0.clone()).unwrap_or_default();
    for (n, b) in &notes {
        if *b != cloud {
            return Err(format!("{n}'s note differs from the cloud's after {rounds} rounds"));
        }
    }
    for (n, s) in [("A", &w.a.session), ("B", &w.b.session)] {
        if s.dirty() || ids(s.doc()) != ids(&Doc::from_bytes(&cloud).unwrap()) {
            return Err(format!("OneCoat {n} shows something other than the file"));
        }
    }
    let left: Vec<&String> = w.cloud.files.keys().filter(|n| n.as_str() != NOTE && !n.starts_with(LINEAGE)).collect();
    if !left.is_empty() {
        return Err(format!("conflict copies left: {left:?}"));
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

#[test]
fn two_onecoats_and_xnotes_on_one_synced_vault_agree_and_lose_nothing() {
    let failed: Vec<String> = (1..=150u64).filter_map(|seed| play(seed, 60).err().map(|e| format!("seed {seed}: {e}"))).collect();
    assert!(failed.is_empty(), "{} of 150 games went wrong:\n{}", failed.len(), failed.join("\n"));
}

#[test]
#[ignore]
fn one_game() {
    let seed: u64 = std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let steps: usize = std::env::var("STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let t = std::time::Instant::now();
    let r = play(seed, steps);
    eprintln!("seed {seed}: {r:?} in {:?}", t.elapsed());
}

#[test]
fn the_simulated_sync_client_makes_a_conflict_copy_when_both_sides_changed() {
    let mut cloud = Cloud::default();
    let mut rng = Rng(7);
    let mut f = Folder::new("A");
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
