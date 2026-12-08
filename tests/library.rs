//! The folder tree on the left: folders that hold notes, their colours, the notes in each.

use std::fs;
use std::path::{Path, PathBuf};
use onecoat_viewer::library::{fingerprint, scan, Folder};

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("xv-lib-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn touch(p: &Path) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, b"x").unwrap();
}

fn names(f: &Folder) -> Vec<String> {
    f.children.iter().map(|c| c.name.clone()).collect()
}

#[test]
fn builds_a_tree_of_folders_that_hold_notes() {
    let r = tmp("tree");
    touch(&r.join("Top note.xnote"));
    touch(&r.join("Notebook B/Section 1/b.xnote"));
    touch(&r.join("Notebook B/Section 1/A page.XNOTE"));
    touch(&r.join("Notebook B/Section 1/Deeper/c.xnote"));
    touch(&r.join("Notebook B/Section 2/readme.txt"));
    touch(&r.join("Notebook A/Sec/x.xnote"));
    touch(&r.join(".hidden/secret.xnote"));
    touch(&r.join("Photos/cat.png"));
    fs::create_dir_all(r.join("Empty")).unwrap();

    let lib = scan(&r);
    assert_eq!(lib.notes.iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["Top note"]);
    // An empty folder shows (one just made waits there for its first note); hidden folders and
    // ones holding only other files do not.
    assert_eq!(names(&lib), ["Empty", "Notebook A", "Notebook B"], "sorted; no hidden or note-less folders");
    let b = &lib.children[2];
    assert_eq!(names(b), ["Section 1"], "Section 2 has no notes");
    let s1 = &b.children[0];
    // Listed as made (tests/noteorder.rs); these two are made a moment apart, in either order.
    let mut titles: Vec<&str> = s1.notes.iter().map(|n| n.title.as_str()).collect();
    titles.sort_unstable();
    assert_eq!(titles, ["A page", "b"]);
    assert_eq!(names(s1), ["Deeper"]);
    assert_eq!(lib.count(), 5);
}

#[test]
fn colours_come_from_the_xnotes_sidecar() {
    let r = tmp("colors");
    touch(&r.join("NB/Sec/a.xnote"));
    touch(&r.join("Other/b.xnote"));
    fs::create_dir_all(r.join(".xnote")).unwrap();
    // xnotes writes #rrggbb; #aarrggbb (alpha first) is also accepted.
    fs::write(r.join(".xnote/colors.json"), r##"{"version":1,"colors":{"NB":"#e8473b","Other":"#ff2b88d8"}}"##).unwrap();
    let lib = scan(&r);
    assert_eq!(lib.children[0].color, Some([232, 71, 59, 255]));
    assert_eq!(lib.children[1].color, Some([43, 136, 216, 255]));
    assert_eq!(lib.children[0].children[0].color, None);
}

#[test]
fn fingerprint_changes_when_a_note_changes_and_only_then() {
    let r = tmp("fp");
    touch(&r.join("NB/a.xnote"));
    let a = fingerprint(&r);
    assert_eq!(a, fingerprint(&r));
    touch(&r.join("NB/b.xnote"));
    let b = fingerprint(&r);
    assert_ne!(a, b, "a new note");
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(r.join("NB/a.xnote"), b"longer content").unwrap();
    assert_ne!(b, fingerprint(&r), "an edited note");
    let c = fingerprint(&r);
    touch(&r.join("NB/notes.txt"));
    assert_eq!(c, fingerprint(&r), "other files do not count");
}

#[test]
fn titles_with_umlauts_where_the_extension_would_be_do_not_break() {
    use onecoat_viewer::library::title_of;
    assert_eq!(title_of("OneCoat Übung"), "OneCoat Übung", "no extension, an Ü where '.xnote' would start");
    assert_eq!(title_of("OneCoat Übung.xnote"), "OneCoat Übung");
    assert_eq!(title_of("Ärger.XCANVAS"), "Ärger");
    assert_eq!(title_of("ÜÜÜ"), "ÜÜÜ");
    assert_eq!(title_of("abÜxnote"), "abÜxnote");
}

mod rows {
    use super::*;
    use onecoat_viewer::library::{rows, Row};

    fn folder(name: &str, color: Option<[u8; 4]>, children: Vec<Folder>) -> Folder {
        Folder { name: name.into(), path: PathBuf::from("/v").join(name), color, notes: vec![], children }
    }

    #[test]
    fn folders_of_the_vault_and_subfolders_below_them() {
        let red = Some([200, 0, 0, 255]);
        let blue = Some([0, 0, 200, 255]);
        let vault = Folder {
            name: "vault".into(),
            path: "/v".into(),
            color: None,
            notes: vec![],
            children: vec![folder("A", red, vec![folder("A1", blue, vec![folder("A1x", None, vec![])])]), folder("B", None, vec![folder("B1", blue, vec![])])],
        };
        let r: Vec<Row> = rows(&vault);
        let short: Vec<(&str, usize, bool, Option<[u8; 4]>)> = r.iter().map(|x| (x.folder.name.as_str(), x.depth, x.sub, x.color)).collect();
        assert_eq!(
            short,
            [
                ("vault", 0, false, None),
                ("A", 1, false, red),
                ("A1", 2, true, red), // a subfolder takes its folder's colour, not its own
                ("A1x", 3, true, red),
                ("B", 1, false, None),
                ("B1", 2, true, None), // the folder above has none: neither has the subfolder
            ]
        );
    }
}
