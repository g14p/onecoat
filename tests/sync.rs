//! The sync session of an open note (src/sync/mod.rs, md/sync_concept.md §3 and §8): smart sync saves
//! on its own and merges what other devices change; manual saving writes only when asked, over
//! whatever the file holds.

use onecoat_viewer::doc::{Doc, Entry};
use onecoat_viewer::ops::{blank_page, Op};
use onecoat_viewer::sync::{Choice, FileStore, History, MemoryStore, Mode, Outcome, Session};
use serde_json::{json, Value};

fn stroke(x: f64, y: f64, rgba: [u8; 4]) -> Value {
    json!({"kind": "stroke", "tool": "pen", "config": {"rgba": rgba, "base_width": 3.0},
           "samples": [[x, y, 0.5], [x + 40.0, y + 12.0, 0.6], [x + 90.0, y - 5.0, 0.5], [x + 130.0, y + 3.0, 0.4]]})
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [220, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 220, 255];

fn page(items: Vec<Value>) -> Value {
    json!({"width": 1240, "height": 1754, "pdf_page": null, "items": items})
}

/// Two pages: three strokes on the first, one on the second.
fn note() -> Doc {
    Doc {
        manifest: std::sync::Arc::new(json!({"format": "xnote", "version": 1, "writer": 67, "pages": [
            page(vec![stroke(100.0, 100.0, BLACK), stroke(100.0, 300.0, BLACK), stroke(100.0, 500.0, BLACK)]),
            page(vec![stroke(100.0, 100.0, BLACK)]),
        ]})),
        entries: vec![],
    }
}

fn session_with(mode: Mode) -> (Session, MemoryStore) {
    let store = MemoryStore::new(note().to_bytes().unwrap());
    let s = Session::open_with(Box::new(store.clone()), History::memory(), mode).unwrap();
    (s, store)
}

fn session() -> (Session, MemoryStore) {
    session_with(Mode::Smart)
}

/// What another device does: read the file, change it, write it.
fn elsewhere(store: &MemoryStore, f: impl FnOnce(&mut Doc)) {
    let mut d = Doc::from_bytes(&store.bytes()).unwrap();
    f(&mut d);
    store.set(d.to_bytes().unwrap());
}

fn on_disk(store: &MemoryStore) -> Doc {
    Doc::from_bytes(&store.bytes()).unwrap()
}

fn recolor(it: &Value, rgba: [u8; 4]) -> Value {
    let mut it = it.clone();
    it["config"]["rgba"] = json!(rgba);
    it
}

fn add(s: &mut Session, page: usize, it: Value) {
    let at = s.doc().items(page).len();
    s.edit(vec![Op::Add { page, at, item: it }]).unwrap();
}

fn set_color(s: &mut Session, page: usize, i: usize, rgba: [u8; 4]) {
    let old = s.doc().items(page)[i].clone();
    let new = recolor(&old, rgba);
    s.edit(vec![Op::Replace { page, at: i, old, new }]).unwrap();
}

fn colors(d: &Doc, page: usize) -> Vec<Value> {
    d.items(page).iter().map(|it| it["config"]["rgba"].clone()).collect()
}

#[test]
fn edits_are_saved_and_a_quiet_file_is_just_reloaded() {
    let (mut s, store) = session();
    assert_eq!(s.check(), Outcome::Unchanged);
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    assert!(s.dirty());
    assert_eq!(s.save(), Outcome::Saved);
    assert!(!s.dirty());
    assert_eq!(on_disk(&store).items(0).len(), 4, "written to the file");
    assert_eq!(s.check(), Outcome::Unchanged, "our own save is not someone else's change");
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    assert_eq!(s.check(), Outcome::Reloaded, "nothing here to merge: the note just follows the file");
    assert_eq!(s.doc().manifest, on_disk(&store).manifest);
    assert!(!s.dirty());
}

#[test]
fn changes_on_both_sides_to_different_items_are_all_kept() {
    let (mut s, store) = session();
    set_color(&mut s, 0, 0, RED);
    add(&mut s, 1, stroke(400.0, 400.0, RED));
    elsewhere(&store, |d| {
        let it = recolor(&d.items(0)[2], BLUE);
        d.items_mut(0).unwrap()[2] = it;
        d.items_mut(0).unwrap().push(stroke(700.0, 700.0, BLUE));
    });
    assert_eq!(s.save(), Outcome::Merged(0));
    assert!(s.conflicts().is_empty());
    let d = on_disk(&store);
    assert_eq!(colors(&d, 0), vec![json!(RED), json!(BLACK), json!(BLUE), json!(BLUE)]);
    assert_eq!(d.items(1).len(), 2);
    assert_eq!(s.doc().manifest, d.manifest, "the merged note is what was saved");
}

#[test]
fn an_item_changed_on_both_sides_is_kept_twice_until_the_user_settles_it() {
    let (mut s, store) = session();
    set_color(&mut s, 0, 1, RED);
    elsewhere(&store, |d| {
        let it = recolor(&d.items(0)[1], BLUE);
        d.items_mut(0).unwrap()[1] = it;
    });
    assert_eq!(s.check(), Outcome::Merged(1));
    let c = s.conflicts()[0].clone();
    assert_eq!((c.page, c.mine["config"]["rgba"].clone(), c.theirs["config"]["rgba"].clone()), (0, json!(RED), json!(BLUE)));
    // Both are on the page, side by side, in one order every device picks alike (§6.3, INTENTIONS 163).
    let c = colors(s.doc(), 0);
    assert!(c == vec![json!(BLACK), json!(RED), json!(BLUE), json!(BLACK)] || c == vec![json!(BLACK), json!(BLUE), json!(RED), json!(BLACK)], "{c:?}");
    // Editing goes on meanwhile.
    add(&mut s, 1, stroke(10.0, 10.0, BLACK));
    // Keeping mine removes theirs; it is an edit like any other, so it can be undone.
    s.settle(0, Choice::Mine).unwrap();
    assert!(s.conflicts().is_empty());
    assert_eq!(colors(s.doc(), 0), vec![json!(BLACK), json!(RED), json!(BLACK)]);
    assert!(s.undo());
    assert_eq!(s.doc().items(0).len(), 4, "theirs is back");
    assert_eq!(s.save(), Outcome::Saved);
    assert_eq!(on_disk(&store).items(1).len(), 2);
}

#[test]
fn settling_with_theirs_or_both() {
    for (choice, expect) in [(Choice::Theirs, vec![json!(BLACK), json!(BLUE), json!(BLACK)]), (Choice::Both, vec![json!(BLACK), json!(RED), json!(BLUE), json!(BLACK)])] {
        let (mut s, store) = session();
        set_color(&mut s, 0, 1, RED);
        elsewhere(&store, |d| {
            let it = recolor(&d.items(0)[1], BLUE);
            d.items_mut(0).unwrap()[1] = it;
        });
        assert_eq!(s.check(), Outcome::Merged(1));
        s.settle(0, choice).unwrap();
        assert!(s.conflicts().is_empty());
        let mut got = colors(s.doc(), 0);
        if choice == Choice::Both && got[1] == json!(BLUE) {
            got.swap(1, 2); // both kept, in the order every device picks alike (INTENTIONS 163)
        }
        assert_eq!(got, expect, "{choice:?}");
    }
    let (mut s, _) = session();
    assert!(s.settle(3, Choice::Mine).is_err());
}

#[test]
fn a_merge_can_be_undone_into_a_copy_of_theirs() {
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    let mine = s.doc().manifest.clone();
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    let theirs = on_disk(&store).manifest;
    assert_eq!(s.save(), Outcome::Merged(0));
    assert!(s.can_undo_merge(), "still possible after the merged note was saved");
    assert_eq!(s.undo_merge(), Outcome::Saved);
    assert_eq!(s.doc().manifest, mine);
    assert_eq!(on_disk(&store).manifest, mine, "the file is mine again");
    let sib = store.siblings();
    assert_eq!(sib.len(), 1);
    assert_eq!(sib[0].0, "other device");
    assert_eq!(Doc::from_bytes(&sib[0].1.bytes()).unwrap().manifest, theirs, "theirs is kept in a copy");
    assert!(!s.can_undo_merge());
    assert!(matches!(s.undo_merge(), Outcome::Error(_)));
}

#[test]
fn a_merge_cannot_be_undone_once_edited_on() {
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    assert_eq!(s.check(), Outcome::Merged(0));
    add(&mut s, 0, stroke(600.0, 950.0, RED));
    assert!(!s.can_undo_merge());
}

#[test]
fn an_old_version_coming_back_does_not_delete_what_was_added_since() {
    // §5: the file is an older version this device wrote (a sync client replaying a stale copy).
    // Merged against the last read version, what was added since would look deleted there; the
    // history finds the old version as the ancestor, so nothing is lost.
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    assert_eq!(s.save(), Outcome::Saved);
    let old = store.bytes();
    add(&mut s, 1, stroke(300.0, 600.0, RED));
    assert_eq!(s.save(), Outcome::Saved);
    store.set(old);
    let out = s.check();
    assert!(matches!(out, Outcome::Merged(0)), "{out:?}");
    assert_eq!(s.doc().items(0).len(), 4);
    assert_eq!(s.doc().items(1).len(), 2, "the newer stroke survives");
    assert_eq!(s.save(), Outcome::Saved);
    assert_eq!(on_disk(&store).items(1).len(), 2);
}

#[test]
fn a_page_inserted_elsewhere_moves_the_undo_steps_along() {
    let (mut s, store) = session();
    add(&mut s, 1, stroke(500.0, 500.0, RED));
    elsewhere(&store, |d| d.pages_mut().insert(0, blank_page(None)));
    assert_eq!(s.check(), Outcome::Merged(0));
    assert_eq!(s.doc().page_count(), 3);
    assert_eq!(s.doc().items(2).len(), 2, "my stroke is on the old second page, now the third");
    assert!(s.undo(), "the step follows its page");
    assert_eq!(s.doc().items(2).len(), 1);
    assert_eq!(s.doc().items(0).len(), 0);
}

#[test]
fn pages_added_and_removed_here_are_edits() {
    let (mut s, store) = session();
    s.edit(vec![Op::AddPage { at: 1, page: blank_page(s.doc().pages().first()) }]).unwrap();
    assert_eq!(s.doc().page_count(), 3);
    assert_eq!(s.touched(), &[0, 1, 2]);
    assert_eq!(s.save(), Outcome::Saved);
    assert_eq!(on_disk(&store).page_count(), 3);
    assert!(s.undo());
    assert_eq!(s.doc().page_count(), 2);
    assert!(s.redo());
    assert_eq!(s.doc().page_count(), 3);
}

#[test]
fn a_half_written_file_waits_and_loses_nothing() {
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    let good = store.bytes();
    store.set(good[..good.len() / 2].to_vec());
    assert!(matches!(s.check(), Outcome::Busy(_)));
    assert!(matches!(s.save(), Outcome::Busy(_)), "not written over a file still arriving");
    assert!(s.dirty());
    assert_eq!(s.doc().items(0).len(), 4);
    store.set(good);
    assert_eq!(s.save(), Outcome::Saved);
}

#[test]
fn a_deleted_file_is_reported_and_can_be_saved_again() {
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    store.delete();
    assert!(!store.exists());
    assert_eq!(s.check(), Outcome::Gone);
    assert!(s.gone());
    assert_eq!(s.save(), Outcome::Gone, "not written back on its own");
    assert!(!store.exists());
    assert_eq!(s.force_save(), Outcome::Saved);
    assert!(store.exists() && !s.gone());
    assert_eq!(on_disk(&store).items(0).len(), 4);
}

#[test]
fn manual_saving_writes_only_when_asked() {
    let (mut s, store) = session_with(Mode::Manual);
    let before = store.bytes();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    assert_eq!(s.save(), Outcome::Unchanged, "save() only checks");
    assert_eq!(store.bytes(), before);
    assert!(s.dirty());
    assert_eq!(s.force_save(), Outcome::Saved);
    assert_eq!(on_disk(&store).items(0).len(), 4);
    // Without unsaved edits a changed file is simply shown.
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    assert_eq!(s.check(), Outcome::Reloaded);
    assert_eq!(s.doc().items(1).len(), 2);
}

#[test]
fn manual_saving_reports_a_changed_file_once_and_merges_nothing() {
    let (mut s, store) = session_with(Mode::Manual);
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    assert_eq!(s.check(), Outcome::ChangedOnDisk);
    assert!(s.changed_on_disk());
    assert_eq!(s.check(), Outcome::Unchanged, "reported once");
    assert_eq!(s.doc().items(1).len(), 1, "theirs is not merged in");
    assert_eq!(s.doc().items(0).len(), 4, "mine stays");
    // Save overwrites theirs …
    assert_eq!(s.force_save(), Outcome::Saved);
    assert_eq!(on_disk(&store).items(1).len(), 1);
    assert!(!s.changed_on_disk());
    // … or Reload throws mine away.
    add(&mut s, 0, stroke(600.0, 1000.0, RED));
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    assert_eq!(s.check(), Outcome::ChangedOnDisk);
    assert_eq!(s.reload(), Outcome::Reloaded);
    assert!(!s.dirty() && !s.can_undo());
    assert_eq!(s.doc().manifest, on_disk(&store).manifest);
}

#[test]
fn switching_to_smart_sync_merges_what_manual_saving_left_aside() {
    let (mut s, store) = session_with(Mode::Manual);
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    assert_eq!(s.check(), Outcome::ChangedOnDisk);
    s.set_mode(Mode::Smart);
    assert_eq!(s.save(), Outcome::Merged(0));
    let d = on_disk(&store);
    assert_eq!((d.items(0).len(), d.items(1).len()), (4, 2));
}

#[test]
fn a_version_merged_in_by_hand_counts_as_unsaved_only_if_it_changes_something() {
    let (mut s, _store) = session();
    let same = note().to_bytes().unwrap();
    s.merge_version(&same);
    assert!(!s.dirty());
    let mut other = note();
    other.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE));
    // Nothing unsaved here: the note simply becomes that version, which the file does not hold yet.
    assert_eq!(s.merge_version(&other.to_bytes().unwrap()), Outcome::Reloaded);
    assert!(s.dirty());
    assert_eq!(s.doc().items(1).len(), 2);
    assert!(matches!(s.merge_version(b"not a zip"), Outcome::Busy(_)));
}

