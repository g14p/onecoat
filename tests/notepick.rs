// SPDX-License-Identifier: GPL-3.0-or-later
//! Picking notes in the notes list, as in a file manager: click, Ctrl+click, Shift+click and the
//! arrow keys; and the clipboard text that carries copied notes.
use onecoat_viewer::notepick::{from_clipboard, to_clipboard, How, Picks};
use std::path::PathBuf;

fn list() -> Vec<PathBuf> {
    ["a", "b", "c", "d", "e"].iter().map(|n| PathBuf::from(format!("/n/{n}.xnote"))).collect()
}
fn names(p: &Picks) -> String {
    let mut v: Vec<String> = p.marked.iter().map(|m| m.file_stem().unwrap().to_string_lossy().into_owned()).collect();
    v.sort();
    v.join("")
}

#[test]
fn a_click_picks_only_that_note() {
    let (l, mut p) = (list(), Picks::default());
    p.click(&l, 1, How::Only);
    p.click(&l, 3, How::Only);
    assert_eq!(names(&p), "d");
    assert_eq!(p.cursor.as_deref(), Some(l[3].as_path()));
}

#[test]
fn ctrl_click_adds_and_removes() {
    let (l, mut p) = (list(), Picks::default());
    p.click(&l, 0, How::Only);
    p.click(&l, 2, How::Toggle);
    p.click(&l, 4, How::Toggle);
    assert_eq!(names(&p), "ace");
    p.click(&l, 2, How::Toggle);
    assert_eq!(names(&p), "ae");
}

#[test]
fn shift_click_picks_the_range_from_the_last_plain_click() {
    let (l, mut p) = (list(), Picks::default());
    p.click(&l, 1, How::Only);
    p.click(&l, 3, How::Range);
    assert_eq!(names(&p), "bcd");
    // Shift+click again: the range is re-drawn from the same start.
    p.click(&l, 0, How::Range);
    assert_eq!(names(&p), "ab");
}

#[test]
fn arrows_move_and_shift_arrows_extend() {
    let (l, mut p) = (list(), Picks::default());
    assert_eq!(p.step(&l, 1, How::Only).as_deref(), Some(l[0].as_path()), "nothing picked: the first note");
    p.step(&l, 1, How::Only);
    assert_eq!(names(&p), "b");
    p.step(&l, 1, How::Range);
    p.step(&l, 1, How::Range);
    assert_eq!(names(&p), "bcd");
    p.step(&l, -1, How::Range);
    assert_eq!(names(&p), "bc", "going back shrinks the range");
    // At the ends it stays.
    p.step(&l, -9, How::Only);
    assert_eq!(names(&p), "a");
}

#[test]
fn ctrl_arrows_add_the_notes_passed() {
    let (l, mut p) = (list(), Picks::default());
    p.click(&l, 0, How::Only);
    p.click(&l, 3, How::Toggle);
    p.step(&l, 1, How::Toggle);
    assert_eq!(names(&p), "ade");
}

#[test]
fn notes_gone_from_the_list_are_dropped() {
    let (l, mut p) = (list(), Picks::default());
    p.click(&l, 0, How::Only);
    p.click(&l, 4, How::Range);
    let fewer: Vec<PathBuf> = l.iter().filter(|x| !x.ends_with("c.xnote")).cloned().collect();
    p.keep(&fewer);
    assert_eq!(names(&p), "abde");
}

#[test]
fn clipboard_round_trip_with_odd_names() {
    let dir = std::env::temp_dir().join(format!("onecoat-pick-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("Vorlesung 1 – Ä%.xnote");
    let b = dir.join("Skizze.xcanvas");
    std::fs::write(&a, b"x").unwrap();
    std::fs::write(&b, b"x").unwrap();
    let text = to_clipboard(&[a.clone(), b.clone()]);
    assert!(text.lines().all(|l| l.starts_with("file:///")), "{text}");
    assert_eq!(from_clipboard(&text), vec![a.clone(), b.clone()]);
    // A file manager's own forms: GNOME's "copy" line first, or bare paths.
    assert_eq!(from_clipboard(&format!("copy\n{text}")), vec![a.clone(), b.clone()]);
    assert_eq!(from_clipboard(&format!("{}\n", a.display())), vec![a.clone()]);
    // Anything that is not a note file makes it not a list of notes.
    assert!(from_clipboard("hello world").is_empty());
    assert!(from_clipboard(&format!("{}\n/etc/passwd", a.display())).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_parent_takes_its_subnotes_along() {
    let list: Vec<PathBuf> = ["a", "a1", "a2", "b"].iter().map(PathBuf::from).collect();
    let mut p = Picks::default();
    p.click(&list, 0, How::Only);
    p.spread(&list, 0, 1..3);
    assert_eq!(p.marked, list[..3].to_vec(), "picking a parent picks its subnotes");
    p.click(&list, 3, How::Toggle);
    p.click(&list, 0, How::Toggle);
    p.spread(&list, 0, 1..3);
    assert_eq!(p.marked, vec![list[3].clone()], "letting it go lets them go");
    p.spread(&list, 9, 1..3);
    assert_eq!(p.marked.len(), 1, "a row not there changes nothing");
}
