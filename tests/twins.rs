//! A note moved on one device and edited on another turns up twice (INTENTIONS 81): at its old
//! place (the other device's edit, uploaded there) and at the new one. OneCoat merges the two and
//! keeps the note where the last move put it (src/sync/twins.rs).

use onecoat_viewer::doc::Doc;
use onecoat_viewer::sync::twins::{decide, resolve, scan, settled, waiting, Env, Kept, Verdict, SETTLE_MS};
use onecoat_viewer::sync::{History, Session, FileStore, Mode};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const CREATED: &str = "2026-03-01T09:00:00Z";

fn stroke(x: f64, y: f64) -> Value {
    json!({"kind": "stroke", "tool": "pen", "config": {"rgba": [0, 0, 0, 255], "base_width": 3.0},
           "samples": [[x, y, 0.5], [x + 40.0, y + 12.0, 0.6], [x + 90.0, y - 5.0, 0.5]]})
}

fn note(created: &str, strokes: &[(f64, f64)]) -> Vec<u8> {
    let items: Vec<Value> = strokes.iter().map(|(x, y)| stroke(*x, *y)).collect();
    Doc {
        manifest: std::sync::Arc::new(json!({"format": "xnote", "version": 1, "created": created,
                         "pages": [{"width": 1240, "height": 1754, "pdf_page": null, "items": items}]})),
        entries: vec![],
    }
    .to_bytes()
    .unwrap()
}

fn strokes_in(path: &Path) -> usize {
    Doc::from_bytes(&std::fs::read(path).unwrap()).unwrap().items(0).len()
}

/// A vault with folders F, G and K, and a folder for this machine's histories.
struct World {
    root: PathBuf,
    hist: PathBuf,
}

impl World {
    fn new(name: &str) -> World {
        let base = std::env::temp_dir().join(format!("ocv-twins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for f in ["vault/F", "vault/G", "vault/K", "hist"] {
            std::fs::create_dir_all(base.join(f)).unwrap();
        }
        World { root: base.join("vault"), hist: base.join("hist") }
    }

    fn at(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn hist_dir(&self, p: &Path) -> PathBuf {
        let rel = p.strip_prefix(&self.root).unwrap().to_string_lossy().replace('/', "_");
        self.hist.join(rel)
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let p = self.at(rel);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    /// The note at [rel] opened here: its history records the version.
    fn open_here(&self, rel: &str) {
        let p = self.at(rel);
        Session::open_with(Box::new(FileStore::new(&p)), History::at(self.hist_dir(&p)), Mode::Smart).unwrap();
    }

    /// OneCoat on this machine moved the note from [from] to [to].
    fn move_here(&self, from: &str, to: &str) {
        let (a, b) = (self.at(from), self.at(to));
        std::fs::rename(&a, &b).unwrap();
        History::at(self.hist_dir(&a)).move_dir(&a, &b, self.hist_dir(&b));
    }

    fn env<'a>(&'a self, arrived: &'a dyn Fn(&Path) -> u64) -> Env<'a> {
        Env { history_dir: Box::new(move |p: &Path| Some(self.hist_dir(p))), arrived, settled: &|_| true }
    }
}

fn never(_: &Path) -> u64 {
    0
}

#[test]
fn moved_here_then_the_old_place_comes_back_edited_elsewhere_merges_into_the_new_place() {
    let w = World::new("here");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    w.open_here("F/X.xnote");
    w.move_here("F/X.xnote", "G/X.xnote");
    // Edited here after the move, and the other device's edit uploaded to the old place.
    w.write("G/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 300.0)]));
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 500.0)]));
    let env = w.env(&never);
    let v = decide(&w.at("F/X.xnote"), &w.at("G/X.xnote"), &env);
    assert_eq!(v, Verdict::Merge { keep: w.at("G/X.xnote"), drop: w.at("F/X.xnote") });
    let r = resolve(&w.at("G/X.xnote"), &w.at("F/X.xnote"), &env).unwrap();
    assert_eq!(r.kept, w.at("G/X.xnote"));
    assert_eq!(strokes_in(&w.at("G/X.xnote")), 3, "both edits kept");
    assert!(!w.at("F/X.xnote").exists(), "the old place is gone");
    let stashed = std::fs::read_dir(w.hist_dir(&w.at("G/X.xnote"))).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".xnote"));
    assert!(stashed, "the dropped file is kept in the history");
}