#[test]
fn a_conflict_copy_older_than_the_note_deletes_nothing_it_never_saw() {
    // A conflict copy can come from a version this device never had: say note + X, while the
    // file went note + Y before this device opened it. Merged against note + Y, Y would look
    // erased by the copy; a copy only brings what it adds or changes (INTENTIONS 163).
    let mut opened = note();
    opened.items_mut(1).unwrap().push(stroke(300.0, 600.0, RED));
    let store = MemoryStore::new(opened.to_bytes().unwrap());
    let mut s = Session::open_with(Box::new(store.clone()), History::memory(), Mode::Smart).unwrap();
    let mut copy = note();
    copy.items_mut(1).unwrap().push(stroke(300.0, 900.0, BLUE));
    copy.items_mut(1).unwrap()[0] = recolor(&copy.items(1)[0], BLUE);
    s.merge_copy(&copy.to_bytes().unwrap());
    let d = s.doc();
    assert_eq!(d.items(1).len(), 3, "Y stays, X comes: {:?}", colors(d, 1));
    assert_eq!(colors(d, 1)[0], json!(BLUE), "what the copy changed is taken");
}

fn tempdir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ocv-sync-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn conflict_copies_next_to_the_note_are_merged_in_and_put_away() {
    let dir = tempdir("copies");
    let notes = dir.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    let path = notes.join("Physics.xnote");
    std::fs::write(&path, note().to_bytes().unwrap()).unwrap();
    let mut other = note();
    other.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE));
    let copy = notes.join("Physics (conflicted copy 2026-12-04 093012).xnote");
    std::fs::write(&copy, other.to_bytes().unwrap()).unwrap();
    std::fs::write(notes.join("Physics (conflict 2026-12-04-09-30-12).xnote"), b"still arriving").unwrap();
    std::fs::write(notes.join("Chemistry (conflicted copy 2026-12-04 093012).xnote"), other.to_bytes().unwrap()).unwrap();

    let hist = dir.join("history");
    let mut s = Session::open_with(Box::new(FileStore::new(&path)), History::at(&hist), Mode::Smart).unwrap();
    let merged = s.merge_copies();
    assert_eq!(merged.len(), 1, "{merged:?}");
    assert!(merged[0].contains("conflicted copy"));
    assert_eq!(s.doc().items(1).len(), 2);
    assert!(s.dirty());
    assert!(!copy.exists(), "the copy is moved into the history");
    assert!(notes.join("Physics (conflict 2026-12-04-09-30-12).xnote").exists(), "a copy that is not a note yet stays");
    assert!(notes.join("Chemistry (conflicted copy 2026-12-04 093012).xnote").exists(), "another note's copy stays");
    let stashed: Vec<String> = std::fs::read_dir(&hist).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.contains("conflict-copy")).collect();
    assert_eq!(stashed.len(), 1);
    assert_eq!(s.save(), Outcome::Saved);
    assert_eq!(Doc::from_bytes(&std::fs::read(&path).unwrap()).unwrap().items(1).len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_note_renamed_elsewhere_is_found_by_its_content() {
    let dir = tempdir("moved");
    let path = dir.join("Old name.xnote");
    let bytes = note().to_bytes().unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let hist = dir.join("history");
    let mut s = Session::open_with(Box::new(FileStore::new(&path)), History::at(&hist), Mode::Smart).unwrap();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    let new = dir.join("New name.xnote");
    std::fs::rename(&path, &new).unwrap();
    let mut decoy = note();
    decoy.items_mut(0).unwrap().pop();
    std::fs::write(dir.join("Other.xnote"), decoy.to_bytes().unwrap()).unwrap();
    assert_eq!(s.check(), Outcome::Gone);
    let found = s.find_moved(&[dir.join("Other.xnote"), new.clone()]);
    assert_eq!(found.as_ref(), Some(&new));
    s.moved(Box::new(FileStore::new(&new)));
    assert!(!s.gone());
    assert_eq!(s.save(), Outcome::Saved);
    assert!(!path.exists());
    assert_eq!(Doc::from_bytes(&std::fs::read(&new).unwrap()).unwrap().items(0).len(), 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manual_saving_keeps_the_overwritten_version_in_the_history() {
    let dir = tempdir("overwrite");
    let path = dir.join("Note.xnote");
    std::fs::write(&path, note().to_bytes().unwrap()).unwrap();
    let hist = dir.join("history");
    let mut s = Session::open_with(Box::new(FileStore::new(&path)), History::at(&hist), Mode::Manual).unwrap();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    let mut theirs = note();
    theirs.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE));
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, theirs.to_bytes().unwrap()).unwrap();
    assert_eq!(s.force_save(), Outcome::Saved);
    let kept: Vec<_> = std::fs::read_dir(&hist).unwrap().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().contains("overwritten")).collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(Doc::from_bytes(&std::fs::read(&kept[0]).unwrap()).unwrap().items(1).len(), 2, "theirs, as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pictures_from_both_sides_are_all_kept() {
    // Two devices each add a picture under the same file name: theirs is renamed (§6.5).
    let (mut s, store) = session();
    let img = |name: &str| json!({"kind": "image", "asset": name, "rect": [100, 100, 200, 150], "src": [400, 300]});
    let png = |c: u8| {
        let mut buf = vec![];
        image::RgbaImage::from_pixel(4, 3, image::Rgba([c, 0, 0, 255])).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
        buf
    };
    s.edit(vec![Op::Asset { name: "assets/img-1.png".into(), data: std::sync::Arc::new(png(10)) }, Op::Add { page: 0, at: 3, item: img("assets/img-1.png") }]).unwrap();
    elsewhere(&store, |d| {
        d.entries.push(Entry { name: "assets/img-1.png".into(), data: std::sync::Arc::new(png(200)), stored: true });
        d.items_mut(1).unwrap().push(img("assets/img-1.png"));
    });
    assert_eq!(s.save(), Outcome::Merged(0));
    let d = on_disk(&store);
    let mine = d.items(0)[3]["asset"].as_str().unwrap().to_string();
    let theirs = d.items(1)[1]["asset"].as_str().unwrap().to_string();
    assert_ne!(mine, theirs);
    assert_ne!(d.asset(&mine), d.asset(&theirs), "each picture keeps its own pixels");
}

