//! Editing a note: reading it into a document that keeps everything it does not understand,
//! changing it with operations that can be undone and replayed, and writing it back the way the
//! xnotes app writes it (stored assets first, manifest.json last).

use onecoat_viewer::doc::{bbox, image_item, text_item, translated, Doc};
use onecoat_viewer::note::{Item, Note};
use onecoat_viewer::ops::Op;
use serde_json::json;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn doc(name: &str) -> Doc {
    Doc::from_bytes(&std::fs::read(format!("{FIX}/{name}")).unwrap()).unwrap()
}

#[test]
fn a_round_trip_keeps_the_note_as_it_was() {
    for name in ["basic.xnote", "pdf.xnote"] {
        let d = doc(name);
        let bytes = d.to_bytes().unwrap();
        let back = Doc::from_bytes(&bytes).unwrap();
        assert_eq!(back.manifest, d.manifest, "{name}: the manifest, unknown fields included");
        let before = Note::from_bytes(&std::fs::read(format!("{FIX}/{name}")).unwrap()).unwrap();
        let after = Note::from_bytes(&bytes).unwrap();
        assert_eq!(before.pages, after.pages, "{name}: draws the same");
        assert_eq!(before.pdf, after.pdf, "{name}: same PDF");
        // The ZIP layout xnotes expects: manifest.json is the last entry.
        let z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let names: Vec<_> = (0..z.len()).map(|i| z.name_for_index(i).unwrap().to_string()).collect();
        assert_eq!(names.last().map(String::as_str), Some("manifest.json"), "{names:?}");
    }
}

#[test]
fn the_document_draws_like_the_file() {
    let d = doc("basic.xnote");
    let n = d.note();
    let f = Note::from_bytes(&std::fs::read(format!("{FIX}/basic.xnote")).unwrap()).unwrap();
    assert_eq!(n.pages, f.pages);
}

#[test]
fn operations_change_the_page_and_undo_exactly() {
    let mut d = doc("basic.xnote");
    let before = d.manifest.clone();
    let n = d.items(0).len();
    let t = text_item([100.0, 120.0], 400.0, "Hello", 13.0, [0, 0, 0, 255]);
    let first = d.items(0)[0].clone();
    let moved = translated(&first, 10.0, -5.0);
    let ops = vec![
        Op::Add { page: 0, at: n, item: t.clone() },
        Op::Replace { page: 0, at: 0, old: first.clone(), new: moved.clone() },
        Op::Remove { page: 0, at: 1, item: d.items(0)[1].clone() },
    ];
    for op in &ops {
        op.apply(&mut d).unwrap();
    }
    assert_eq!(d.items(0).len(), n, "one added, one removed");
    assert_eq!(d.items(0)[0], moved);
    assert_eq!(d.items(0).last().unwrap(), &t);
    for op in ops.iter().rev() {
        op.inverse().apply(&mut d).unwrap();
    }
    assert_eq!(d.manifest, before, "undoing in reverse gives back the very same note");
}

#[test]
fn an_operation_finds_its_item_even_if_it_moved_in_the_list() {
    let mut d = doc("basic.xnote");
    let item = d.items(0)[2].clone();
    // Someone else put an item in front of it.
    Op::Add { page: 0, at: 0, item: text_item([0.0, 0.0], 50.0, "x", 10.0, [0, 0, 0, 255]) }.apply(&mut d).unwrap();
    Op::Remove { page: 0, at: 2, item: item.clone() }.apply(&mut d).unwrap();
    assert!(!d.items(0).contains(&item));
    // An item that is not there at all is a miss, not a wrong deletion.
    assert!(Op::Remove { page: 0, at: 0, item: json!({"kind": "text", "text": "never there"}) }.apply(&mut d).is_err());
    assert!(Op::Add { page: 99, at: 0, item: json!({}) }.apply(&mut d).is_err(), "no such page");
}

#[test]
fn moving_shifts_every_kind_of_item() {
    let cases = [
        json!({"kind": "stroke", "samples": [[1, 2, 0.5], [3, 4, 0.5]]}),
        json!({"kind": "text", "pos": [10, 20], "width": 100, "text": "a"}),
        json!({"kind": "image", "asset": "a.png", "rect": [5, 6, 50, 60]}),
        json!({"kind": "shape", "shape": "rectangle", "start": [0, 0], "end": [10, 10]}),
        json!({"kind": "tape", "points": [[0, 0], [10, 0]]}),
    ];
    for it in cases {
        let b = bbox(&it).unwrap();
        let m = bbox(&translated(&it, 7.0, -3.0)).unwrap();
        assert_eq!([m[0] - b[0], m[1] - b[1], m[2] - b[2], m[3] - b[3]], [7.0, -3.0, 0.0, 0.0], "{it}");
    }
}

#[test]
fn pasted_images_and_text_are_items_xnotes_reads() {
    let mut d = doc("basic.xnote");
    let png = {
        let mut buf = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(4, 3, image::Rgba([255, 0, 0, 255])).write_to(&mut buf, image::ImageFormat::Png).unwrap();
        buf.into_inner()
    };
    let name = d.add_asset("png", png.clone());
    assert!(name.starts_with("assets/image-") && name.ends_with(".png"), "{name}");
    let other = d.add_asset("png", png.clone());
    assert_ne!(name, other, "names never clash, not even with another device's");
    let img = image_item(&name, [100.0, 100.0, 400.0, 300.0], 4, 3);
    let n = d.items(0).len();
    Op::Add { page: 0, at: n, item: img }.apply(&mut d).unwrap();
    Op::Add { page: 0, at: n + 1, item: text_item([10.0, 10.0], 300.0, "Hi\nthere", 13.0, [0, 0, 0, 255]) }.apply(&mut d).unwrap();
    let back = Note::from_bytes(&d.to_bytes().unwrap()).unwrap();
    let items = &back.pages[0].items;
    match &items[n] {
        Item::Image(i) => {
            assert_eq!(i.rect, [100.0, 100.0, 400.0, 300.0]);
            assert_eq!(back.assets.get(&i.asset).map(|a| a.len()), Some(png.len()));
        }
        other => panic!("{other:?}"),
    }
    match &items[n + 1] {
        Item::Text(t) => {
            assert_eq!(t.text, "Hi\nthere");
            assert_eq!(t.rgba, [0, 0, 0, 255]);
            assert_eq!(t.face, "sans");
        }
        other => panic!("{other:?}"),
    }
    // The unused second copy is not written.
    assert!(!back.assets.contains_key(&other));
}

/// A save takes a snapshot on the UI thread and writes it on another (INTENTIONS 176). Taking it
/// copies nothing: the manifest is shared until the note is edited, and an edit made then leaves
/// the snapshot as it was.
#[test]
fn a_snapshot_shares_the_manifest_and_an_edit_after_it_leaves_it_as_it_was() {
    let mut d = doc("basic.xnote");
    let before = d.clone();
    let snap = d.snapshot().unwrap();
    assert_eq!(std::sync::Arc::strong_count(&d.manifest), 3, "the note, its clone and the snapshot share one manifest");
    let t = text_item([100.0, 120.0], 400.0, "Later", 13.0, [0, 0, 0, 255]);
    Op::Add { page: 0, at: 0, item: t }.apply(&mut d).unwrap();
    assert_eq!(std::sync::Arc::strong_count(&d.manifest), 1, "the edit got its own copy");
    let written = Doc::from_bytes(&snap.zip().unwrap()).unwrap();
    assert_eq!(written.manifest, before.manifest, "the snapshot is the note before the edit");
    assert_ne!(d.manifest, before.manifest);
}
