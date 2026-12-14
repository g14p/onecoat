// SPDX-License-Identifier: GPL-3.0-or-later
//! Desks (INTENTIONS 147): split views kept in slots 0–9 of `.onecoat/split-view-slots.json`.

use onecoat_viewer::desks::{Desk, Desks, FILE_NAME};
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("onecoat-desks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_desk_is_kept_in_the_owners_json_shape_with_vault_relative_paths() {
    let dir = tmp("shape");
    let root = dir.as_path();
    let mut d = Desks::default();
    d.put(1, root, &root.join("Math/C2.xnote"), Some(&root.join("Physics.xnote")));
    d.save(root).unwrap();
    let text = std::fs::read_to_string(root.join(".onecoat").join(FILE_NAME)).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["slots"]["1"]["left"], "Math/C2.xnote");
    assert_eq!(v["slots"]["1"]["right"], "Physics.xnote");
    let back = Desks::load(root);
    assert_eq!(back.get(1), Some(&Desk { left: "Math/C2.xnote".into(), right: Some("Physics.xnote".into()) }));
    assert_eq!(back.get(4), None);
}

#[test]
fn a_single_note_desk_has_no_right_side_and_slots_are_overwritten() {
    let root = Path::new("/v");
    let mut d = Desks::default();
    d.put(4, root, Path::new("/v/A.xnote"), Some(Path::new("/v/B.xnote")));
    d.put(4, root, Path::new("/v/C.xnote"), None);
    assert_eq!(d.get(4), Some(&Desk { left: "C.xnote".into(), right: None }));
    assert_eq!(d.paths(4, root), Some((root.join("C.xnote"), None)));
}

#[test]
fn a_missing_or_broken_file_means_no_desks() {
    let dir = tmp("broken");
    assert_eq!(Desks::load(&dir), Desks::default());
    std::fs::create_dir_all(dir.join(".onecoat")).unwrap();
    std::fs::write(dir.join(".onecoat").join(FILE_NAME), "{not json").unwrap();
    assert_eq!(Desks::load(&dir), Desks::default());
}

#[test]
fn absolute_paths_written_by_hand_are_read_too() {
    let mut d = Desks::default();
    d.slots.insert("2".into(), Desk { left: "/elsewhere/X.xnote".into(), right: None });
    assert_eq!(d.paths(2, Path::new("/v")), Some((Path::new("/elsewhere/X.xnote").to_path_buf(), None)));
}

// Loading a desk fits each note to the width (Ctrl+Shift+Plus) once it is shown (INTENTIONS 160).
#[test]
fn a_loaded_desk_fits_the_note_it_waits_for_once_there_is_room() {
    use onecoat_viewer::desks::fit_due;
    let d = tmp("fit");
    let note = d.join("A.xnote");
    std::fs::write(&note, b"x").unwrap();
    let canon = note.canonicalize().unwrap();
    // Waiting for this note, shown, with room: due (also when one path is canonical and one not).
    assert!(fit_due(Some(&note), &note, 800.0));
    assert!(fit_due(Some(&canon), &note, 800.0));
    assert!(fit_due(Some(&note), &canon, 800.0));
    // Nothing waiting, another note still shown, or no room yet: not due.
    assert!(!fit_due(None, &note, 800.0));
    assert!(!fit_due(Some(&d.join("B.xnote")), &note, 800.0));
    assert!(!fit_due(Some(&note), &note, 0.0));
    let _ = std::fs::remove_dir_all(&d);
}
