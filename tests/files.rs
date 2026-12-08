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

#[test]
fn a_folder_gets_a_colour_as_xnotes_keeps_it() {
    let d = tmp("colour");
    fs::create_dir_all(d.join("Uni")).unwrap();
    onecoat_viewer::files::set_color(&d.join("Uni"), Some([0x1e, 0x88, 0xe5, 255])).unwrap();
    assert_eq!(colors(&d)["colors"]["Uni"], "#1e88e5");
    assert_eq!(colors(&d)["version"], 1);
    let lib = onecoat_viewer::library::scan(&d);
    assert_eq!(lib.children[0].color, Some([0x1e, 0x88, 0xe5, 255]));
    // Others' colours stay; none takes it off.
    fs::write(d.join(".xnote/colors.json"), r##"{"version":1,"colors":{"Uni":"#1e88e5","Work":"#e53935"}}"##).unwrap();
    onecoat_viewer::files::set_color(&d.join("Uni"), None).unwrap();
    assert!(colors(&d)["colors"].get("Uni").is_none());
    assert_eq!(colors(&d)["colors"]["Work"], "#e53935");
}

#[test]
fn deleting_puts_things_in_the_trash_where_they_can_be_restored() {
    let d = tmp("trash");
    let trash = d.join("Trash");
    fs::create_dir_all(d.join("lib/Uni")).unwrap();
    fs::write(d.join("lib/Uni/A.xnote"), b"a").unwrap();
    fs::write(d.join("lib/B.xcanvas"), b"b").unwrap();
    fs::create_dir_all(d.join("lib/.xnote")).unwrap();
    fs::write(d.join("lib/.xnote/colors.json"), r##"{"version":1,"colors":{"Uni":"#1e88e5"}}"##).unwrap();

    let t = onecoat_viewer::files::trash_in(&d.join("lib/B.xcanvas"), &trash).unwrap();
    assert!(!d.join("lib/B.xcanvas").exists());
    assert_eq!(fs::read(&t).unwrap(), b"b");
    let info = fs::read_to_string(trash.join("info/B.xcanvas.trashinfo")).unwrap();
    assert!(info.starts_with("[Trash Info]\nPath="), "{info}");
    assert!(info.contains("lib/B.xcanvas") && info.contains("DeletionDate="), "{info}");

    // A folder goes whole; its colour is forgotten. The same name again does not replace the first.
    onecoat_viewer::files::trash_in(&d.join("lib/Uni"), &trash).unwrap();
    assert!(!d.join("lib/Uni").exists() && trash.join("files/Uni/A.xnote").exists());
    assert!(colors(&d.join("lib"))["colors"].get("Uni").is_none());
    fs::write(d.join("lib/B.xcanvas"), b"b2").unwrap();
    let t2 = onecoat_viewer::files::trash_in(&d.join("lib/B.xcanvas"), &trash).unwrap();
    assert_ne!(t, t2);
    assert_eq!(fs::read(&t).unwrap(), b"b");
}

#[test]
fn copy_note_into_another_subfolder_keeps_the_original() {
    let root = std::env::temp_dir().join(format!("onecoat-copy-{}", std::process::id()));
    let (a, b) = (root.join("A"), root.join("B"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let n = a.join("Vorlesung.xnote");
    std::fs::write(&n, b"note").unwrap();
    let c = onecoat_viewer::files::copy_note(&n, &b).unwrap();
    assert_eq!(c, b.join("Vorlesung.xnote"));
    assert_eq!(std::fs::read(&c).unwrap(), b"note");
    assert!(n.exists());
    // Again into the same place: a free name, nothing replaced.
    assert_eq!(onecoat_viewer::files::copy_note(&n, &b).unwrap(), b.join("Vorlesung 2.xnote"));
    // Into its own subfolder: a copy beside it.
    assert_eq!(onecoat_viewer::files::copy_note(&n, &a).unwrap(), a.join("Vorlesung 2.xnote"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn move_note_into_another_subfolder() {
    let root = std::env::temp_dir().join(format!("onecoat-move-{}", std::process::id()));
    let (a, b) = (root.join("A"), root.join("B"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let n = a.join("Skizze.xcanvas");
    std::fs::write(&n, b"c").unwrap();
    std::fs::write(b.join("Skizze.xcanvas"), b"other").unwrap();
    let m = onecoat_viewer::files::move_note(&n, &b).unwrap();
    assert_eq!(m, b.join("Skizze 2.xcanvas"), "the note already there is not replaced");
    assert!(!n.exists());
    assert_eq!(std::fs::read(b.join("Skizze.xcanvas")).unwrap(), b"other");
    // Moving into the subfolder it is in leaves it alone.
    assert_eq!(onecoat_viewer::files::move_note(&m, &b).unwrap(), m);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_deletion_is_undone_from_the_trash() {
    let d = tmp("undo-trash");
    let trash = d.join("Trash");
    fs::create_dir_all(d.join("lib/Uni")).unwrap();
    fs::write(d.join("lib/Uni/A.xnote"), b"a").unwrap();
    fs::write(d.join("lib/B.xnote"), b"b").unwrap();
    onecoat_viewer::files::set_color(&d.join("lib/Uni"), Some([0x12, 0x34, 0x56, 255])).unwrap();
    let t = onecoat_viewer::files::trash_undoable_in(&d.join("lib/Uni"), &trash).unwrap();
    assert!(!d.join("lib/Uni").exists());
    assert!(colors(&d.join("lib"))["colors"].get("Uni").is_none());
    let back = onecoat_viewer::files::restore(&t).unwrap();
    assert_eq!(back, std::path::absolute(d.join("lib/Uni")).unwrap());
    assert_eq!(fs::read(d.join("lib/Uni/A.xnote")).unwrap(), b"a");
    assert_eq!(colors(&d.join("lib"))["colors"]["Uni"], "#123456", "the colour comes back");
    assert!(!trash.join("files/Uni").exists() && !trash.join("info/Uni.trashinfo").exists(), "gone from the trash");
    // The name taken meanwhile: it comes back beside it, nothing replaced.
    let t = onecoat_viewer::files::trash_undoable_in(&d.join("lib/B.xnote"), &trash).unwrap();
    fs::write(d.join("lib/B.xnote"), b"new").unwrap();
    let back = onecoat_viewer::files::restore(&t).unwrap();
    assert_eq!(back.file_name().unwrap(), "B 2.xnote");
    assert_eq!(fs::read(d.join("lib/B.xnote")).unwrap(), b"new");
    assert_eq!(fs::read(&back).unwrap(), b"b");
}

#[test]
fn a_subfolder_moves_to_the_vault_top_with_its_notes_and_a_free_name() {
    let d = std::env::temp_dir().join(format!("onecoat-files-moveup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Chemie/Organik")).unwrap();
    std::fs::create_dir_all(d.join("Organik")).unwrap();
    std::fs::write(d.join("Chemie/Organik/A.xnote"), b"note").unwrap();
    let to = onecoat_viewer::files::move_folder_to_top(&d.join("Chemie/Organik"), &d).unwrap();
    assert_eq!(to, d.join("Organik 2"), "the name is taken: the next free one");
    assert_eq!(std::fs::read(to.join("A.xnote")).unwrap(), b"note");
    assert!(!d.join("Chemie/Organik").exists());
    // A folder at the top already stays where it is.
    assert_eq!(onecoat_viewer::files::move_folder_to_top(&d.join("Organik"), &d).unwrap(), d.join("Organik"));
}
