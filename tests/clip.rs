//! Copy, cut, paste and drag of selected items from one page to another and from one note to
//! another (INTENTIONS 141).

use onecoat_viewer::clip::{move_to_page_ops, Clip};
use onecoat_viewer::doc::{bbox, kind, Doc};
use onecoat_viewer::ops::{apply_all, blank_page, Op};
use serde_json::Value;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// basic.xnote (stroke, stroke, text, shape, image on page 1) with a blank second page.
fn two_pages() -> Doc {
    let mut d = Doc::from_bytes(&std::fs::read(format!("{FIX}/basic.xnote")).unwrap()).unwrap();
    let page = blank_page(d.pages().first());
    apply_all(&mut d, &[Op::AddPage { at: 1, page }]).unwrap();
    d
}

fn centre(b: [f64; 4]) -> [f64; 2] {
    [b[0] + b[2] / 2.0, b[1] + b[3] / 2.0]
}

#[test]
fn copied_items_paste_onto_another_page_centred_where_asked_and_selected() {
    let mut d = two_pages();
    let clip = Clip::take(&d, 0, &[0, 2, 4]);
    assert_eq!(clip.items.len(), 3);
    assert_eq!(clip.assets.len(), 1, "the picture's bytes come along");
    let (ops, new) = clip.paste_ops(&d, 1, [500.0, 600.0]);
    let before = d.items(0).to_vec();
    apply_all(&mut d, &ops).unwrap();
    assert_eq!(d.items(0), &before[..], "the copy leaves the original alone");
    assert_eq!(new, vec![0, 1, 2]);
    assert_eq!(d.items(1).iter().map(kind).collect::<Vec<_>>(), ["stroke", "text", "image"], "order kept");
    let b = onecoat_viewer::clip::bounds(d.items(1)).unwrap();
    let c = centre(b);
    assert!((c[0] - 500.0).abs() < 1e-6 && (c[1] - 600.0).abs() < 1e-6, "centred at the point: {c:?}");
    // Same shapes: each moved by the same amount.
    let shift = |i: usize, j: usize| {
        let (a, b) = (bbox(&before[i]).unwrap(), bbox(&d.items(1)[j]).unwrap());
        [b[0] - a[0], b[1] - a[1], b[2] - a[2], b[3] - a[3]]
    };
    let s0 = shift(0, 0);
    for (i, j) in [(2, 1), (4, 2)] {
        let s = shift(i, j);
        for k in 0..4 {
            assert!((s[k] - s0[k]).abs() < 1e-6, "item {i}: {s:?} vs {s0:?}");
        }
    }
}

#[test]
fn pasting_into_another_note_brings_the_picture_under_a_name_free_there() {
    let from = two_pages();
    let mut to = two_pages();
    // The other note has an asset of the same name with other bytes: the pasted picture must not
    // show that one.
    let name = from.items(0)[4]["asset"].as_str().unwrap().to_string();
    to.set_entry(&name, Some(std::sync::Arc::new(b"other".to_vec())));
    let clip = Clip::take(&from, 0, &[4]);
    let (ops, new) = clip.paste_ops(&to, 1, [300.0, 300.0]);
    apply_all(&mut to, &ops).unwrap();
    let pasted = &to.items(1)[new[0]];
    let pname = pasted["asset"].as_str().unwrap();
    assert_ne!(pname, name);
    assert_eq!(to.asset(pname).unwrap().as_slice(), from.asset(&name).unwrap().as_slice());
    assert_eq!(to.asset(&name).unwrap().as_slice(), b"other", "the other note's own asset untouched");
}

#[test]
fn pasting_twice_into_the_same_note_shares_the_picture_and_undoes_cleanly() {
    let mut d = two_pages();
    let before = d.clone();
    let clip = Clip::take(&d, 0, &[4]);
    let (ops, _) = clip.paste_ops(&d, 0, [200.0, 200.0]);
    apply_all(&mut d, &ops).unwrap();
    let a = d.items(0).last().unwrap()["asset"].clone();
    assert_eq!(a, before.items(0)[4]["asset"], "same bytes in the same note: the same asset");
    let undo: Vec<_> = ops.iter().rev().map(|o| o.inverse()).collect();
    apply_all(&mut d, &undo).unwrap();
    assert_eq!(d.manifest, before.manifest);
}