#[test]
fn flow_typing_joins_into_one_undo_step_and_is_saved_with_the_note() {
    use std::sync::Arc;
    let (mut s, store) = session();
    let flow = |t: &str| Some(Arc::new(t.as_bytes().to_vec()));
    let entry = |d: &Doc| d.asset("flow.xml").map(|b| String::from_utf8_lossy(b).to_string());
    s.edit_flow(flow("a"), false).unwrap();
    s.edit_flow(flow("ab"), true).unwrap();
    s.edit_flow(flow("abc"), true).unwrap();
    assert_eq!(entry(s.doc()).as_deref(), Some("abc"));
    // A stroke between them starts a new step for what is typed after it.
    s.edit(vec![Op::Add { page: 1, at: 1, item: stroke(5.0, 5.0, RED) }]).unwrap();
    s.edit_flow(flow("abcd"), true).unwrap();
    assert!(s.undo());
    assert_eq!(entry(s.doc()).as_deref(), Some("abc"));
    assert!(s.undo(), "the stroke");
    assert!(s.undo(), "all three keystrokes at once");
    assert_eq!(entry(s.doc()), None);
    assert!(s.redo());
    assert_eq!(entry(s.doc()).as_deref(), Some("abc"));
    // Saved into the file with the rest of the note.
    s.save();
    assert_eq!(entry(&on_disk(&store)).as_deref(), Some("abc"));
    // The same text again is no step at all.
    let steps = s.can_undo();
    s.edit_flow(flow("abc"), true).unwrap();
    assert_eq!(s.can_undo(), steps);
}