#[test]
fn even_an_unchanged_move_here_wins_over_an_edit_at_the_old_place() {
    // A move counts, an edit does not: the edit made at the old place is merged into the new one.
    let w = World::new("unchanged");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    w.open_here("F/X.xnote");
    w.move_here("F/X.xnote", "G/X.xnote");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 500.0)]));
    let env = w.env(&never);
    assert_eq!(decide(&w.at("F/X.xnote"), &w.at("G/X.xnote"), &env), Verdict::Merge { keep: w.at("G/X.xnote"), drop: w.at("F/X.xnote") });
    resolve(&w.at("G/X.xnote"), &w.at("F/X.xnote"), &env).unwrap();
    assert_eq!(strokes_in(&w.at("G/X.xnote")), 2);
}

#[test]
fn moved_elsewhere_and_edited_on_both_merges_into_where_the_other_device_moved_it() {
    let w = World::new("there");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    w.open_here("F/X.xnote");
    // Edited here at F; the other device moved it to G and edited it there.
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 500.0)]));
    w.write("G/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 300.0)]));
    let env = w.env(&never);
    assert_eq!(decide(&w.at("G/X.xnote"), &w.at("F/X.xnote"), &env), Verdict::Merge { keep: w.at("G/X.xnote"), drop: w.at("F/X.xnote") });
    resolve(&w.at("G/X.xnote"), &w.at("F/X.xnote"), &env).unwrap();
    assert_eq!(strokes_in(&w.at("G/X.xnote")), 3);
    assert!(!w.at("F/X.xnote").exists());
    let h = History::at(w.hist_dir(&w.at("G/X.xnote")));
    assert_eq!(h.places().last().map(|p| p.0.clone()), Some(w.at("G/X.xnote")), "the history went along");
}

#[test]
fn a_copy_only_one_side_changed_is_left_alone() {
    // Could be a copy made on purpose (in a file manager): nothing happens. The device that made
    // the move, if any, settles it.
    let w = World::new("copy");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    w.open_here("F/X.xnote");
    w.write("G/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 500.0)]));
    assert_eq!(decide(&w.at("F/X.xnote"), &w.at("G/X.xnote"), &w.env(&never)), Verdict::Leave);
}

#[test]
fn two_copies_both_edited_here_are_asked_about() {
    let w = World::new("ask");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    w.open_here("F/X.xnote");
    w.write("G/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    w.open_here("G/X.xnote");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 500.0)]));
    w.write("G/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 300.0)]));
    let v = decide(&w.at("F/X.xnote"), &w.at("G/X.xnote"), &w.env(&never));
    assert!(matches!(v, Verdict::Ask { .. }), "{v:?} {:?}", std::fs::read_dir(&w.hist).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());
}

#[test]
fn notes_without_a_shared_past_are_left_alone() {
    // Same created time, but this machine knows neither: nothing to merge from.
    let w = World::new("strangers");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 500.0)]));
    w.write("G/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 300.0)]));
    assert_eq!(decide(&w.at("F/X.xnote"), &w.at("G/X.xnote"), &w.env(&never)), Verdict::Leave);
}

