//! Finding notes in a folder by name, text or the text of their PDF (the magnifier in the rail).

use onecoat_viewer::create::{blank_note, pdf_note, write_note};
use onecoat_viewer::finder::{search, Index, Place};
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("onecoat-finder-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A note whose one page holds text boxes with [texts].
fn note_with_text(dir: &Path, title: &str, texts: &[&str]) -> PathBuf {
    let items: Vec<_> = texts.iter().enumerate().map(|(i, t)| json!({"kind": "text", "pos": [10, 10 + 40 * i], "width": 300, "text": t})).collect();
    let m = json!({"format": "xnote", "dpi": 150, "pages": [{"width": 1240, "height": 1754, "items": items}]});
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut out);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(m.to_string().as_bytes()).unwrap();
        z.finish().unwrap();
    }
    write_note(dir, title, &out.into_inner()).unwrap()
}

fn library(name: &str) -> PathBuf {
    let d = tmp(name);
    note_with_text(&d, "Quarterly meeting", &["Agenda", "Budget für das Jahr"]);
    note_with_text(&d, "Groceries", &["Milk, eggs", "Ärger mit dem Vermieter"]);
    std::fs::create_dir(d.join("Work")).unwrap();
    note_with_text(&d.join("Work"), "Ideas", &["A faster search, like ripgrep"]);
    let pdf = std::fs::read(format!("{FIX}/source.pdf")).unwrap();
    write_note(&d.join("Work"), "Paper", &pdf_note(pdf, "x").unwrap()).unwrap();
    write_note(&d, "Empty", &blank_note("x")).unwrap();
    d
}

fn titles(hits: &[onecoat_viewer::finder::Hit]) -> Vec<String> {
    hits.iter().map(|h| h.title.clone()).collect()
}

#[test]
fn finds_by_name_text_and_pdf_text() {
    let d = library("kinds");
    let mut ix = Index::default();
    assert_eq!(ix.refresh(&d), 5);
    let docs = ix.docs();

    let h = search(&docs, &d, "meeting", 50);
    assert_eq!(titles(&h), ["Quarterly meeting"]);
    assert_eq!(h[0].place, Place::Name);

    let h = search(&docs, &d, "ripgrep", 50);
    assert_eq!(titles(&h), ["Ideas"]);
    assert_eq!(h[0].place, Place::Text);
    assert!(h[0].snippet.contains("ripgrep"), "{}", h[0].snippet);

    let h = search(&docs, &d, "hello pdf", 50);
    assert_eq!(titles(&h), ["Paper"]);
    assert_eq!(h[0].place, Place::Pdf(0));
}

#[test]
fn every_word_must_be_found_in_any_case() {
    let d = library("words");
    let mut ix = Index::default();
    ix.refresh(&d);
    let docs = ix.docs();
    assert_eq!(titles(&search(&docs, &d, "ÄRGER vermieter", 50)), ["Groceries"]);
    assert_eq!(titles(&search(&docs, &d, "budget quarterly", 50)), ["Quarterly meeting"], "a word in the name and one in the text");
    assert!(search(&docs, &d, "budget milk", 50).is_empty());
    assert!(search(&docs, &d, "   ", 50).is_empty());
}

#[test]
fn only_the_folder_searched_in_counts() {
    let d = library("within");
    let mut ix = Index::default();
    ix.refresh(&d);
    let docs = ix.docs();
    assert_eq!(titles(&search(&docs, &d.join("Work"), "a", 50)).len(), 2);
    assert!(search(&docs, &d.join("Work"), "milk", 50).is_empty());
}

#[test]
fn name_matches_come_first() {
    let d = tmp("rank");
    note_with_text(&d, "Notes", &["about ideas"]);
    note_with_text(&d, "Ideas", &["nothing"]);
    let mut ix = Index::default();
    ix.refresh(&d);
    assert_eq!(titles(&search(&ix.docs(), &d, "ideas", 50)), ["Ideas", "Notes"]);
}