/// Ink moved with the text is in the same undo step as the text change (INTENTIONS 122).
#[test]
fn ink_moved_with_the_text_undoes_with_it() {
    use std::sync::Arc;
    let (mut s, _store) = session();
    let flow = |t: &str| Some(Arc::new(t.as_bytes().to_vec()));
    s.edit(vec![Op::Add { page: 1, at: 1, item: stroke(5.0, 5.0, RED) }]).unwrap();
    let old = s.doc().items(1)[1].clone();
    let new = onecoat_viewer::doc::translated(&old, 0.0, 29.0);
    s.edit_flow_with(flow("a\nb"), true, vec![Op::Replace { page: 1, at: 1, old: old.clone(), new: new.clone() }]).unwrap();
    assert_eq!(s.doc().items(1)[1], new);
    assert!(s.undo());
    assert_eq!(s.doc().items(1)[1], old, "the stroke is back");
    assert_eq!(s.doc().asset("flow.xml"), None, "and the text too, in one step");
}

/// "Most Recent View" and "Most Recent Edit" (INTENTIONS 128): bookmarks of the format, one of
/// each, set without an undo step, saved, kept through a merge with a phone edit.
#[test]
fn recent_bookmarks_are_set_once_each_saved_and_not_undone() {
    let (mut s, store) = session();
    assert_eq!(s.bookmark("Most Recent View"), None);
    assert!(s.set_bookmark("Most Recent View", 1));
    assert!(!s.set_bookmark("Most Recent View", 1), "unchanged: nothing to save");
    assert!(s.set_bookmark("Most Recent View", 0));
    assert!(s.set_bookmark("Most Recent Edit", 1));
    assert_eq!(s.bookmark("Most Recent View"), Some(0));
    assert_eq!(s.bookmark("Most Recent Edit"), Some(1));
    assert!(!s.can_undo(), "no undo step");
    let marks = s.doc().manifest["bookmarks"].as_array().unwrap().clone();
    assert_eq!(marks.len(), 2, "{marks:?}");
    assert!(matches!(s.save(), Outcome::Saved));
    assert_eq!(on_disk(&store).manifest["bookmarks"].as_array().unwrap().len(), 2);
    // The phone draws on page 0 meanwhile: the bookmarks survive the merge.
    elsewhere(&store, |d| {
        d.manifest_mut()["pages"][0]["items"].as_array_mut().unwrap().push(stroke(5.0, 5.0, [0, 0, 0, 255]));
    });
    assert!(s.set_bookmark("Most Recent View", 1));
    let _ = s.save();
    assert_eq!(s.bookmark("Most Recent View"), Some(1));
    assert_eq!(s.bookmark("Most Recent Edit"), Some(1));
    let v: Vec<_> = on_disk(&store).manifest["bookmarks"].as_array().unwrap().iter().filter(|b| b["label"] == "Most Recent View").cloned().collect();
    assert_eq!(v, vec![json!({"page": 1, "label": "Most Recent View"})]);
}

