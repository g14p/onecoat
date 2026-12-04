//! Renaming notes (the pages list) and folders, the way xnotes does: the file or folder is renamed,
//! and its colour tag in the folder's `.xnote/colors.json` goes with it.

use onecoat_viewer::files::{rename_folder, rename_note};
use std::fs;
use std::path::PathBuf;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ocv-files-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn colors(dir: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(dir.join(".xnote/colors.json")).unwrap()).unwrap()
}

#[test]
fn a_note_is_renamed_and_keeps_its_colour() {
    let d = tmp("note");
    fs::write(d.join("Lecture 1.xnote"), b"x").unwrap();
    fs::create_dir_all(d.join(".xnote")).unwrap();
    fs::write(d.join(".xnote/colors.json"), r##"{"version":1,"colors":{"Lecture 1.xnote":"#1e88e5","Other":"#e53935"}}"##).unwrap();
    let new = rename_note(&d.join("Lecture 1.xnote"), "  Lineare Algebra  ").unwrap();
    assert_eq!(new, d.join("Lineare Algebra.xnote"), "trimmed, the extension added");
    assert!(new.exists() && !d.join("Lecture 1.xnote").exists());
    let c = colors(&d);
    assert_eq!(c["colors"]["Lineare Algebra.xnote"], "#1e88e5");
    assert!(c["colors"].get("Lecture 1.xnote").is_none());
    assert_eq!(c["colors"]["Other"], "#e53935", "other tags untouched");
    assert_eq!(c["version"], 1);
    // Typing the extension yourself does not double it.
    assert_eq!(rename_note(&new, "LA.xnote").unwrap(), d.join("LA.xnote"));
}

#[test]
fn bad_names_and_clashes_are_refused_and_change_nothing() {
    let d = tmp("bad");
    fs::write(d.join("a.xnote"), b"a").unwrap();
    fs::write(d.join("b.xnote"), b"b").unwrap();
    for bad in ["", "   ", "x/y", ".hidden", "..", "a\0b"] {
        assert!(rename_note(&d.join("a.xnote"), bad).is_err(), "{bad:?}");
    }
    let e = rename_note(&d.join("a.xnote"), "b").unwrap_err();
    assert!(e.contains("already"), "{e}");
    assert_eq!(fs::read(d.join("b.xnote")).unwrap(), b"b", "never overwrites another note");
    assert!(d.join("a.xnote").exists());
    // The same name is fine (nothing to do), and so is changing only the case.
    assert_eq!(rename_note(&d.join("a.xnote"), "a").unwrap(), d.join("a.xnote"));
    assert_eq!(rename_note(&d.join("a.xnote"), "A").unwrap(), d.join("A.xnote"));
    assert!(d.join("A.xnote").exists());
}

#[test]
fn a_folder_is_renamed_with_everything_in_it_and_keeps_its_colour() {
    let d = tmp("folder");
    fs::create_dir_all(d.join("Section1/.xnote")).unwrap();
    fs::write(d.join("Section1/n.xnote"), b"n").unwrap();
    fs::create_dir_all(d.join(".xnote")).unwrap();
    fs::write(d.join(".xnote/colors.json"), r##"{"version":1,"colors":{"Section1":"#e53935"}}"##).unwrap();
    let new = rename_folder(&d.join("Section1"), "Analysis").unwrap();
    assert_eq!(new, d.join("Analysis"));
    assert!(new.join("n.xnote").exists());
    assert_eq!(colors(&d)["colors"]["Analysis"], "#e53935");
    // A folder without a colour, in a folder without a sidecar: no sidecar is made up.
    let e = tmp("plain");
    fs::create_dir_all(e.join("x")).unwrap();
    rename_folder(&e.join("x"), "y").unwrap();
    assert!(!e.join(".xnote").exists());
    assert!(rename_folder(&e.join("y"), "a/b").is_err());
}
