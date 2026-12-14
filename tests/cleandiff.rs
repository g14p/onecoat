//! A clean diff (md/sync_concept.md §11): what OneCoat writes differs from what it read only where
//! the note changed, so a sync client, git or the phone sees just the edit; and a merge whose
//! result is the file as it is writes nothing.

use std::io::{Read, Write};

use onecoat_viewer::doc::Doc;
use onecoat_viewer::ops::Op;
use onecoat_viewer::sync::{History, MemoryStore, Mode, Outcome, Session};
use serde_json::json;

/// A manifest as the phone writes it: its own key order, not sorted.
const PHONE: &str = r#"{"version":1,"format":"xnote","writer":67,"pages":[{"width":1240,"height":1754,"pdf_page":null,"items":[{"kind":"stroke","tool":"pen","config":{"rgba":[0,0,0,255],"base_width":3.0},"samples":[[100.5,100.25,0.5],[140.0,112.0,0.6]]}]}],"bookmarks":[]}"#;

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (n, b) in files {
        z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn unzip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut a = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..a.len())
        .map(|i| {
            let mut f = a.by_index(i).unwrap();
            let mut b = vec![];
            f.read_to_end(&mut b).unwrap();
            (f.name().to_string(), b)
        })
        .collect()
}

fn phone_note() -> Vec<u8> {
    zip(&[("assets/image-1.png", b"png bytes"), ("flow.xml", b"<office:document-content/>"), ("manifest.json", PHONE.as_bytes())])
}

fn open(bytes: Vec<u8>) -> (Session, MemoryStore) {
    let store = MemoryStore::new(bytes);
    (Session::open_with(Box::new(store.clone()), History::memory(), Mode::Smart).unwrap(), store)
}

fn manifest(bytes: &[u8]) -> String {
    let m = unzip(bytes).into_iter().find(|(n, _)| n == "manifest.json").unwrap().1;
    String::from_utf8(m).unwrap()
}

#[test]
fn an_added_stroke_is_the_only_change_in_the_manifest() {
    let (mut s, store) = open(phone_note());
    let it = json!({"kind": "stroke", "tool": "pen", "config": {"rgba": [0, 0, 0, 255], "base_width": 3.0}, "samples": [[5.0, 6.0, 0.5]]});
    s.edit(vec![Op::Add { page: 0, at: 1, item: it.clone() }]).unwrap();
    assert_eq!(s.save(), Outcome::Saved);
    let want = PHONE.replace("0.6]]}]}]", &format!("0.6]]}},{}]}}]", serde_json::to_string(&it).unwrap()));
    assert_eq!(manifest(&store.bytes()), want, "key order, numbers and the rest as the phone wrote them");
}

#[test]
fn the_other_files_keep_their_bytes() {
    let (mut s, store) = open(phone_note());
    let it = json!({"kind": "stroke", "samples": [[5.0, 6.0, 0.5]]});
    s.edit(vec![Op::Add { page: 0, at: 1, item: it }]).unwrap();
    assert_eq!(s.save(), Outcome::Saved);
    let files = unzip(&store.bytes());
    let get = |n: &str| files.iter().find(|(m, _)| m == n).map(|(_, b)| b.clone());
    // The image is not used by any item here, so it is left out as before; the flow is kept.
    assert_eq!(get("flow.xml").as_deref(), Some(&b"<office:document-content/>"[..]));
}

#[test]
fn opening_and_saving_without_a_change_writes_nothing() {
    let (mut s, store) = open(phone_note());
    let before = store.bytes();
    assert_ne!(s.save(), Outcome::Saved);
    assert_eq!(store.bytes(), before);
}

#[test]
fn a_merge_that_ends_with_the_file_as_it_is_writes_nothing() {
    let (mut s, store) = open(phone_note());
    let it = json!({"kind": "stroke", "samples": [[5.0, 6.0, 0.5]]});
    s.edit(vec![Op::Add { page: 0, at: 1, item: it.clone() }]).unwrap();
    // The phone made the very same stroke meanwhile (e.g. this edit came back through sync).
    let mut d = Doc::from_bytes(&store.bytes()).unwrap();
    d.items_mut(0).unwrap().push(it);
    let theirs = d.to_bytes().unwrap();
    store.set(theirs.clone());
    s.save();
    assert_eq!(store.bytes(), theirs, "nothing to add: the file is left alone");
    assert!(!s.dirty());
}

#[test]
fn a_canvas_keeps_its_items_where_they_were() {
    let canvas = r#"{"format":"xcanvas","version":1,"items":[{"kind":"stroke","samples":[[1.5,2.0,0.5]]}],"viewport":{"x":0.0,"y":0.0,"zoom":1.0}}"#;
    let (mut s, store) = open(zip(&[("manifest.json", canvas.as_bytes())]));
    let it = json!({"kind": "stroke", "samples": [[5.0, 6.0, 0.5]]});
    s.edit(vec![Op::Add { page: 0, at: 1, item: it }]).unwrap();
    assert_eq!(s.save(), Outcome::Saved);
    let want = canvas.replace("0.5]]}]", "0.5]]},{\"kind\":\"stroke\",\"samples\":[[5.0,6.0,0.5]]}]");
    assert_eq!(manifest(&store.bytes()), want);
}

#[test]
fn a_merged_note_keeps_the_phones_field_order() {
    let (mut s, store) = open(phone_note());
    s.edit(vec![Op::Add { page: 0, at: 1, item: json!({"kind": "stroke", "samples": [[5.0, 6.0, 0.5]]}) }]).unwrap();
    // The phone adds a stroke of its own, writing in its order.
    let other = PHONE.replace("0.6]]}]}]", "0.6]]},{\"kind\":\"stroke\",\"samples\":[[9.0,9.0,0.5]]}]}]");
    store.set(zip(&[("assets/image-1.png", b"png bytes"), ("flow.xml", b"<office:document-content/>"), ("manifest.json", other.as_bytes())]));
    assert!(matches!(s.save(), Outcome::Merged(0)));
    let m = manifest(&store.bytes());
    assert!(m.starts_with(r#"{"version":1,"format":"xnote","writer":67,"pages":[{"width":1240,"height":1754,"pdf_page":null,"items":[{"kind":"stroke","tool":"pen","config":{"rgba":[0,0,0,255],"base_width":3.0}"#), "{m}");
    assert!(m.ends_with(r#""bookmarks":[]}"#), "{m}");
}

#[test]
fn an_item_changed_on_both_devices_keeps_its_field_order() {
    let (mut s, store) = open(phone_note());
    // Here: thicker; on the phone: red. Merged into one item.
    let old = s.doc().items(0)[0].clone();
    let mut new = old.clone();
    new["config"]["base_width"] = json!(5.0);
    s.edit(vec![Op::Replace { page: 0, at: 0, old, new }]).unwrap();
    let other = PHONE.replace("[0,0,0,255]", "[220,0,0,255]");
    store.set(zip(&[("assets/image-1.png", b"png bytes"), ("flow.xml", b"<office:document-content/>"), ("manifest.json", other.as_bytes())]));
    assert!(matches!(s.save(), Outcome::Merged(0)));
    let m = manifest(&store.bytes());
    assert!(m.contains(r#"{"kind":"stroke","tool":"pen","config":{"rgba":[220,0,0,255],"base_width":5.0},"samples":[[100.5,100.25,0.5],[140.0,112.0,0.6]]}"#), "{m}");
}