#[test]
fn own_bookmarks_are_listed_in_order_without_the_recent_ones_and_can_be_removed() {
    let (mut s, store) = session();
    assert!(s.set_bookmark("Most Recent View", 1));
    assert!(s.set_bookmark("Satz", 0));
    assert!(s.set_bookmark("Übung", 1));
    assert_eq!(s.own_bookmarks(), vec![("Satz".to_string(), 0), ("Übung".to_string(), 1)]);
    assert!(s.remove_bookmark("Satz"));
    assert!(!s.remove_bookmark("Satz"), "gone already");
    assert_eq!(s.own_bookmarks(), vec![("Übung".to_string(), 1)]);
    assert_eq!(s.bookmark("Most Recent View"), Some(1));
    let _ = s.save();
    assert_eq!(on_disk(&store).manifest["bookmarks"].as_array().unwrap().len(), 2);
}

#[test]
fn any_edit_marks_its_page_as_most_recent_edit() {
    // Owner: "Most Recent Edit" is where I last changed the note, not only where I last drew.
    let (mut s, _store) = session();
    let it = s.doc().items(0)[0].clone();
    add(&mut s, 1, it);
    assert!(s.mark_edited(0));
    assert_eq!(s.bookmark("Most Recent Edit"), Some(1), "the page the edit changed");
    // A new page touches all pages after it: the page in view wins when it is among them.
    s.edit(vec![Op::AddPage { at: 1, page: blank_page(s.doc().pages().first()) }]).unwrap();
    assert_eq!(s.bookmark("Most Recent Edit"), Some(2), "moved down with its page");
    assert!(s.mark_edited(0));
    assert_eq!(s.bookmark("Most Recent Edit"), Some(0));
    // An edit without pages of its own (the text flow): the page in view.
    assert!(s.mark_edited_in_view(1));
    assert_eq!(s.bookmark("Most Recent Edit"), Some(1));
    assert!(!s.mark_edited_in_view(1), "unchanged");
}

