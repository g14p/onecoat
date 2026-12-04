//! File → Open folder: the built-in folder browser's model, and the recent folders list.

use onecoat_viewer::browse::{list_dirs, notes_here, places};
use onecoat_viewer::recent::Recent;
use std::fs;
use std::path::{Path, PathBuf};

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ocv-browse-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn touch(p: &Path) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, b"x").unwrap();
}

#[test]
fn lists_subfolders_with_their_note_counts() {
    let d = tmp("list");
    touch(&d.join("Uni/a.xnote"));
    touch(&d.join("Uni/b.XNOTE"));
    touch(&d.join("Uni/Deeper/c.xnote"));
    touch(&d.join("photos/cat.png"));
    touch(&d.join(".cache/x.xnote"));
    touch(&d.join("loose.xnote"));
    let v = list_dirs(&d);
    let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["photos", "Uni"], "sorted without case, hidden folders left out");
    assert_eq!(v[1].notes, 2);
    assert!(v[1].has_subdirs);
    assert_eq!(v[0].notes, 0);
    assert!(!v[0].has_subdirs);
    assert_eq!(notes_here(&d), 1);
    assert!(list_dirs(&d.join("does-not-exist")).is_empty());
}

#[test]
fn places_are_home_cloud_folders_and_the_container_mount() {
    let home = tmp("home");
    fs::create_dir_all(home.join("Nextcloud")).unwrap();
    fs::create_dir_all(home.join("Dropbox")).unwrap();
    let notes = tmp("notesmount");
    let p = places(Some(&home), std::slice::from_ref(&notes));
    let labels: Vec<_> = p.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(labels[0], "Home");
    assert!(labels.contains(&"Nextcloud") && labels.contains(&"Dropbox"));
    assert!(!labels.contains(&"OneDrive"), "only folders that exist");
    assert!(p.iter().any(|(_, path)| *path == notes), "extra places that exist are offered");
    assert_eq!(p.last().unwrap().1, PathBuf::from("/"));
}

#[test]
fn recent_folders_newest_first_without_duplicates() {
    let mut r = Recent::default();
    for i in 0..10 {
        r.add(PathBuf::from(format!("/n/{i}")));
    }
    r.add(PathBuf::from("/n/5"));
    assert_eq!(r.folders.len(), 8, "at most eight");
    assert_eq!(r.folders[0], PathBuf::from("/n/5"));
    assert_eq!(r.folders.iter().filter(|p| p.as_path() == Path::new("/n/5")).count(), 1);
    assert_eq!(r.folders[1], PathBuf::from("/n/9"));
}

#[test]
fn recent_folders_survive_a_restart() {
    let d = tmp("recent");
    let file = d.join("sub/viewer.json");
    let mut r = Recent::default();
    r.add(d.clone());
    r.save(&file).unwrap();
    let back = Recent::load(&file);
    assert_eq!(back.folders, vec![d.clone()]);
    assert_eq!(back.last_existing(), Some(d.clone()));

    fs::write(&file, b"{ not json").unwrap();
    assert!(Recent::load(&file).folders.is_empty(), "a broken file starts fresh");
    assert!(Recent::load(&d.join("missing.json")).folders.is_empty());

    let mut gone = Recent::default();
    gone.add(d.join("deleted-folder"));
    assert_eq!(gone.last_existing(), None, "folders that are gone are skipped");
}

#[test]
fn single_notes_are_listed_for_opening() {
    use onecoat_viewer::browse::list_notes;
    let d = tmp("notes");
    touch(&d.join("b lecture.xnote"));
    touch(&d.join("A first.XNOTE"));
    touch(&d.join(".hidden.xnote"));
    touch(&d.join("readme.txt"));
    touch(&d.join("sub/deeper.xnote"));
    let n = list_notes(&d);
    assert_eq!(n.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["A first", "b lecture"]);
    assert_eq!(n[0].1, d.join("A first.XNOTE"));
}

#[test]
fn files_of_a_kind_are_listed_for_picking() {
    let d = std::env::temp_dir().join(format!("onecoat-browse-pick-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("sub")).unwrap();
    for n in ["b.pdf", "A.PDF", "c.txt", ".hidden.pdf", "photo.JPG", "x.xnote"] {
        std::fs::write(d.join(n), b"x").unwrap();
    }
    let names = |exts: &[&str]| onecoat_viewer::browse::list_files(&d, exts).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
    assert_eq!(names(&["pdf"]), ["A.PDF", "b.pdf"], "any case, sorted, no hidden files or folders");
    assert_eq!(names(&["png", "jpg"]), ["photo.JPG"]);
    std::fs::remove_dir_all(&d).unwrap();
}
