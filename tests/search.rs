//! Searching a note (src/search.rs): text boxes and the text of its PDF pages.

use onecoat_viewer::pdf::PdfDoc;
use onecoat_viewer::search::{find_all, find_in_items, find_in_page, PageText};
use serde_json::json;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

#[test]
fn matches_ignore_case_and_line_breaks() {
    assert_eq!(find_all("Hello World, hello again", "hello"), vec![(0, 5), (13, 5)]);
    assert_eq!(find_all("Straße und STRASSE", "straße"), vec![(0, 6)]);
    assert_eq!(find_all("Übung ÜBUNG übung", "übung").len(), 3, "umlauts fold too");
    assert_eq!(find_all("the quick\n  brown fox", "quick brown"), vec![(4, 13)], "a line break between the words still matches");
    assert_eq!(find_all("aaaa", "aa"), vec![(0, 2), (2, 2)], "matches do not overlap");
    assert!(find_all("anything", "").is_empty() && find_all("anything", "   ").is_empty());
    assert!(find_all("", "x").is_empty());
}

#[test]
fn text_boxes_are_found_by_their_text() {
    let items = vec![
        json!({"kind": "text", "pos": [0, 0], "width": 100, "text": "Lecture 3: Fourier"}),
        json!({"kind": "stroke", "samples": [[0, 0, 0.5]]}),
        json!({"kind": "text", "pos": [0, 50], "width": 100, "text": "fourier series"}),
        json!({"kind": "text", "pos": [0, 90], "width": 100, "text": "Laplace"}),
    ];
    assert_eq!(find_in_items(&items, "FOURIER"), vec![0, 2]);
    assert!(find_in_items(&items, "taylor").is_empty());
}

#[test]
fn pdf_page_text_is_read_with_where_each_letter_is() {
    let pdf = PdfDoc::open(std::fs::read(format!("{FIX}/source.pdf")).unwrap()).unwrap();
    let t = pdf.page_text(0);
    assert!(t.text.contains("Hello PDF"), "{:?}", t.text);
    assert_eq!(t.text.chars().count(), t.boxes.len());
    let hits = find_in_page(&t, "hello pdf");
    assert_eq!(hits.len(), 1, "{hits:?}");
    let b = hits[0];
    // "Hello PDF" is set at x = 60 pt, baseline 100 pt from the bottom, 24 pt, on a 300 × 400 page.
    assert!((b[0] - 0.2).abs() < 0.02, "left edge {b:?}");
    assert!(b[3] > 0.74 && b[3] < 0.78, "bottom just under the baseline {b:?}");
    assert!(b[1] > 0.65 && b[1] < 0.74, "top a letter's height above {b:?}");
    assert!(b[2] > 0.45 && b[2] < 0.75, "right edge after nine letters {b:?}");
    assert!(pdf.page_text(1).text.is_empty(), "a page without text");
    assert!(pdf.page_text(9).text.is_empty(), "a page the PDF does not have");
}

#[test]
fn a_match_over_two_lines_gives_a_box_per_line() {
    let mut t = PageText::default();
    for (i, c) in "ab\ncd".chars().enumerate() {
        t.text.push(c);
        t.boxes.push(match i {
            0 => [0.1, 0.1, 0.2, 0.2],
            1 => [0.2, 0.1, 0.3, 0.2],
            2 => [0.0; 4],
            3 => [0.1, 0.3, 0.2, 0.4],
            _ => [0.2, 0.3, 0.3, 0.4],
        });
    }
    assert_eq!(find_in_page(&t, "b c"), vec![[0.2, 0.1, 0.3, 0.2], [0.1, 0.3, 0.2, 0.4]]);
}

#[test]
fn pdf_boxes_land_where_the_page_shows_them() {
    use onecoat_viewer::note::Room;
    use onecoat_viewer::search::pdf_box_on_page;
    let b = [0.1, 0.2, 0.3, 0.25];
    let near = |a: [f64; 4], e: [f64; 4]| a.iter().zip(e).all(|(x, y)| (x - y).abs() < 1e-9);
    assert!(near(pdf_box_on_page(b, 0, (1000.0, 2000.0), &[]), [100.0, 400.0, 300.0, 500.0]));
    // A quarter turn clockwise: the left edge becomes the top, the top the right edge.
    assert!(near(pdf_box_on_page(b, 1, (2000.0, 1000.0), &[]), [1500.0, 100.0, 1600.0, 300.0]));
    assert!(near(pdf_box_on_page(b, 2, (1000.0, 2000.0), &[]), [700.0, 1500.0, 900.0, 1600.0]));
    assert!(near(pdf_box_on_page(b, 3, (2000.0, 1000.0), &[]), [400.0, 700.0, 500.0, 900.0]));
    // Room inserted above the box pushes it down; room below it leaves it.
    let room = |at, size| Room { at, size, sideways: false };
    assert!(near(pdf_box_on_page(b, 0, (1000.0, 2000.0), &[room(200.0, 300.0)]), [100.0, 700.0, 300.0, 800.0]));
    assert!(near(pdf_box_on_page(b, 0, (1000.0, 2000.0), &[room(1500.0, 300.0)]), [100.0, 400.0, 300.0, 500.0]));
}