#[test]
fn a_pasted_group_is_a_new_group_not_joined_to_the_original() {
    let mut d = two_pages();
    for i in [0, 1] {
        let old = d.items(0)[i].clone();
        let mut new = old.clone();
        new["group"] = Value::from(7);
        apply_all(&mut d, &[Op::Replace { page: 0, at: i, old, new }]).unwrap();
    }
    let clip = Clip::take(&d, 0, &[0, 1]);
    let (ops, new) = clip.paste_ops(&d, 0, [800.0, 800.0]);
    apply_all(&mut d, &ops).unwrap();
    let g: Vec<i64> = new.iter().map(|&i| d.items(0)[i]["group"].as_i64().unwrap()).collect();
    assert_eq!(g[0], g[1], "still grouped together");
    assert_ne!(g[0], 7, "but apart from the original");
}

#[test]
fn dragging_onto_another_page_moves_the_items_there() {
    let mut d = two_pages();
    let before = d.items(0).to_vec();
    let (ops, new) = move_to_page_ops(&d, 0, &[1, 3], 1, 10.0, 300.0);
    apply_all(&mut d, &ops).unwrap();
    assert_eq!(d.items(0).len(), 3);
    assert_eq!(new, vec![0, 1]);
    for (j, i) in [1, 3].into_iter().enumerate() {
        let (a, b) = (bbox(&before[i]).unwrap(), bbox(&d.items(1)[j]).unwrap());
        assert!((b[0] - a[0] - 10.0).abs() < 1e-6 && (b[1] - a[1] - 300.0).abs() < 1e-6);
    }
    let undo: Vec<_> = ops.iter().rev().map(|o| o.inverse()).collect();
    apply_all(&mut d, &undo).unwrap();
    assert_eq!(d.items(0), &before[..]);
    assert!(d.items(1).is_empty());
}

#[test]
fn the_clipboard_text_names_what_was_copied_and_carries_text_boxes() {
    let d = two_pages();
    let strokes = Clip::take(&d, 0, &[0, 1]);
    assert!(strokes.text().contains("2"), "{}", strokes.text());
    let text = Clip::take(&d, 0, &[2]);
    let t = d.items(0)[2]["text"].as_str().unwrap();
    assert!(text.text().contains(t), "a text box's text, for other programs");
    assert!(Clip::take(&d, 0, &[]).items.is_empty());
}

#[test]
fn a_paste_near_a_page_edge_is_moved_onto_the_page() {
    let mut d = two_pages();
    let clip = Clip::take(&d, 0, &[0, 1, 2, 3, 4]);
    let b = clip.bounds().unwrap();
    let (ops, _) = clip.paste_ops(&d, 1, [5.0, 5.0]);
    apply_all(&mut d, &ops).unwrap();
    let p = onecoat_viewer::clip::bounds(d.items(1)).unwrap();
    assert!(p[0] >= 0.0 && p[1] >= 0.0, "{p:?}");
    assert!((p[2] - b[2]).abs() < 1e-6, "same size");
    let (ops, _) = clip.paste_ops(&d, 1, [5000.0, 5000.0]);
    let mut e = d.clone();
    apply_all(&mut e, &ops).unwrap();
    let q = onecoat_viewer::clip::bounds(&e.items(1)[5..]).unwrap();
    let (w, h) = (e.pages()[1]["width"].as_f64().unwrap(), e.pages()[1]["height"].as_f64().unwrap());
    // Stored to the hundredth.
    assert!(q[0] + q[2] <= w + 0.01 && q[1] + q[3] <= h + 0.01, "{q:?}");
}

#[test]
fn items_dropped_onto_another_page_or_note_stay_on_that_page() {
    let mut d = two_pages();
    // Dropped so that they would stick out above page 2's top edge.
    let b = onecoat_viewer::clip::bounds(&d.items(0)[..4]).unwrap();
    let (ops, new) = move_to_page_ops(&d, 0, &[0, 1, 2, 3], 1, 0.0, -b[1] - 40.0);
    apply_all(&mut d, &ops).unwrap();
    let p = onecoat_viewer::clip::bounds(&new.iter().map(|&i| d.items(1)[i].clone()).collect::<Vec<_>>()).unwrap();
    assert!(p[1] >= -0.01, "{p:?}");
    let other = two_pages();
    let clip = Clip::take(&other, 0, &[0, 1, 2, 3]);
    let (ops, _) = clip.paste_shifted(&d, 1, -5000.0, 0.0);
    let mut e = d.clone();
    apply_all(&mut e, &ops).unwrap();
    let q = onecoat_viewer::clip::bounds(&e.items(1)[d.items(1).len()..]).unwrap();
    assert!(q[0] >= -0.01, "{q:?}");
}
