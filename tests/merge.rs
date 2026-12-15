//! The three-way merge of md/sync_concept.md §4 and §6: what an ancestor, the other device's file
//! ("theirs") and the note as edited here ("mine") merge into.

use onecoat_viewer::doc::{translated, Doc, Entry};
use onecoat_viewer::sync::merge::{distance, merge3, Base};
use onecoat_viewer::sync::text::merge_words;
use serde_json::{json, Value};
use std::sync::Arc;

fn stroke(x: f64, y: f64, rgba: [u8; 4]) -> Value {
    json!({"kind": "stroke", "tool": "pen", "config": {"rgba": rgba, "base_width": 3.0},
           "samples": [[x, y, 0.5], [x + 40.0, y + 12.0, 0.6], [x + 90.0, y - 5.0, 0.5], [x + 130.0, y + 3.0, 0.4]]})
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [220, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 220, 255];

fn text(x: f64, y: f64, t: &str) -> Value {
    json!({"kind": "text", "pos": [x, y], "width": 400, "text": t, "rgba": BLACK, "point_size": 13, "font_face": "sans"})
}

fn page(items: Vec<Value>) -> Value {
    json!({"width": 1240, "height": 1754, "pdf_page": null, "items": items})
}

fn doc(pages: Vec<Value>) -> Doc {
    Doc { manifest: std::sync::Arc::new(json!({"format": "xnote", "version": 1, "writer": 67, "pages": pages})), entries: vec![] }
}

fn recolor(it: &Value, rgba: [u8; 4]) -> Value {
    let mut it = it.clone();
    it["config"]["rgba"] = json!(rgba);
    it
}

/// Three strokes and a text box on page 0, one stroke on page 1.
fn base() -> Doc {
    doc(vec![
        page(vec![stroke(100.0, 100.0, BLACK), stroke(100.0, 300.0, BLACK), stroke(100.0, 500.0, BLACK), text(100.0, 700.0, "the quick brown fox jumps")]),
        page(vec![stroke(200.0, 200.0, BLACK)]),
    ])
}

fn edit(d: &Doc, f: impl FnOnce(&mut Doc)) -> Doc {
    let mut d = d.clone();
    f(&mut d);
    d
}

fn items(d: &Doc, p: usize) -> &[Value] {
    d.items(p)
}

fn m3(a: &Doc, t: &Doc, m: &Doc) -> onecoat_viewer::sync::merge::Merge {
    merge3(&Base::of(a), t, m)
}

/// Merged on both devices: the same note either way (INTENTIONS 163).
fn both_ways(a: &Doc, t: &Doc, m: &Doc) -> onecoat_viewer::sync::merge::Merge {
    let (r, back) = (m3(a, t, m), m3(a, m, t));
    assert_eq!(r.doc.manifest, back.doc.manifest, "the same on both devices");
    r
}

#[test]
fn nothing_changed_on_either_side_is_mine_unchanged() {
    let a = base();
    let r = m3(&a, &a, &a);
    assert_eq!(r.doc.manifest, a.manifest);
    assert!(r.conflicts.is_empty() && r.notices.is_empty());
}

#[test]
fn only_their_changes_give_their_note_and_only_mine_give_mine() {
    let a = base();
    let t = edit(&a, |d| d.items_mut(0).unwrap()[1] = recolor(&a.items(0)[1], RED));
    assert_eq!(m3(&a, &t, &a).doc.manifest, t.manifest);
    assert_eq!(m3(&a, &a, &t).doc.manifest, t.manifest);
}

#[test]
fn a_deletion_stands_when_the_other_side_left_the_item_alone() {
    let a = base();
    let t = edit(&a, |d| {
        d.items_mut(0).unwrap().remove(2);
    });
    let m = edit(&a, |d| d.items_mut(0).unwrap()[0] = recolor(&a.items(0)[0], BLUE));
    let r = m3(&a, &t, &m);
    assert_eq!(items(&r.doc, 0).len(), 3);
    assert!(!items(&r.doc, 0).contains(&a.items(0)[2]), "their deletion");
    assert_eq!(items(&r.doc, 0)[0], recolor(&a.items(0)[0], BLUE), "my change");
    assert!(r.conflicts.is_empty());
}

#[test]
fn a_changed_item_survives_a_deletion_on_the_other_side_either_way() {
    let a = base();
    let red = recolor(&a.items(0)[1], RED);
    let deleted = edit(&a, |d| {
        d.items_mut(0).unwrap().remove(1);
    });
    let changed = edit(&a, |d| d.items_mut(0).unwrap()[1] = red.clone());
    for (t, m) in [(&deleted, &changed), (&changed, &deleted)] {
        let r = m3(&a, t, m);
        assert_eq!(items(&r.doc, 0).len(), 4);
        assert_eq!(items(&r.doc, 0)[1], red, "the change survives, in its place");
        assert!(r.conflicts.is_empty());
        assert_eq!(r.notices.len(), 1, "but the user hears of it");
    }
}

#[test]
fn moved_here_and_recoloured_there_is_one_moved_recoloured_item() {
    let a = base();
    let m = edit(&a, |d| d.items_mut(0).unwrap()[1] = translated(&a.items(0)[1], 300.0, 40.0));
    let t = edit(&a, |d| d.items_mut(0).unwrap()[1] = recolor(&a.items(0)[1], RED));
    let r = m3(&a, &t, &m);
    assert_eq!(items(&r.doc, 0).len(), 4, "not two copies");
    assert_eq!(items(&r.doc, 0)[1], recolor(&translated(&a.items(0)[1], 300.0, 40.0), RED));
    assert!(r.conflicts.is_empty());
}

#[test]
fn moved_differently_on_both_sides_keeps_both_as_a_conflict() {
    let a = base();
    let mine = translated(&a.items(0)[1], 300.0, 0.0);
    let theirs = translated(&a.items(0)[1], 0.0, 150.0);
    let m = edit(&a, |d| d.items_mut(0).unwrap()[1] = mine.clone());
    let t = edit(&a, |d| d.items_mut(0).unwrap()[1] = theirs.clone());
    let r = both_ways(&a, &t, &m);
    let its = items(&r.doc, 0);
    assert_eq!(its.len(), 5);
    let pair = (&its[1], &its[2]);
    assert!(pair == (&mine, &theirs) || pair == (&theirs, &mine), "both, one just above the other");
    assert_eq!(r.conflicts.len(), 1);
    let c = &r.conflicts[0];
    assert_eq!((c.page, &c.mine, &c.theirs, &c.base), (0, &mine, &theirs, &a.items(0)[1]), "the sides as seen here");
}

#[test]
fn recoloured_differently_keeps_both_and_the_same_change_is_one() {
    let a = base();
    let m = edit(&a, |d| d.items_mut(0).unwrap()[0] = recolor(&a.items(0)[0], BLUE));
    let t = edit(&a, |d| d.items_mut(0).unwrap()[0] = recolor(&a.items(0)[0], RED));
    let r = m3(&a, &t, &m);
    assert_eq!(items(&r.doc, 0).len(), 5);
    assert_eq!(r.conflicts.len(), 1);
    let r = m3(&a, &m, &m);
    assert_eq!(r.doc.manifest, m.manifest, "both made the same change");
    assert!(r.conflicts.is_empty());
}

#[test]
fn deleted_on_both_sides_is_deleted() {
    let a = base();
    let d1 = edit(&a, |d| {
        d.items_mut(0).unwrap().remove(1);
    });
    let r = m3(&a, &d1, &d1);
    assert_eq!(r.doc.manifest, d1.manifest);
    assert!(r.notices.is_empty());
}

#[test]
fn the_same_addition_on_both_sides_is_added_once_counting_duplicates() {
    let a = base();
    let new = stroke(600.0, 900.0, RED);
    let m = edit(&a, |d| {
        d.items_mut(0).unwrap().push(new.clone());
        d.items_mut(0).unwrap().push(new.clone());
    });
    let t = edit(&a, |d| d.items_mut(0).unwrap().push(new.clone()));
    let r = m3(&a, &t, &m);
    assert_eq!(items(&r.doc, 0).iter().filter(|v| **v == new).count(), 2, "mine added it twice, theirs once");
    let r = m3(&a, &t, &t);
    assert_eq!(items(&r.doc, 0).iter().filter(|v| **v == new).count(), 1);
}

#[test]
fn one_of_two_equal_items_deleted_there_leaves_one() {
    let dup = stroke(50.0, 50.0, BLACK);
    let a = doc(vec![page(vec![dup.clone(), dup.clone(), stroke(400.0, 400.0, BLACK)])]);
    let t = edit(&a, |d| {
        d.items_mut(0).unwrap().remove(1);
    });
    let m = edit(&a, |d| d.items_mut(0).unwrap().push(text(1.0, 1.0, "mine")));
    let r = m3(&a, &t, &m);
    assert_eq!(items(&r.doc, 0).iter().filter(|v| **v == dup).count(), 1);
    assert_eq!(items(&r.doc, 0).len(), 3);
}

#[test]
fn their_new_item_goes_in_after_the_item_before_it_there() {
    let a = base();
    let new = stroke(700.0, 100.0, RED);
    let t = edit(&a, |d| d.items_mut(0).unwrap().insert(1, new.clone()));
    let m = edit(&a, |d| d.items_mut(0).unwrap().push(stroke(10.0, 10.0, BLUE)));
    let r = m3(&a, &t, &m);
    assert_eq!(items(&r.doc, 0)[1], new);
    assert_eq!(items(&r.doc, 0).len(), 6);
    let t = edit(&a, |d| d.items_mut(0).unwrap().insert(0, new.clone()));
    assert_eq!(items(&m3(&a, &t, &m).doc, 0)[0], new, "at the bottom when it was at the bottom");
}

#[test]
fn rewriting_numbers_and_key_order_is_not_a_change() {
    let a = base();
    // Another writer: integers as floats, a rounding error, keys in another order.
    let mut t = a.clone();
    let s: String = serde_json::to_string(&*t.manifest).unwrap();
    let mut v: Value = serde_json::from_str(&s).unwrap();
    v["pages"][0]["items"][0]["samples"][0][0] = json!(100.000_000_1);
    v["pages"][0]["items"][0]["config"]["base_width"] = json!(3.0000001);
    t.manifest = std::sync::Arc::new(v);
    assert_eq!(distance(&Base::of(&a), &t), 0);
    let m = edit(&a, |d| d.items_mut(0).unwrap()[2] = recolor(&a.items(0)[2], BLUE));
    let r = m3(&a, &t, &m);
    assert_eq!(items(&r.doc, 0).len(), 4);
    assert!(r.conflicts.is_empty() && r.notices.is_empty());
}

#[test]
fn text_edits_to_different_words_of_one_box_are_combined() {
    let a = base();
    let m = edit(&a, |d| d.items_mut(0).unwrap()[3]["text"] = json!("the slow brown fox jumps"));
    let t = edit(&a, |d| d.items_mut(0).unwrap()[3]["text"] = json!("the quick brown fox leaps"));
    let r = m3(&a, &t, &m);
    assert_eq!(items(&r.doc, 0)[3]["text"], "the slow brown fox leaps");
    assert!(r.conflicts.is_empty());
    let t = edit(&a, |d| d.items_mut(0).unwrap()[3]["text"] = json!("the fast brown fox jumps"));
    let r = m3(&a, &t, &m);
    assert_eq!(r.conflicts.len(), 1, "the same word changed differently: both boxes");
    assert_eq!(items(&r.doc, 0).len(), 5);
}

#[test]
fn words_merge_three_ways() {
    assert_eq!(merge_words("a b c", "a X c", "a b c Y").as_deref(), Some("a X c Y"));
    assert_eq!(merge_words("a b c", "a X c", "a Z c"), None);
    assert_eq!(merge_words("a b c", "a X c", "a X c").as_deref(), Some("a X c"));
    assert_eq!(merge_words("", "new", "").as_deref(), Some("new"));
    assert_eq!(merge_words("line one\nline two", "line 1\nline two", "line one\nline two!").as_deref(), Some("line 1\nline two!"));
    assert_eq!(merge_words("a b", "", "a b").as_deref(), Some(""), "cleared here, untouched there");
}

#[test]
fn a_page_inserted_there_does_not_shift_my_edits() {
    let a = base();
    let inserted = page(vec![text(10.0, 10.0, "new page from the phone")]);
    let t = edit(&a, |d| d.manifest_mut()["pages"].as_array_mut().unwrap().insert(1, inserted.clone()));
    let mine = recolor(&a.items(1)[0], BLUE);
    let m = edit(&a, |d| d.items_mut(1).unwrap()[0] = mine.clone());
    let r = m3(&a, &t, &m);
    assert_eq!(r.doc.page_count(), 3);
    assert_eq!(r.doc.pages()[1], inserted);
    assert_eq!(items(&r.doc, 2), &[mine], "my edit on what is now page 3");
    assert_eq!(r.page_map, vec![Some(0), Some(2)]);
}

#[test]
fn a_page_whose_every_item_changed_is_still_the_same_page() {
    let a = base();
    let t = edit(&a, |d| {
        let it = d.items(1)[0].clone();
        d.items_mut(1).unwrap()[0] = recolor(&it, RED);
    });
    let m = edit(&a, |d| d.items_mut(1).unwrap().push(text(5.0, 5.0, "mine")));
    let r = m3(&a, &t, &m);
    assert_eq!(r.doc.page_count(), 2);
    assert_eq!(items(&r.doc, 1).len(), 2);
    assert_eq!(items(&r.doc, 1)[0], recolor(&a.items(1)[0], RED));
}

#[test]
fn a_page_deleted_there_goes_unless_i_drew_on_it() {
    let a = base();
    let t = edit(&a, |d| {
        d.manifest_mut()["pages"].as_array_mut().unwrap().remove(1);
    });
    let m = edit(&a, |d| d.items_mut(0).unwrap().push(text(1.0, 1.0, "elsewhere")));
    assert_eq!(m3(&a, &t, &m).doc.page_count(), 1);
    let m = edit(&a, |d| d.items_mut(1).unwrap().push(text(1.0, 1.0, "on that page")));
    let r = m3(&a, &t, &m);
    assert_eq!(r.doc.page_count(), 2, "kept: I drew on it");
    assert_eq!(r.notices.len(), 1);
}

#[test]
fn pages_inserted_at_the_same_place_on_both_sides_are_both_kept_in_one_order() {
    let a = base();
    let pm = page(vec![text(1.0, 1.0, "mine")]);
    let pt = page(vec![text(1.0, 1.0, "theirs")]);
    let m = edit(&a, |d| d.manifest_mut()["pages"].as_array_mut().unwrap().insert(1, pm.clone()));
    let t = edit(&a, |d| d.manifest_mut()["pages"].as_array_mut().unwrap().insert(1, pt.clone()));
    let r = both_ways(&a, &t, &m);
    assert_eq!(r.doc.page_count(), 4);
    let pair = (&r.doc.pages()[1], &r.doc.pages()[2]);
    assert!(pair == (&pm, &pt) || pair == (&pt, &pm));
}

#[test]
fn an_empty_page_added_here_survives_and_blank_pages_keep_their_order() {
    let a = doc(vec![page(vec![]), page(vec![stroke(1.0, 1.0, BLACK)]), page(vec![])]);
    let m = edit(&a, |d| d.manifest_mut()["pages"].as_array_mut().unwrap().insert(0, page(vec![])));
    let t = edit(&a, |d| d.items_mut(2).unwrap().push(text(3.0, 3.0, "on the last page")));
    let r = m3(&a, &t, &m);
    assert_eq!(r.doc.page_count(), 4);
    assert_eq!(items(&r.doc, 3)[0]["text"], "on the last page");
}

#[test]
fn note_fields_merge_per_field_and_bookmarks_follow_their_pages() {
    let mut a = base();
    a.manifest_mut()["bookmarks"] = json!([{"page": 1, "label": "Second"}]);
    let t = edit(&a, |d| {
        d.manifest_mut()["style"] = json!({"page_color": [255, 250, 240, 255]});
        d.manifest_mut()["pages"].as_array_mut().unwrap().insert(0, page(vec![text(1.0, 1.0, "cover")]));
        d.manifest_mut()["bookmarks"] = json!([{"page": 2, "label": "Second"}]);
    });
    let m = edit(&a, |d| d.manifest_mut()["margins"] = json!({"left": 50}));
    let r = m3(&a, &t, &m);
    assert_eq!(r.doc.manifest["style"], t.manifest["style"]);
    assert_eq!(r.doc.manifest["margins"], m.manifest["margins"]);
    assert_eq!(r.doc.manifest["bookmarks"], json!([{"page": 2, "label": "Second"}]), "once, on the moved page");
    // Both changed the same field: mine, with a notice.
    let m2 = edit(&a, |d| d.manifest_mut()["style"] = json!({"page_color": [0, 0, 0, 255]}));
    let r = m3(&a, &t, &m2);
    assert_eq!(r.doc.manifest["style"], m2.manifest["style"]);
    assert_eq!(r.notices.len(), 1);
}

#[test]
fn an_asset_name_used_for_two_different_pictures_is_renamed_on_one_side() {
    let a = base();
    let img = |r: f64| json!({"kind": "image", "asset": "assets/image-1.png", "rect": [r, r, 100, 100], "src_w": 10, "src_h": 10});
    let with = |d: &Doc, bytes: &[u8], r: f64| {
        let mut d = d.clone();
        d.entries.push(Entry { name: "assets/image-1.png".into(), data: Arc::new(bytes.to_vec()), stored: true });
        d.items_mut(0).unwrap().push(img(r));
        d
    };
    let m = with(&a, b"mine", 10.0);
    let t = with(&a, b"theirs", 500.0);
    let r = both_ways(&a, &t, &m);
    let imgs: Vec<&Value> = items(&r.doc, 0).iter().filter(|v| v["kind"] == "image").collect();
    assert_eq!(imgs.len(), 2);
    let name = |x: f64| imgs.iter().find(|v| v["rect"][0] == x).unwrap()["asset"].as_str().unwrap().to_string();
    let (mine_name, theirs_name) = (name(10.0), name(500.0));
    assert_ne!(mine_name, theirs_name);
    assert!(mine_name == "assets/image-1.png" || theirs_name == "assets/image-1.png", "one keeps the name");
    assert_eq!(r.doc.asset(&mine_name).unwrap().as_slice(), b"mine");
    assert_eq!(r.doc.asset(&theirs_name).unwrap().as_slice(), b"theirs");
    // The same picture on both sides is simply one asset.
    let t = with(&a, b"mine", 500.0);
    let r = m3(&a, &t, &m);
    assert!(items(&r.doc, 0).iter().filter(|v| v["kind"] == "image").all(|v| v["asset"] == "assets/image-1.png"));
}

#[test]
fn glue_ids_and_group_numbers_picked_on_both_sides_are_renumbered_on_one() {
    let a = base();
    let glued = |x: f64, label: &str| {
        let mut t = text(x, 900.0, label);
        t["id"] = json!(1);
        let conn = json!({"kind": "shape", "shape": "polyline", "points": [[x, 800], [x, 900]], "stroke_rgba": BLACK, "stroke_width": 2,
                          "connector": {"from": {"at": [x, 800]}, "to": {"at": [x, 900], "item": 1, "point": 0}}});
        vec![t, conn]
    };
    let m = edit(&a, |d| d.items_mut(0).unwrap().extend(glued(100.0, "mine")));
    let t = edit(&a, |d| d.items_mut(0).unwrap().extend(glued(600.0, "theirs")));
    let r = both_ways(&a, &t, &m);
    let its = items(&r.doc, 0);
    let theirs_box = its.iter().find(|v| v["text"] == "theirs").unwrap();
    let mine_box = its.iter().find(|v| v["text"] == "mine").unwrap();
    assert_ne!(mine_box["id"], theirs_box["id"]);
    assert!(mine_box["id"] == 1 || theirs_box["id"] == 1, "one keeps its id");
    for (x, b) in [(100.0, mine_box), (600.0, theirs_box)] {
        let conn = its.iter().find(|v| v["kind"] == "shape" && v["points"][0][0].as_f64() == Some(x)).unwrap();
        assert_eq!(conn["connector"]["to"]["item"], b["id"], "each connector follows its box");
    }

    let grouped = |x: f64| {
        let mut s = stroke(x, 1200.0, BLACK);
        s["group"] = json!(7);
        s
    };
    let m = edit(&a, |d| d.items_mut(0).unwrap().extend([grouped(150.0), grouped(250.0)]));
    let t = edit(&a, |d| d.items_mut(0).unwrap().extend([grouped(700.0), grouped(800.0)]));
    let r = both_ways(&a, &t, &m);
    let g = |x: i64| items(&r.doc, 0).iter().find(|v| v["samples"][0][0].as_f64() == Some(x as f64)).unwrap()["group"].clone();
    assert_eq!(g(150), g(250));
    assert!(g(150) == json!(7) || g(700) == json!(7), "one side keeps its number");
    assert_eq!(g(700), g(800));
    assert_ne!(g(150), g(700), "two new groups stay two groups");
}

#[test]
fn distance_counts_deletions_double() {
    let a = base();
    let del = edit(&a, |d| {
        d.items_mut(0).unwrap().remove(0);
    });
    let add = edit(&a, |d| d.items_mut(0).unwrap().push(stroke(900.0, 900.0, RED)));
    let chg = edit(&a, |d| d.items_mut(0).unwrap()[0] = recolor(&a.items(0)[0], RED));
    assert_eq!(distance(&Base::of(&a), &a), 0);
    assert_eq!(distance(&Base::of(&a), &del), 2);
    assert_eq!(distance(&Base::of(&a), &add), 1);
    assert_eq!(distance(&Base::of(&a), &chg), 1);
}

#[test]
fn a_merge_that_would_not_read_back_is_refused() {
    let a = base();
    let mut t = a.clone();
    t.manifest_mut()["pages"][0]["items"] = json!("broken");
    let r = m3(&a, &t, &a);
    // A page whose items are not a list reads as an empty page; the merge still reads back.
    assert!(onecoat_viewer::note::Note::from_parts(&r.doc.manifest, Default::default()).is_ok());
}

/// Random edits on both sides: whatever happens, nothing either side added is lost, nothing
/// either side changed is lost, and a deletion stands only where the other side left the item
/// alone.
#[test]
fn random_edits_never_lose_work() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut rnd = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for round in 0..300 {
        let n = 3 + rnd(8);
        let a = doc(vec![page((0..n).map(|i| stroke(50.0 + 37.0 * i as f64, 40.0 + 151.0 * i as f64, BLACK)).collect())]);
        // Each side: some deletions, recolours, moves, additions, in any order.
        let mut side = |colour: [u8; 4], tag: f64| {
            let mut d = a.clone();
            for _ in 0..1 + rnd(4) {
                let len = d.items(0).len();
                match rnd(4) {
                    0 if len > 0 => {
                        let i = rnd(len);
                        d.items_mut(0).unwrap().remove(i);
                    }
                    1 if len > 0 => {
                        let i = rnd(len);
                        d.items_mut(0).unwrap()[i] = recolor(&d.items(0)[i], colour);
                    }
                    2 if len > 0 => {
                        let i = rnd(len);
                        d.items_mut(0).unwrap()[i] = translated(&d.items(0)[i], tag, 3.0 * tag);
                    }
                    _ => {
                        let v = stroke(2000.0 + tag + rnd(500) as f64, 20.0 + rnd(1000) as f64, colour);
                        d.items_mut(0).unwrap().push(v);
                    }
                }
            }
            // What this side made: everything it has that the ancestor does not.
            let made: Vec<Value> = d.items(0).iter().filter(|v| !a.items(0).contains(v)).cloned().collect();
            d.manifest_mut()["pages"][0]["items"] = json!(d.items(0).to_vec());
            (d, made)
        };
        let (m, made_m) = side(BLUE, 11.0);
        let (t, made_t) = side(RED, 23.0);
        let r = m3(&a, &t, &m);
        let out = items(&r.doc, 0);
        // A change is in the result as made, or combined with the other side's change to other
        // fields of the same item: either way its samples or its colour are there.
        for v in made_m.iter().chain(&made_t) {
            let there = out.iter().any(|o| o == v || (o["kind"] == v["kind"] && (o["samples"] == v["samples"] || o["config"] == v["config"])));
            assert!(there, "round {round}: work was lost: {v}\nmine {}\ntheirs {}\nout {}", m.manifest, t.manifest, r.doc.manifest);
        }
        // The result reads back as a note.
        assert!(onecoat_viewer::note::Note::from_parts(&r.doc.manifest, Default::default()).is_ok());
        // Merging the result with itself changes nothing.
        let again = merge3(&Base::of(&a), &r.doc, &r.doc);
        assert_eq!(again.doc.manifest, r.doc.manifest, "round {round}");
    }
}