#[test]
fn moved_on_both_devices_the_later_move_wins() {
    let make = |name: &str| {
        let w = World::new(name);
        w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
        w.open_here("F/X.xnote");
        w.move_here("F/X.xnote", "G/X.xnote");
        w.write("G/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 300.0)]));
        w.write("K/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 500.0)]));
        w
    };
    // K arrived here long after this machine's move to G: the other move was later.
    let w = make("later");
    let late = |_: &Path| u64::MAX / 2;
    assert_eq!(decide(&w.at("G/X.xnote"), &w.at("K/X.xnote"), &w.env(&late)), Verdict::Merge { keep: w.at("K/X.xnote"), drop: w.at("G/X.xnote") });
    // K was there before this machine moved the note to G: this move was later.
    let w = make("earlier");
    assert_eq!(decide(&w.at("G/X.xnote"), &w.at("K/X.xnote"), &w.env(&never)), Verdict::Merge { keep: w.at("G/X.xnote"), drop: w.at("K/X.xnote") });
}

#[test]
fn the_vault_scan_pairs_notes_by_their_created_time_and_skips_kept_and_busy_ones() {
    let w = World::new("scan");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    w.open_here("F/X.xnote");
    w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 500.0)]));
    w.write("G/X.xnote", &note(CREATED, &[(100.0, 100.0), (100.0, 300.0)]));
    w.write("G/Other.xnote", &note("2026-04-01T09:00:00Z", &[(100.0, 100.0)]));
    let notes = onecoat_viewer::library::scan(&w.root);
    let mut all = vec![];
    fn walk(l: &onecoat_viewer::library::Folder, out: &mut Vec<onecoat_viewer::library::NoteRef>) {
        out.extend(l.notes.iter().cloned());
        for f in &l.children {
            walk(f, out);
        }
    }
    walk(&notes, &mut all);
    let env = w.env(&never);
    let found = scan(&all, &env, &Kept::default());
    assert_eq!(found, [Verdict::Merge { keep: w.at("G/X.xnote"), drop: w.at("F/X.xnote") }]);
    // A file still arriving is left for later.
    let busy = Env { settled: &|p: &Path| !p.ends_with("G/X.xnote"), ..w.env(&never) };
    assert!(scan(&all, &busy, &Kept::default()).is_empty());
    assert!(waiting(&all, &busy), "looked at again once it has settled");
    assert!(!waiting(&all, &env));
    // A pair the user chose to keep both of is not asked or merged again.
    let mut kept = Kept::default();
    kept.add(&w.at("F/X.xnote"), &w.at("G/X.xnote"));
    assert!(scan(&all, &env, &kept).is_empty());
    let json = kept.to_json();
    assert!(Kept::from_json(&json).contains(&w.at("G/X.xnote"), &w.at("F/X.xnote")), "either order, kept in a file");
}

#[test]
fn a_note_copied_by_onecoat_gets_its_own_created_time() {
    let w = World::new("copytime");
    let p = w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    let c = onecoat_viewer::files::copy_note(&p, &w.at("G")).unwrap();
    let created = |p: &Path| Doc::from_bytes(&std::fs::read(p).unwrap()).unwrap().manifest["created"].clone();
    assert_eq!(created(&p), json!(CREATED));
    assert_ne!(created(&c), json!(CREATED), "a copy is a note of its own, never a twin");
    assert_eq!(strokes_in(&c), 1);
}

#[test]
fn a_file_is_settled_a_while_after_its_last_change() {
    assert!(!settled(10_000, 10_000 + SETTLE_MS - 1));
    assert!(settled(10_000, 10_000 + SETTLE_MS));
    assert!(!settled(10_000, 5_000), "a change from the future (clock skew) is not settled");
}

#[test]
fn this_machine_knows_when_a_file_arrived() {
    let w = World::new("arrived");
    let p = w.write("F/X.xnote", &note(CREATED, &[(100.0, 100.0)]));
    let t = onecoat_viewer::platform::arrived_ms(&p).unwrap();
    let now = onecoat_viewer::sync::history::now_ms();
    assert!(t <= now + 1000 && t + 60_000 > now, "{t} {now}");
    assert!(onecoat_viewer::platform::arrived_ms(&w.at("F/none.xnote")).is_none());
}
