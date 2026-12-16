//! Format versions (md/sync_concept.md §11): a note from a newer xnotes opens read-only, and what
//! OneCoat does not know (manifest fields, files in the bundle, flow.xml elements) survives.

use std::sync::Arc;

use onecoat_viewer::doc::{Doc, Entry};
use onecoat_viewer::ops::Op;
use onecoat_viewer::sync::{History, MemoryStore, Mode, Outcome, Session};
use serde_json::{json, Value};

fn stroke(x: f64, y: f64) -> Value {
    json!({"kind": "stroke", "tool": "pen", "config": {"rgba": [0, 0, 0, 255], "base_width": 3.0},
           "samples": [[x, y, 0.5], [x + 40.0, y + 12.0, 0.6], [x + 90.0, y - 5.0, 0.5]]})
}

fn note(version: i64) -> Doc {
    let mut it = stroke(100.0, 100.0);
    it["wobble"] = json!({"future": true});
    Doc {
        manifest: std::sync::Arc::new(json!({"format": "xnote", "version": version, "writer": 67, "hologram": [1, 2],
            "pages": [{"width": 1240, "height": 1754, "pdf_page": null, "items": [it], "tilt": 3}]})),
        entries: vec![Entry { name: "future/thing.bin".into(), data: Arc::new(vec![1, 2, 3]), stored: true }],
    }
}

fn open(d: &Doc) -> (Session, MemoryStore) {
    let store = MemoryStore::new(d.to_bytes().unwrap());
    (Session::open_with(Box::new(store.clone()), History::memory(), Mode::Smart).unwrap(), store)
}

fn on_disk(store: &MemoryStore) -> Doc {
    Doc::from_bytes(&store.bytes()).unwrap()
}

fn add(s: &mut Session, it: Value) -> Result<(), String> {
    let at = s.doc().items(0).len();
    s.edit(vec![Op::Add { page: 0, at, item: it }])
}

#[test]
fn what_onecoat_does_not_know_survives_an_edit_and_a_merge() {
    let (mut s, store) = open(&note(1));
    assert!(s.read_only().is_none());
    add(&mut s, stroke(300.0, 300.0)).unwrap();
    // Meanwhile another device adds a stroke too: merged, still nothing unknown lost.
    let mut d = on_disk(&store);
    d.items_mut(0).unwrap().push(stroke(500.0, 500.0));
    store.set(d.to_bytes().unwrap());
    assert!(matches!(s.save(), Outcome::Merged(_)));
    let d = on_disk(&store);
    assert_eq!(d.items(0).len(), 3);
    assert_eq!(d.manifest["hologram"], json!([1, 2]));
    assert_eq!(d.manifest["pages"][0]["tilt"], json!(3));
    assert_eq!(d.items(0)[0]["wobble"], json!({"future": true}));
    assert_eq!(d.asset("future/thing.bin").map(|b| b.as_slice()), Some(&[1u8, 2, 3][..]));
}

#[test]
fn a_note_from_a_newer_xnotes_opens_read_only() {
    let (mut s, store) = open(&note(2));
    assert!(s.read_only().is_some());
    let before = store.bytes();
    assert!(add(&mut s, stroke(300.0, 300.0)).is_err());
    assert!(s.edit_flow(Some(Arc::new(b"<x/>".to_vec())), false).is_err());
    assert!(!s.set_bookmark("Most Recent View", 0));
    assert!(!s.dirty());
    assert!(!matches!(s.save(), Outcome::Saved | Outcome::Merged(_)));
    assert!(matches!(s.force_save(), Outcome::Error(_)));
    assert_eq!(store.bytes(), before, "never written");
    // It still follows the file.
    let mut d = on_disk(&store);
    d.items_mut(0).unwrap().push(stroke(500.0, 500.0));
    store.set(d.to_bytes().unwrap());
    assert_eq!(s.check(), Outcome::Reloaded);
    assert_eq!(s.doc().items(0).len(), 2);
}

#[test]
fn a_note_upgraded_elsewhere_is_taken_and_unsaved_edits_go_to_a_copy() {
    let (mut s, store) = open(&note(1));
    add(&mut s, stroke(300.0, 300.0)).unwrap();
    let mut d = on_disk(&store);
    d.manifest_mut()["version"] = json!(2);
    store.set(d.to_bytes().unwrap());
    assert_eq!(s.save(), Outcome::Reloaded);
    assert!(s.read_only().is_some());
    assert_eq!(on_disk(&store).manifest["version"], json!(2), "not merged down");
    let copies = store.siblings();
    assert_eq!(copies.len(), 1);
    assert_eq!(Doc::from_bytes(&copies[0].1.bytes()).unwrap().items(0).len(), 2, "the edit is kept");
}

#[test]
fn a_flow_with_elements_onecoat_does_not_write_is_not_rewritten() {
    let known = br#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="o" xmlns:text="t"><office:body><office:text><text:p>Hi</text:p></office:text></office:body></office:document-content>"#;
    let strange = br#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="o" xmlns:text="t"><office:body><office:text><text:p>Hi<text:bookmark text:name="b"/></text:p><text:sequence-decls/></office:text></office:body></office:document-content>"#;
    assert!(onecoat_viewer::flow::foreign(known).is_empty());
    assert_eq!(onecoat_viewer::flow::foreign(strange), vec!["bookmark".to_string(), "sequence-decls".to_string()]);
    let mut d = note(1);
    d.entries.push(Entry { name: "flow.xml".into(), data: Arc::new(strange.to_vec()), stored: false });
    let (mut s, _) = open(&d);
    assert!(s.read_only().is_none(), "the ink can still be edited");
    assert!(s.flow_locked().is_some());
    assert!(s.edit_flow(Some(Arc::new(known.to_vec())), false).is_err());
    add(&mut s, stroke(300.0, 300.0)).unwrap();
    assert_eq!(s.doc().asset("flow.xml").map(|b| b.as_slice()), Some(&strange[..]));
}
