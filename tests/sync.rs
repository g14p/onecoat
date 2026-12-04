//! The sync rule for an open note (src/sync): edits are saved shortly after they are made; when the
//! file changed underneath (another app, another device through the cloud folder), the edits are
//! replayed on top of the new file; only where both sides changed the same thing is the user asked.

use onecoat_viewer::doc::{text_item, translated, Doc};
use onecoat_viewer::ops::Op;
use onecoat_viewer::sync::{Choice, MemoryStore, Outcome, Session};
use serde_json::{json, Value};

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn basic() -> Vec<u8> {
    std::fs::read(format!("{FIX}/basic.xnote")).unwrap()
}

/// A session on an in-memory copy of basic.xnote, and a handle to change "the file" behind its back.
fn session() -> (Session, MemoryStore) {
    let store = MemoryStore::new(basic());
    let s = Session::open(Box::new(store.clone())).unwrap();
    (s, store)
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

fn recolor(it: &Value) -> Value {
    let mut it = it.clone();
    it["config"]["rgba"] = json!([200, 0, 0, 255]);
    it
}

fn move_item(s: &mut Session, i: usize, dx: f64) -> Value {
    let old = s.doc().items(0)[i].clone();
    let new = translated(&old, dx, 0.0);
    s.edit(vec![Op::Replace { page: 0, at: i, old, new: new.clone() }]).unwrap();
    new
}

#[test]
fn edits_are_saved_and_a_quiet_file_is_just_reloaded() {
    let (mut s, store) = session();
    assert_eq!(s.check(), Outcome::Unchanged);
    let moved = move_item(&mut s, 0, 25.0);
    assert!(s.dirty());
    assert_eq!(s.save(), Outcome::Saved);
    assert!(!s.dirty());
    assert_eq!(on_disk(&store).items(0)[0], moved, "written to the file");
    assert_eq!(s.check(), Outcome::Unchanged, "our own save is not someone else's change");
    // Another device adds a text box; with nothing unsaved here the note simply reloads.
    elsewhere(&store, |d| d.items_mut(0).unwrap().push(text_item([0.0, 0.0], 100.0, "from the phone", 13.0, [0, 0, 0, 255])));
    assert_eq!(s.check(), Outcome::Reloaded);
    assert_eq!(s.doc().manifest, on_disk(&store).manifest);
}

#[test]
fn edits_to_different_items_are_rebased_onto_the_new_file() {
    let (mut s, store) = session();
    let moved = move_item(&mut s, 0, 25.0);
    let gone = s.doc().items(0)[3].clone();
    elsewhere(&store, |d| {
        d.items_mut(0).unwrap().remove(3);
        d.items_mut(0).unwrap().insert(0, text_item([5.0, 5.0], 100.0, "phone", 13.0, [0, 0, 0, 255]));
    });
    assert_eq!(s.save(), Outcome::Rebased, "saving notices the change first and replays the edits");
    let d = on_disk(&store);
    assert!(d.items(0).contains(&moved), "my move is in");
    assert!(!d.items(0).contains(&gone), "their deletion is in");
    assert_eq!(d.items(0)[0]["text"], "phone", "their new item is in");
    assert_eq!(d.items(0).len(), 5);
    assert!(s.conflicts().is_empty());
}

#[test]
fn the_same_item_changed_on_both_sides_is_a_conflict_for_the_user() {
    for choice in [Choice::Mine, Choice::Theirs] {
        let (mut s, store) = session();
        let original = s.doc().items(0)[0].clone();
        let mine = move_item(&mut s, 0, 25.0);
        let theirs = recolor(&original);
        elsewhere(&store, |d| d.items_mut(0).unwrap()[0] = theirs.clone());
        assert_eq!(s.check(), Outcome::Conflicts(1));
        let c = &s.conflicts()[0];
        assert_eq!((c.page, c.mine.as_ref(), c.theirs.as_ref()), (0, Some(&mine), Some(&theirs)));
        // Nothing is written over the other side's work while the question is open.
        let before = store.bytes();
        assert_eq!(s.save(), Outcome::Conflicts(1));
        assert_eq!(store.bytes(), before);
        // Other edits go on meanwhile? No: the note waits for the answer.
        assert!(s.edit(vec![]).is_err());
        assert_eq!(s.resolve(&[choice]), Outcome::Saved);
        let items = on_disk(&store).items(0).to_vec();
        let want = if choice == Choice::Mine { &mine } else { &theirs };
        assert_eq!(&items[0], want, "{choice:?}: that version, in the item's place");
        assert_eq!(items.len(), 5, "{choice:?}: never both copies");
        assert!(s.conflicts().is_empty() && !s.dirty());
    }
}

#[test]
fn deleted_here_changed_there_asks_and_deleted_on_both_sides_does_not() {
    let (mut s, store) = session();
    let it = s.doc().items(0)[1].clone();
    s.edit(vec![Op::Remove { page: 0, at: 1, item: it.clone() }]).unwrap();
    elsewhere(&store, |d| d.items_mut(0).unwrap()[1] = recolor(&it));
    assert_eq!(s.check(), Outcome::Conflicts(1));
    assert_eq!(s.conflicts()[0].mine, None, "my side deleted it");
    assert_eq!(s.resolve(&[Choice::Mine]), Outcome::Saved);
    assert_eq!(on_disk(&store).items(0).len(), 4, "deleted after all");

    let (mut s, store) = session();
    let it = s.doc().items(0)[1].clone();
    s.edit(vec![Op::Remove { page: 0, at: 1, item: it.clone() }]).unwrap();
    elsewhere(&store, |d| {
        d.items_mut(0).unwrap().remove(1);
    });
    assert_eq!(s.check(), Outcome::Rebased, "both deleted it: nothing to ask");
}

#[test]
fn an_item_moved_twice_is_one_question_about_where_it_ended() {
    let (mut s, store) = session();
    let original = s.doc().items(0)[0].clone();
    move_item(&mut s, 0, 10.0);
    let last = move_item(&mut s, 0, 10.0);
    elsewhere(&store, |d| d.items_mut(0).unwrap()[0] = recolor(&original));
    assert_eq!(s.check(), Outcome::Conflicts(1));
    assert_eq!(s.conflicts()[0].mine.as_ref(), Some(&last));
}

#[test]
fn an_item_added_to_a_page_that_is_gone_is_asked_about() {
    let (mut s, store) = session();
    let pages = s.doc().page_count();
    // Mine: a second page with a text box on it. Theirs: the old single page only.
    let mut two = Doc::from_bytes(&basic()).unwrap();
    two.manifest["pages"].as_array_mut().unwrap().push(json!({"width": 1240, "height": 1754, "items": []}));
    store.set(two.to_bytes().unwrap());
    assert_eq!(s.check(), Outcome::Reloaded);
    assert_eq!(s.doc().page_count(), pages + 1);
    s.edit(vec![Op::Add { page: pages, at: 0, item: text_item([1.0, 1.0], 100.0, "on page 2", 13.0, [0, 0, 0, 255]) }]).unwrap();
    store.set(basic());
    assert_eq!(s.check(), Outcome::Conflicts(1));
    assert_eq!(s.resolve(&[Choice::Mine]), Outcome::Saved);
    let d = on_disk(&store);
    assert_eq!(d.page_count(), pages);
    assert_eq!(d.items(pages - 1).last().unwrap()["text"], "on page 2", "kept, on the last page there is");
}

#[test]
fn a_half_synced_file_waits_and_loses_nothing() {
    let (mut s, store) = session();
    let moved = move_item(&mut s, 0, 25.0);
    let full = basic();
    store.set(full[..full.len() / 2].to_vec());
    assert!(matches!(s.save(), Outcome::Busy(_)), "not written over a file that is still arriving");
    assert!(s.dirty());
    store.set(full);
    assert_eq!(s.save(), Outcome::Saved, "the same file came back complete: my edit goes on top");
    assert_eq!(on_disk(&store).items(0)[0], moved);
}

#[test]
fn keep_both_saves_mine_as_a_copy_and_takes_theirs() {
    let (mut s, store) = session();
    let original = s.doc().items(0)[0].clone();
    let mine = move_item(&mut s, 0, 25.0);
    elsewhere(&store, |d| d.items_mut(0).unwrap()[0] = recolor(&original));
    assert_eq!(s.check(), Outcome::Conflicts(1));
    let copy = MemoryStore::new(Vec::new());
    assert_eq!(s.keep_both(&mut copy.clone()), Outcome::Reloaded);
    assert_eq!(Doc::from_bytes(&copy.bytes()).unwrap().items(0)[0], mine, "my whole version, in the copy");
    assert_eq!(s.doc().items(0)[0], recolor(&original), "and theirs here");
    assert!(s.conflicts().is_empty() && !s.dirty());
}

#[test]
fn undo_and_redo_are_edits_too() {
    let (mut s, store) = session();
    let original = s.doc().items(0)[0].clone();
    let moved = move_item(&mut s, 0, 25.0);
    s.save();
    assert!(s.undo());
    assert_eq!(s.doc().items(0)[0], original);
    assert_eq!(s.save(), Outcome::Saved);
    assert_eq!(on_disk(&store).items(0)[0], original, "an undo is saved like any edit");
    assert!(s.redo());
    assert_eq!(s.doc().items(0)[0], moved);
    assert!(!s.redo(), "nothing more to redo");
}
