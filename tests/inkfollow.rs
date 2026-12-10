// SPDX-License-Identifier: GPL-3.0-or-later
//! Strokes on a line of typed text move with the line when an edit in OneCoat moves it
//! (INTENTIONS 122).

use onecoat_viewer::inkfollow::{follow, pair_paragraphs, Line, Mark};

fn line(page: usize, para: usize, nth: usize, top: f64) -> Line {
    Line { page, para, nth, top, bottom: top + 29.0, left: 40.0, right: 200.0 }
}

fn texts(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn unchanged_paragraphs_pair_up_around_an_inserted_one() {
    let p = pair_paragraphs(&texts(&["a", "Sinussatz", "c"]), &texts(&["a", "", "Sinussatz", "c"]));
    assert_eq!(p, vec![Some(0), Some(2), Some(3)]);
}

#[test]
fn a_split_paragraph_keeps_its_first_line_and_later_ones_pair() {
    // Enter in the middle of "ab": "a" and "b" now; "c" still pairs.
    let p = pair_paragraphs(&texts(&["ab", "c"]), &texts(&["a", "b", "c"]));
    assert_eq!(p, vec![Some(0), Some(2)]);
}

#[test]
fn a_circle_round_a_word_moves_down_with_its_line() {
    let old = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0)];
    let new = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0), line(0, 2, 0, 158.0)];
    let pairs = vec![Some(0), Some(2)];
    // A circle a little taller than the line, round "Sinussatz" on the second line.
    let marks = vec![Mark { page: 0, index: 7, rect: [50.0, 124.0, 120.0, 38.0] }];
    assert_eq!(follow(&old, &new, &pairs, &marks), vec![(0, 7, 29.0)]);
}

#[test]
fn ink_on_unmoved_lines_and_free_drawings_stay() {
    let old = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0)];
    let new = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0), line(0, 2, 0, 158.0)];
    let pairs = vec![Some(0), Some(2)];
    let marks = vec![
        // On the first line, which did not move.
        Mark { page: 0, index: 1, rect: [50.0, 100.0, 80.0, 28.0] },
        // A drawing several lines tall beside the text.
        Mark { page: 0, index: 2, rect: [400.0, 90.0, 200.0, 150.0] },
        // Between the lines, on none of them mostly.
        Mark { page: 0, index: 3, rect: [50.0, 300.0, 80.0, 20.0] },
    ];
    assert!(follow(&old, &new, &pairs, &marks).is_empty());
}

#[test]
fn a_line_pushed_onto_the_next_page_leaves_its_ink() {
    let old = vec![line(0, 0, 0, 1000.0)];
    let new = vec![line(1, 1, 0, 118.0)];
    let marks = vec![Mark { page: 0, index: 0, rect: [50.0, 1000.0, 80.0, 29.0] }];
    assert!(follow(&old, &new, &[Some(1)], &marks).is_empty());
}

#[test]
fn a_highlight_moves_up_when_a_line_above_goes() {
    let old = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0), line(0, 2, 0, 158.0)];
    let new = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0)];
    let pairs = vec![Some(0), None, Some(1)];
    let marks = vec![Mark { page: 0, index: 4, rect: [35.0, 165.0, 170.0, 18.0] }];
    assert_eq!(follow(&old, &new, &pairs, &marks), vec![(0, 4, -29.0)]);
}

/// Handwriting beside the text, level with a line, is not on the line: it stays whole
/// (the formulas right of the owner's list in "C2 Math").
#[test]
fn handwriting_beside_a_line_stays() {
    let old = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0)];
    let new = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 158.0)];
    let marks = vec![
        Mark { page: 0, index: 0, rect: [600.0, 130.0, 40.0, 25.0] },
        // Reaching a little past the words, as a circle does: it follows.
        Mark { page: 0, index: 1, rect: [30.0, 126.0, 190.0, 34.0] },
    ];
    assert_eq!(follow(&old, &new, &[Some(0), Some(1)], &marks), vec![(0, 1, 29.0)]);
}

/// An empty line (or one of spaces) has no words for ink to mark: ink there stays.
#[test]
fn ink_on_an_empty_line_stays() {
    let mut empty = line(0, 0, 0, 100.0);
    (empty.left, empty.right) = (0.0, 0.0);
    let old = vec![empty];
    let mut moved = empty;
    moved.top += 29.0;
    moved.bottom += 29.0;
    let marks = vec![Mark { page: 0, index: 0, rect: [0.0, 100.0, 10.0, 20.0] }];
    assert!(follow(&old, &[moved], &[Some(0)], &marks).is_empty());
}

/// A circle drawn round a word sits low in the line box (the letters fill its lower part): it
/// still follows, as long as its middle is on the line (the owner's circle round "Sinussatz").
#[test]
fn a_circle_low_in_the_line_follows() {
    let old = vec![line(0, 0, 0, 908.3)];
    let new = vec![line(0, 0, 0, 937.6)];
    let marks = vec![Mark { page: 0, index: 293, rect: [30.0, 916.7, 172.6, 37.6] }];
    assert_eq!(follow(&old, &new, &[Some(0)], &marks).len(), 1);
}

/// Only visible characters can carry ink: a line of spaces, tabs, a form feed (page break) and
/// zero-width characters has no words, so nothing on it moves (the owner's rule, INTENTIONS 122).
#[test]
fn invisible_characters_carry_no_ink() {
    use onecoat_viewer::flowlayout::{layout, LayoutOptions, PageBox};
    let mut flow = onecoat_viewer::flow::TextFlow::default();
    let xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:version=\"1.2\"><office:body><office:text><text:p>   \t\u{c}\u{200b}\u{feff}\u{2060}   </text:p><text:p>  word  </text:p></office:text></office:body></office:document-content>";
    assert!(onecoat_viewer::flow::read_into(&mut flow, xml.as_bytes()));
    let fonts = onecoat_viewer::flowfonts::Fonts::new(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts"));
    let frame = layout(&flow, &[PageBox { width: 1240.0, height: 1754.0 }], 150, &fonts, &LayoutOptions::default());
    let lines = onecoat_viewer::inkfollow::lines_of(&frame);
    assert_eq!(lines[0].left, lines[0].right, "no visible characters: {:?}", lines[0]);
    assert!(lines[1].right - lines[1].left > 20.0 && lines[1].right - lines[1].left < 120.0, "only \"word\": {:?}", lines[1]);
}
