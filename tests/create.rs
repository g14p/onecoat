//! New notes, notes from a PDF, and new folders (the "+ Add note" / "+ Add folder" buttons).

use onecoat_viewer::create::{blank_note, blank_portrait_note, free_name, new_folder, pdf_note, write_note};
use onecoat_viewer::note::Note;
use std::path::PathBuf;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("onecoat-create-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_blank_note_is_one_landscape_a4_page() {
    let bytes = blank_note("2026-12-04T10:00:00Z");
    let n = Note::from_bytes(&bytes).unwrap();
    assert_eq!(n.pages.len(), 1);
    assert!((n.pages[0].width - 1753.937).abs() < 0.01 && (n.pages[0].height - 1240.157).abs() < 0.01, "297 x 210 mm at 150 dpi");
    // The xnotes app adds pages to it in the same size and orientation.
    let doc = onecoat_viewer::doc::Doc::from_bytes(&bytes).unwrap();
    assert_eq!(doc.manifest["new_page_size"]["size"], "a4");
    assert_eq!(doc.manifest["new_page_size"]["orientation"], "landscape");
    assert_eq!(n.created.as_deref(), Some("2026-12-04T10:00:00Z"));
    assert!(n.pdf.is_none());
    assert_eq!(n.dpi, 150.0);
}

#[test]
fn a_pdf_note_has_a_page_per_pdf_page_sized_like_it() {
    let pdf = std::fs::read(format!("{FIX}/source.pdf")).unwrap();
    let n = Note::from_bytes(&pdf_note(pdf.clone(), "2026-12-04T10:00:00Z").unwrap()).unwrap();
    assert_eq!(n.pages.len(), 2);
    for (i, p) in n.pages.iter().enumerate() {
        assert_eq!(p.pdf_page, Some(i));
        assert!(p.width > 100.0 && p.height > 100.0);
    }
    assert_eq!(n.pdf.as_deref().map(|b| b.as_slice()), Some(pdf.as_slice()));
    // The sizes follow the PDF's at 150 dpi: points / 72 * 150.
    let doc = onecoat_viewer::pdf::PdfDoc::open(pdf).unwrap();
    let (w, h) = doc.page_size(0).unwrap();
    assert!((n.pages[0].width - w / 72.0 * 150.0).abs() < 0.01);
    assert!((n.pages[0].height - h / 72.0 * 150.0).abs() < 0.01);
}

#[test]
fn what_is_no_pdf_is_refused() {
    assert!(pdf_note(b"hello".to_vec(), "2026-12-04T10:00:00Z").is_err());
}

#[test]
fn names_are_never_taken_twice() {
    let d = tmp("names");
    assert_eq!(free_name(&d, "Untitled", ".xnote"), "Untitled.xnote");
    let a = write_note(&d, "Untitled", &blank_note("x")).unwrap();
    let b = write_note(&d, "Untitled", &blank_note("x")).unwrap();
    assert_eq!(a.file_name().unwrap(), "Untitled.xnote");
    assert_eq!(b.file_name().unwrap(), "Untitled 2.xnote");
    assert_eq!(free_name(&d, "Untitled", ".xnote"), "Untitled 3.xnote");
    assert!(Note::open(&b).is_ok());
    // Nothing half-written or temporary is left beside them.
    let names: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn a_title_is_cleaned_into_a_file_name() {
    let d = tmp("clean");
    let p = write_note(&d, "  Report: Q4/2026 ", &blank_note("x")).unwrap();
    assert_eq!(p.file_name().unwrap(), "Report: Q4-2026.xnote");
    let p = write_note(&d, ".hidden", &blank_note("x")).unwrap();
    assert_eq!(p.file_name().unwrap(), "hidden.xnote");
    let p = write_note(&d, "   ", &blank_note("x")).unwrap();
    assert_eq!(p.file_name().unwrap(), "Untitled.xnote");
}

#[test]
fn new_folders_get_free_names_and_show_in_the_library() {
    let d = tmp("folders");
    let a = new_folder(&d, "New folder").unwrap();
    let b = new_folder(&d, "New folder").unwrap();
    assert_eq!(a.file_name().unwrap(), "New folder");
    assert_eq!(b.file_name().unwrap(), "New folder 2");
    assert!(a.is_dir() && b.is_dir());
    // An empty folder is shown, so a note can be put into it; one holding only other files is not.
    std::fs::create_dir(d.join("photos")).unwrap();
    std::fs::write(d.join("photos").join("a.jpg"), b"x").unwrap();
    let lib = onecoat_viewer::library::scan(&d);
    let names: Vec<&str> = lib.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["New folder", "New folder 2"]);
}

#[test]
fn a_portrait_note_is_one_upright_a4_page() {
    let bytes = blank_portrait_note("x");
    let n = Note::from_bytes(&bytes).unwrap();
    assert!((n.pages[0].width - 1240.157).abs() < 0.01 && (n.pages[0].height - 1753.937).abs() < 0.01);
    let doc = onecoat_viewer::doc::Doc::from_bytes(&bytes).unwrap();
    assert_eq!(doc.manifest["new_page_size"]["orientation"], "portrait");
}

#[test]
fn a_blank_note_takes_text_boxes() {
    // The reason new notes have pages: typed text (a canvas has none in the xnotes app).
    let mut doc = onecoat_viewer::doc::Doc::from_bytes(&blank_note("x")).unwrap();
    assert!(!doc.is_canvas());
    let text = serde_json::json!({"kind": "text", "x": 100, "y": 100, "width": 400, "text": "Hallo"});
    onecoat_viewer::ops::Op::Add { page: 0, at: 0, item: text }.apply(&mut doc).unwrap();
    let back = Note::from_bytes(&doc.to_bytes().unwrap()).unwrap();
    assert_eq!(back.pages[0].items.len(), 1);
}

#[test]
fn new_folders_take_onenotes_section_colours_in_turn() {
    use onecoat_viewer::create::{next_section_color, SECTION_COLORS};
    let d = tmp("sectioncolors");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    // OneNote's order: green, yellow, teal, purple, orange, …, then from the start again.
    let names: Vec<&str> = SECTION_COLORS.iter().map(|c| c.1).collect();
    assert_eq!(&names[..5], ["Green", "Yellow", "Teal", "Purple", "Orange"]);
    let mut got = vec![];
    for _ in 0..SECTION_COLORS.len() + 2 {
        got.push(next_section_color(&d));
        new_folder(&d, "New folder").unwrap();
    }
    let want: Vec<[u8; 4]> = (0..SECTION_COLORS.len() + 2).map(|i| SECTION_COLORS[i % SECTION_COLORS.len()].0).collect();
    assert_eq!(got, want);
    // Hidden folders (".onecoat", ".xnote") and files do not count.
    let e = tmp("sectioncolors-hidden");
    let _ = std::fs::remove_dir_all(&e);
    std::fs::create_dir_all(e.join(".onecoat")).unwrap();
    std::fs::write(e.join("a.xnote"), b"x").unwrap();
    assert_eq!(next_section_color(&e), SECTION_COLORS[0].0);
}
