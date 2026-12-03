//! Notes that annotate a PDF: the embedded `assets/source.pdf`, the page each note page shows, its
//! turn, the room inserted into it and its margins (docs/xnote-format/02; Room.kt, PageMargins.kt).

use onecoat_viewer::note::{Note, Room};
use onecoat_viewer::pdf::{bands, Band, PdfDoc};

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

#[test]
fn a_pdf_note_carries_its_pdf_and_page_geometry() {
    let n = Note::open(format!("{FIX}/pdf.xnote")).unwrap();
    assert!(n.pdf.as_ref().unwrap().starts_with(b"%PDF"), "the embedded PDF");
    let (p0, p1, p2) = (&n.pages[0], &n.pages[1], &n.pages[2]);
    assert_eq!(p0.pdf_page, Some(0));
    assert_eq!(p1.pdf_page, Some(1));
    assert_eq!(p2.pdf_page, None);
    assert_eq!((p0.pdf_turn, p1.pdf_turn), (0, 1));
    assert_eq!(p1.rooms, vec![Room { at: 200.0, size: 100.0, sideways: false }]);
    // The source size leaves the inserted room out: that is the size the PDF page fills.
    let (sw, sh) = p1.source_size();
    assert!((sw - 625.0).abs() < 1e-6 && (sh - 833.333).abs() < 1e-2, "{sw} x {sh}");
    // Margins, as content px [left, top, right, bottom], fractions of the source size; a page's own
    // value wins over the note's (the note sets left 0.1, page 1 sets left 0 and right 0.5).
    assert!((p0.insets[0] - 62.5).abs() < 1e-6 && p0.insets[2] == 0.0, "{:?}", p0.insets);
    assert_eq!(p1.insets[0], 0.0);
    assert!((p1.insets[2] - 312.5).abs() < 1e-6, "{:?}", p1.insets);
    assert!((p2.insets[0] - 62.5).abs() < 1e-6, "margins apply to plain pages too");
}

#[test]
fn a_note_without_a_pdf_has_none() {
    let n = Note::open(format!("{FIX}/basic.xnote")).unwrap();
    assert!(n.pdf.is_none());
    assert_eq!(n.pages[0].insets, [0.0; 4]);
}

#[test]
fn room_splits_the_pdf_into_bands_like_xnotes() {
    let r = |at, size, sideways| Room { at, size, sideways };
    assert_eq!(bands(&[], 500.0, false), vec![Band { from: 0.0, to: 500.0, shift: 0.0 }]);
    assert_eq!(
        bands(&[r(200.0, 100.0, false)], 833.0, false),
        vec![Band { from: 0.0, to: 200.0, shift: 0.0 }, Band { from: 200.0, to: 833.0, shift: 100.0 }]
    );
    // Display positions: the second room opens at display 400, which is source 400 - 50 = 350.
    assert_eq!(
        bands(&[r(100.0, 50.0, false), r(400.0, 20.0, false)], 600.0, false),
        vec![Band { from: 0.0, to: 100.0, shift: 0.0 }, Band { from: 100.0, to: 350.0, shift: 50.0 }, Band { from: 350.0, to: 600.0, shift: 70.0 }]
    );
    assert_eq!(bands(&[r(100.0, 50.0, true)], 600.0, false).len(), 1, "sideways room does not cut across");
    assert_eq!(bands(&[r(0.0, 30.0, false)], 300.0, false), vec![Band { from: 0.0, to: 300.0, shift: 30.0 }], "room at the very top");
}

fn px(img: &onecoat_viewer::pdf::Rendered, x: usize, y: usize) -> [u8; 4] {
    let i = (y * img.width + x) * 4;
    [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
}

#[test]
fn pdf_pages_render_where_they_should() {
    let doc = PdfDoc::open(std::fs::read(format!("{FIX}/source.pdf")).unwrap()).unwrap();
    assert_eq!(doc.page_count(), 2);
    let img = doc.render(0, 0, 300, 400).unwrap();
    assert_eq!((img.width, img.height), (300, 400));
    // The square is at PDF (50..150, 250..350), y up: on screen x 50..150, y 50..150.
    assert!(px(&img, 100, 100)[0] < 40, "inside the square: {:?}", px(&img, 100, 100));
    assert!(px(&img, 250, 30)[0] > 240, "paper: {:?}", px(&img, 250, 30));
    let red = doc.render(1, 0, 150, 200).unwrap();
    assert_eq!((red.width, red.height), (150, 200), "scaled to the size asked for");
    let c = px(&red, 75, 100);
    assert!(c[0] > 200 && c[1] < 60 && c[2] < 60, "page 2 is red: {c:?}");
    assert!(doc.render(5, 0, 10, 10).is_none(), "no such page");
    assert!(PdfDoc::open(b"not a pdf".to_vec()).is_err());
}

#[test]
fn a_turned_page_is_turned_clockwise() {
    let doc = PdfDoc::open(std::fs::read(format!("{FIX}/source.pdf")).unwrap()).unwrap();
    // One quarter turn clockwise: the page is 400 wide, 300 tall; the top-left square goes top-right.
    let img = doc.render(0, 1, 400, 300).unwrap();
    assert_eq!((img.width, img.height), (400, 300));
    assert!(px(&img, 300, 100)[0] < 40, "square moved to the top right: {:?}", px(&img, 300, 100));
    assert!(px(&img, 100, 100)[0] > 240, "top left is paper now: {:?}", px(&img, 100, 100));
    let half = doc.render(0, 2, 300, 400).unwrap();
    assert!(px(&half, 200, 300)[0] < 40, "half a turn: square at the bottom right");
}