// ------------------------------------------------ saving in the background (INTENTIONS 176)

/// A save started now and finished later: the zipping runs off the window's thread.
fn save_in_background(s: &mut Session) -> Outcome {
    let job = match s.begin_save() {
        Ok(job) => job,
        Err(outcome) => return outcome,
    };
    let done = std::thread::spawn(move || job.run()).join().unwrap();
    s.finish_save(done)
}

#[test]
fn a_save_in_the_background_writes_what_a_save_writes() {
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    assert_eq!(save_in_background(&mut s), Outcome::Saved);
    assert!(!s.dirty());
    assert_eq!(on_disk(&store).items(0).len(), 4);
    let (mut t, store2) = session();
    add(&mut t, 0, stroke(500.0, 900.0, RED));
    assert_eq!(t.save(), Outcome::Saved);
    assert_eq!(store.bytes(), store2.bytes());
    // Nothing more to write, and the file is as written.
    assert_eq!(s.check(), Outcome::Unchanged);
    assert!(matches!(s.begin_save(), Err(Outcome::Unchanged)));
}

#[test]
fn an_edit_made_while_saving_is_still_unsaved_and_written_next() {
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    let job = s.begin_save().ok().unwrap();
    add(&mut s, 1, stroke(500.0, 900.0, BLUE));
    assert_eq!(s.finish_save(job.run()), Outcome::Saved);
    assert_eq!(on_disk(&store).items(0).len(), 4);
    assert_eq!(on_disk(&store).items(1).len(), 1, "the file holds what was there when the save began");
    assert!(s.dirty(), "the edit made meanwhile is not saved yet");
    assert_eq!(s.save(), Outcome::Saved);
    assert_eq!(on_disk(&store).items(1).len(), 2);
    assert!(!s.dirty());
}

