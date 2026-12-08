//! The shortcuts printed as a PDF ("Shortcuts ausdrucken").

use onecoat_viewer::pdf::PdfDoc;
use onecoat_viewer::shortcutpdf::cheat_sheet;

#[test]
fn the_sheet_is_a_pdf_that_lists_the_shortcuts() {
    let rows = vec![("Überschrift 1".to_string(), "Ctrl+1".to_string()), ("Fett (größer)".to_string(), "Ctrl+B".to_string())];
    let bytes = cheat_sheet("Meine Tastenkürzel", &rows);
    let doc = PdfDoc::open(bytes).expect("a readable PDF");
    assert_eq!(doc.page_count(), 1);
    let text: String = doc.page_text(0).text;
    for s in ["Tastenkürzel", "Überschrift 1", "berschrift 1", "Ctrl+1", "Ctrl+B", "(gr"] {
        assert!(text.contains(s), "{s:?} missing in {text:?}");
    }
}

#[test]
fn many_shortcuts_run_onto_more_pages() {
    let rows: Vec<(String, String)> = (0..120).map(|i| (format!("Aktion {i}"), format!("Ctrl+{i}"))).collect();
    let doc = PdfDoc::open(cheat_sheet("T", &rows)).unwrap();
    assert!(doc.page_count() >= 3);
    let all: String = (0..doc.page_count()).map(|p| doc.page_text(p).text).collect();
    assert!(all.contains("Aktion 0") && all.contains("Aktion 119"));
}

#[test]
fn odd_characters_do_not_break_it() {
    let rows = vec![("a (b) \\ c".to_string(), "Ctrl+)".to_string()), ("日本".to_string(), "€".to_string())];
    let doc = PdfDoc::open(cheat_sheet("x", &rows)).unwrap();
    assert!(doc.page_text(0).text.contains("a (b) \\ c"));
}

#[test]
fn the_sheet_asks_to_be_printed_when_opened() {
    let bytes = cheat_sheet("T", &[("a".to_string(), "b".to_string())]);
    let s = String::from_utf8_lossy(&bytes);
    assert!(s.contains("/OpenAction") && s.contains("this.print"), "browsers' PDF viewers open the print dialog");
    let doc = PdfDoc::open(bytes).expect("still a readable PDF");
    assert_eq!(doc.page_count(), 1);
}
