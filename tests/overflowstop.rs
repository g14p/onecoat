// SPDX-License-Identifier: GPL-3.0-or-later
//! Enter on a full page eats blank lines below the caret on that page before text is pushed on
//! to the next page (the owner's examples, INTENTIONS 123).

use onecoat_viewer::flow::{read_into, TextFlow};
use onecoat_viewer::flowfonts::Fonts;
use onecoat_viewer::flowlayout::{layout, FlowFrame, LayoutOptions, PageBox};
use onecoat_viewer::overflowstop::eat_blanks;

fn fonts() -> Fonts {
    Fonts::new(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts"))
}

/// A flow of plain paragraphs.
fn flow(paras: &[&str]) -> TextFlow {
    let body: String = paras.iter().map(|p| format!("<text:p>{p}</text:p>")).collect();
    let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:version=\"1.2\"><office:body><office:text>{body}</office:text></office:body></office:document-content>");
    let mut f = TextFlow::default();
    assert!(read_into(&mut f, xml.as_bytes()));
    f
}

fn texts(f: &TextFlow) -> Vec<String> {
    f.paragraphs.iter().map(|p| p.plain_text()).collect()
}

/// Pages holding [lines] lines of 12 pt text each (20 mm margins at 150 dpi), two of them.
fn pages(lines: usize) -> impl Fn(&TextFlow) -> FlowFrame {
    let f = fonts();
    let h = 2.0 * 118.110_236 + lines as f64 * 29.296_875 + 1.0;
    move |flow: &TextFlow| layout(flow, &[PageBox { width: 1240.0, height: h }, PageBox { width: 1240.0, height: h }], 150, &f, &LayoutOptions::default())
}

/// Enter at the end of paragraph [at]: a new empty paragraph after it, the caret in it.
fn enter(f: &TextFlow, at: usize) -> TextFlow {
    let mut g = f.clone();
    g.paragraphs.insert(at + 1, flow(&[""]).paragraphs.remove(0));
    g
}

fn page_of(frame: &FlowFrame, para: usize) -> usize {
    frame.pages.iter().position(|p| p.lines.iter().any(|l| l.para_index == para)).unwrap()
}

#[test]
fn enter_after_heading1_eats_the_blank_line_at_the_bottom() {
    let lay = pages(6);
    let before = flow(&["", "heading1", "", "", "heading2", "", "next page"]);
    assert_eq!(page_of(&lay(&before), 6), 1, "the example page is full");
    let mut after = enter(&before, 1);
    assert_eq!(eat_blanks(&before, &mut after, 2, &lay), 1);
    assert_eq!(texts(&after), ["", "heading1", "", "", "", "heading2", "next page"]);
    let f = lay(&after);
    assert_eq!(page_of(&f, 5), 0, "heading2 one line down, still on its page");
    assert_eq!(page_of(&f, 6), 1, "the next page starts as it did");
    assert_eq!(f.pages[1].lines[0].para_index, 6);
}

#[test]
fn enter_again_eats_the_line_before_heading2_so_only_the_caret_moves() {
    let lay = pages(6);
    let before = flow(&["", "heading1", "", "", "", "heading2", "next page"]);
    let mut after = enter(&before, 2);
    assert_eq!(eat_blanks(&before, &mut after, 3, &lay), 1);
    assert_eq!(texts(&after), ["", "heading1", "", "", "", "heading2", "next page"]);
    assert_eq!(page_of(&lay(&after), 5), 0);
}

#[test]
fn with_no_blank_line_below_the_caret_the_text_overflows() {
    let lay = pages(8);
    let before = flow(&["Text", "Text2", "Text3", "", "Text4", "Text5", "Text6", "Text7"]);
    let mut after = enter(&before, 4);
    assert_eq!(eat_blanks(&before, &mut after, 5, &lay), 0, "the blank line is above the caret");
    assert_eq!(texts(&after).len(), 9);
    assert_eq!(page_of(&lay(&after), 8), 1, "Text7 goes on to the next page");
}

#[test]
fn enter_on_the_last_line_overflows() {
    let lay = pages(6);
    let before = flow(&["a", "", "b", "", "", "x"]);
    let mut after = enter(&before, 5);
    assert_eq!(eat_blanks(&before, &mut after, 6, &lay), 0);
    assert_eq!(texts(&after).len(), 7);
}

#[test]
fn with_room_on_the_page_nothing_is_eaten() {
    let lay = pages(6);
    let before = flow(&["a", "", "b", ""]);
    let mut after = enter(&before, 0);
    assert_eq!(eat_blanks(&before, &mut after, 1, &lay), 0);
    assert_eq!(texts(&after), ["a", "", "", "b", ""]);
}

/// Spaces and tabs are blank too; a line with a visible character is not.
#[test]
fn lines_of_spaces_are_blank_and_words_are_not() {
    let lay = pages(6);
    let before = flow(&["h1", "x", "   ", "h2", "y", "z"]);
    let mut after = enter(&before, 0);
    assert_eq!(eat_blanks(&before, &mut after, 1, &lay), 1);
    assert_eq!(texts(&after), ["h1", "", "x", "h2", "y", "z"]);
}

/// Enter doesn't eat a blank line when that brings text closer to a drawing than allowed; a blank
/// line higher up that harms nothing is eaten instead (INTENTIONS 162, md/stroke-text-overlap.md).
#[test]
fn enter_eats_no_blank_line_that_would_push_text_into_a_drawing() {
    use onecoat_viewer::inkfollow::{harm, Ink, Mark, Sheet};
    let lay = pages(8);
    let before = flow(&["", "heading1", "", "", "heading2", "", "", "", "next page"]);
    let old = lay(&before);
    assert_eq!(page_of(&old, 8), 1, "the example page is full");
    let line = |para: usize| old.pages[0].lines.iter().find(|l| l.para_index == para).unwrap();
    // A drawing on the two blank lines at the bottom, a line and a bit below heading2, with no room
    // below it on the page.
    let (top, bottom) = (line(6).top + 8.0, line(7).bottom - 2.0);
    let marks = [Mark { page: 0, index: 0, rect: [118.0, top, 300.0, bottom - top] }];
    let sheets = [Sheet { width: 1240.0, height: line(7).bottom + 1.0, fixed: false }];
    let ink = Ink { marks: &marks, pictures: &[], sheets: &sheets, clearance: 12.0 };
    let harmed = |after: &TextFlow| harm(&ink, (&before, &old), (after, &lay(after)));
    let mut plain = enter(&before, 1);
    assert_eq!(harmed(&plain), 1, "plain Enter pushes heading2 into the drawing's zone");
    assert_eq!(eat_blanks(&before, &mut plain.clone(), 2, &lay), 1);
    assert_eq!(onecoat_viewer::overflowstop::eat_blanks_guarded(&before, &mut plain, 2, &lay, &harmed), 1);
    assert_eq!(texts(&plain), texts(&before), "a blank line above heading2 went: it stays where it was");
    assert_eq!(harmed(&plain), 0);
}

/// When every blank line would harm a drawing more than plain Enter, none is eaten and the text
/// overflows.
#[test]
fn enter_eats_nothing_when_every_blank_line_would_harm_a_drawing() {
    let lay = pages(6);
    let before = flow(&["", "heading1", "", "", "heading2", "", "next page"]);
    let mut after = enter(&before, 1);
    let harm = |f: &TextFlow| if f.paragraphs.len() == 7 { 1 } else { 0 };
    assert_eq!(onecoat_viewer::overflowstop::eat_blanks_guarded(&before, &mut after, 2, &lay, &harm), 0);
    assert_eq!(texts(&after).len(), 8);
}