#[test]
fn a_file_changed_while_saving_is_not_overwritten_but_merged_next() {
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    let job = s.begin_save().ok().unwrap();
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    let theirs = store.bytes();
    assert_eq!(s.finish_save(job.run()), Outcome::Unchanged);
    assert_eq!(store.bytes(), theirs, "the other device's version is kept");
    assert!(s.dirty());
    assert!(matches!(s.save(), Outcome::Merged(_)));
    let d = on_disk(&store);
    assert_eq!((d.items(0).len(), d.items(1).len()), (4, 2), "both changes are in the file");
}

#[test]
fn a_merge_while_saving_throws_the_save_away() {
    let (mut s, store) = session();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    let job = s.begin_save().ok().unwrap();
    elsewhere(&store, |d| d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE)));
    assert!(matches!(s.check(), Outcome::Merged(_)));
    let merged = store.bytes();
    assert_eq!(s.finish_save(job.run()), Outcome::Unchanged);
    assert!(s.dirty());
    assert_eq!(store.bytes(), merged);
    assert_eq!(s.save(), Outcome::Saved);
    let d = on_disk(&store);
    assert_eq!((d.items(0).len(), d.items(1).len()), (4, 2));
}

#[test]
fn a_canvas_saved_in_the_background_stays_a_canvas() {
    let canvas = json!({"format": "xcanvas", "version": 1, "items": [stroke(10.0, 10.0, BLACK)]});
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut z, canvas.to_string().as_bytes()).unwrap();
    let store = MemoryStore::new(z.finish().unwrap().into_inner());
    let mut s = Session::open_with(Box::new(store.clone()), History::memory(), Mode::Smart).unwrap();
    add(&mut s, 0, stroke(50.0, 50.0, RED));
    assert_eq!(save_in_background(&mut s), Outcome::Saved);
    let d = on_disk(&store);
    assert!(d.is_canvas());
    assert_eq!(d.items(0).len(), 2);
    assert_eq!(s.check(), Outcome::Unchanged);
    assert!(!s.dirty());
}