#[test]
fn only_changed_notes_are_read_again() {
    let d = library("refresh");
    let mut ix = Index::default();
    assert_eq!(ix.refresh(&d), 5);
    assert_eq!(ix.refresh(&d), 0, "nothing changed");

    let p = d.join("Groceries.xnote");
    std::fs::remove_file(&p).unwrap();
    note_with_text(&d, "Groceries", &["Bread and butter, a longer list now"]);
    assert_eq!(ix.refresh(&d), 1);
    assert_eq!(titles(&search(&ix.docs(), &d, "butter", 50)), ["Groceries"]);

    std::fs::remove_file(d.join("Empty.xnote")).unwrap();
    ix.refresh(&d);
    assert_eq!(ix.docs().len(), 4, "a deleted note is forgotten");
}

#[test]
fn the_index_is_kept_between_runs() {
    let d = library("cache");
    let file = d.join(".cache").join("index.json");
    let mut ix = Index::default();
    ix.refresh(&d);
    ix.save(&file).unwrap();
    let mut again = Index::load(&file);
    assert_eq!(again.refresh(&d), 0, "nothing read again, the PDF's text included");
    assert_eq!(titles(&search(&again.docs(), &d, "hello pdf", 50)), ["Paper"]);
    // A cache that is not ours or not readable is simply started over.
    std::fs::write(&file, "garbage").unwrap();
    let mut fresh = Index::load(&file);
    assert_eq!(fresh.refresh(&d), 5);
}

#[test]
fn broken_notes_are_found_by_name_only() {
    let d = tmp("broken");
    std::fs::write(d.join("Scrap.xnote"), b"not a zip").unwrap();
    let mut ix = Index::default();
    ix.refresh(&d);
    assert_eq!(titles(&search(&ix.docs(), &d, "scrap", 50)), ["Scrap"]);
}

#[test]
fn a_pdf_note_added_later_is_found_after_the_next_update() {
    // The magnifier's index runs on its thread: a note imported while OneCoat runs must be found
    // without opening the folder again.
    let d = library("added-later");
    let cache = d.join("cache-index.json");
    let f = onecoat_viewer::finder::Finder::start(Some(cache), || {});
    let wait = |f: &onecoat_viewer::finder::Finder, v0: usize| {
        let t = std::time::Instant::now();
        while (f.version() <= v0 || f.busy()) && t.elapsed() < std::time::Duration::from_secs(10) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    let v = f.version();
    f.update(&d);
    wait(&f, v);
    let pdf = std::fs::read(format!("{FIX}/source.pdf")).unwrap();
    write_note(&d, "Imported", &pdf_note(pdf, "x").unwrap()).unwrap();
    let v = f.version();
    f.update(&d);
    wait(&f, v);
    let h = search(&f.docs(), &d, "Imported", 50);
    assert_eq!(titles(&h), ["Imported"], "by name");
    let docs = f.docs();
    let doc = docs.iter().find(|x| x.path.ends_with("Imported.xnote")).expect("indexed");
    assert!(!doc.pdf.is_empty(), "its PDF text was read");
}

/// The magnifier searches the whole vault unless "only in this folder" is ticked (INTENTIONS 90).
#[test]
fn the_search_covers_the_whole_vault_by_default() {
    use onecoat_viewer::finder::scope_for;
    let (root, folder) = (Path::new("/v"), Path::new("/v/Work"));
    assert_eq!(scope_for(root, folder, false), root);
    assert_eq!(scope_for(root, folder, true), folder);
    let d = library("vault");
    let mut idx = Index::default();
    idx.refresh(&d);
    let docs = idx.docs();
    let from_top = search(&docs, &scope_for(&d, &d.join("Work"), false), "vermieter", 50);
    assert_eq!(titles(&from_top), ["Groceries"], "found outside the folder chosen");
    assert!(search(&docs, &scope_for(&d, &d.join("Work"), true), "vermieter", 50).is_empty());
}