#[test]
fn manual_saving_and_read_only_notes_start_no_background_save() {
    let (mut s, _) = session_with(Mode::Manual);
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    assert!(s.begin_save().is_err());
}

#[test]
fn a_save_thrown_away_leaves_no_file_behind() {
    let dir = tempdir("bg-save");
    let path = dir.join("n.xnote");
    std::fs::write(&path, note().to_bytes().unwrap()).unwrap();
    let mut s = Session::open_with(Box::new(FileStore::new(&path)), History::memory(), Mode::Smart).unwrap();
    add(&mut s, 0, stroke(500.0, 900.0, RED));
    let job = s.begin_save().ok().unwrap();
    let mut d = Doc::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
    d.items_mut(1).unwrap().push(stroke(300.0, 300.0, BLUE));
    let theirs = d.to_bytes().unwrap();
    std::fs::write(&path, &theirs).unwrap();
    assert_eq!(s.finish_save(job.run()), Outcome::Unchanged);
    assert_eq!(std::fs::read(&path).unwrap(), theirs);
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, vec![std::ffi::OsString::from("n.xnote")], "no hidden file is left behind");
    assert!(matches!(s.save(), Outcome::Merged(_)));
    let d = Doc::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!((d.items(0).len(), d.items(1).len()), (4, 2));
}

/// Versions handed to the history one after another are all kept, in order, although each is
/// written on its own thread and the caller never waits for the one before (INTENTIONS 176).
#[test]
fn versions_recorded_quickly_one_after_another_are_all_kept_in_order() {
    use onecoat_viewer::sync::merge::Base;
    let dir = tempdir("history-chain");
    let mut h = History::at(&dir);
    for i in 0..4u64 {
        let base = Base { manifest: std::sync::Arc::new(serde_json::json!({"n": i})), entries: Default::default() };
        h.record_base(base, 1_000_000 + i);
    }
    let got: Vec<serde_json::Value> = h.versions(10).into_iter().map(|(_, b)| b.manifest["n"].clone()).collect();
    assert_eq!(got, vec![serde_json::json!(3), serde_json::json!(2), serde_json::json!(1), serde_json::json!(0)]);
}
