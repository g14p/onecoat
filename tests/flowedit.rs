//! Editing the flow, ported from the phone's `FlowEditorTest.kt` (undo is the window's: it keeps
//! the flow as it was, so those checks compare with a copy).

use onecoat_viewer::flow::{heading_style, Align, CharStyle, ListKind, Paragraph, Run, TextFlow};
use onecoat_viewer::flowedit::{self as ed, FlowPos};

fn para(text: &str, style: CharStyle) -> Paragraph {
    Paragraph { runs: if text.is_empty() { vec![] } else { vec![Run { text: text.into(), style }] }, ..Paragraph::default() }
}

fn plain(text: &str) -> Paragraph {
    para(text, CharStyle::default())
}

fn text(f: &TextFlow) -> String {
    f.paragraphs.iter().map(Paragraph::plain_text).collect::<Vec<_>>().join("\n")
}

fn flow(paras: Vec<Paragraph>) -> TextFlow {
    TextFlow { paragraphs: paras, ..TextFlow::default() }
}

fn bold() -> CharStyle {
    CharStyle { bold: true, ..CharStyle::default() }
}

const P0: FlowPos = FlowPos { para: 0, offset: 0 };

#[test]
fn insert_into_an_empty_flow_creates_paragraphs() {
    let mut f = TextFlow::default();
    let caret = ed::insert_text(&mut f, P0, "a\nb", None);
    assert_eq!(text(&f), "a\nb");
    assert_eq!(caret, FlowPos::new(1, 1));
}

#[test]
fn typing_inherits_the_preceding_character_style() {
    let mut f = flow(vec![para("ab", bold())]);
    let caret = ed::insert_text(&mut f, FlowPos::new(0, 1), "X", None);
    assert_eq!(caret, FlowPos::new(0, 2));
    assert_eq!(f.paragraphs[0].runs.len(), 1);
    assert_eq!(f.paragraphs[0].runs[0].text, "aXb");
    assert!(f.paragraphs[0].runs[0].style.bold);
}

#[test]
fn enter_splits_and_continues_the_list_unchecked() {
    let mut f = flow(vec![Paragraph { list: ListKind::Check, checked: true, indent: 2, ..plain("item") }]);
    let caret = ed::insert_text(&mut f, FlowPos::new(0, 4), "\n", None);
    assert_eq!(f.paragraphs.len(), 2);
    assert_eq!(caret, FlowPos::new(1, 0));
    assert_eq!(f.paragraphs[0].plain_text(), "item");
    assert!(f.paragraphs[0].checked);
    let cont = &f.paragraphs[1];
    assert_eq!((cont.list, cont.indent, cont.checked, cont.len()), (ListKind::Check, 2, false, 0));
}

#[test]
fn delete_across_paragraphs_merges_into_the_first() {
    let mut f = flow(vec![Paragraph { align: Align::Center, ..plain("abc") }, Paragraph { list: ListKind::Bullet, ..plain("def") }, plain("keep")]);
    let caret = ed::delete_range(&mut f, FlowPos::new(0, 2), FlowPos::new(1, 1));
    assert_eq!(f.paragraphs.len(), 2);
    assert_eq!(f.paragraphs[0].plain_text(), "abef");
    assert_eq!(f.paragraphs[0].align, Align::Center);
    assert_eq!(f.paragraphs[0].list, ListKind::None);
    assert_eq!(f.paragraphs[1].plain_text(), "keep");
    assert_eq!(caret, FlowPos::new(0, 2));
}

#[test]
fn forward_delete_merge_can_adopt_the_block_line_properties() {
    let mut f = flow(vec![plain("plain"), Paragraph { list: ListKind::Check, checked: true, indent: 1, ..plain("todo") }]);
    let caret = ed::delete_adopting_end(&mut f, FlowPos::new(0, 5), FlowPos::new(1, 0));
    assert_eq!(f.paragraphs.len(), 1);
    let m = &f.paragraphs[0];
    assert_eq!(m.plain_text(), "plaintodo");
    assert_eq!((m.list, m.checked, m.indent), (ListKind::Check, true, 1));
    assert_eq!(caret, FlowPos::new(0, 5));
}

#[test]
fn style_range_splits_runs_and_unstyle_merges_them_back() {
    let mut f = flow(vec![plain("hello")]);
    let (a, b) = (FlowPos::new(0, 1), FlowPos::new(0, 3));
    assert!(ed::set_char_style(&mut f, a, b, |s| CharStyle { bold: true, ..s.clone() }));
    let runs: Vec<&str> = f.paragraphs[0].runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(runs, ["h", "el", "lo"]);
    assert!(f.paragraphs[0].runs[1].style.bold);
    assert!(ed::set_char_style(&mut f, a, b, |s| CharStyle { bold: false, ..s.clone() }));
    assert_eq!(f.paragraphs[0].runs.len(), 1);
    assert!(!ed::set_char_style(&mut f, a, b, |s| CharStyle { bold: false, ..s.clone() }), "nothing changed");
}

#[test]
fn replace_range_spans_lines_and_places_the_caret() {
    let mut f = flow(vec![plain("abcd")]);
    let caret = ed::replace_range(&mut f, FlowPos::new(0, 1), FlowPos::new(0, 3), "X\nY", None);
    assert_eq!(text(&f), "aX\nYd");
    assert_eq!(caret, FlowPos::new(1, 1));
}

#[test]
fn char_style_at_follows_the_character_before_the_caret() {
    let f = flow(vec![Paragraph { runs: vec![Run { text: "ab".into(), style: bold() }, Run { text: "cd".into(), style: CharStyle::default() }], ..Paragraph::default() }]);
    assert!(ed::char_style_at(&f, FlowPos::new(0, 0)).bold);
    assert!(ed::char_style_at(&f, FlowPos::new(0, 2)).bold);
    assert!(!ed::char_style_at(&f, FlowPos::new(0, 3)).bold);
    assert_eq!(ed::char_style_at(&TextFlow::default(), P0), CharStyle::default());
}

#[test]
fn toggle_checked_only_acts_on_check_items() {
    let mut f = flow(vec![Paragraph { list: ListKind::Check, ..plain("todo") }, plain("plain")]);
    assert!(ed::toggle_checked(&mut f, 0));
    assert!(f.paragraphs[0].checked);
    assert!(!ed::toggle_checked(&mut f, 1));
    assert!(!ed::toggle_checked(&mut f, 9));
}

#[test]
fn range_style_reads_the_first_selected_character() {
    let sized = |t: &str, pt: f64| Run { text: t.into(), style: CharStyle { size_pt: Some(pt), ..CharStyle::default() } };
    let f = flow(vec![Paragraph { runs: vec![sized("ab", 10.0), sized("cd", 20.0)], ..Paragraph::default() }]);
    assert_eq!(ed::style_at_range_start(&f, FlowPos::new(0, 2), FlowPos::new(0, 4)).size_pt, Some(20.0));
    assert_eq!(ed::char_style_at(&f, FlowPos::new(0, 2)).size_pt, Some(10.0));
}

#[test]
fn an_empty_heading_types_as_a_heading() {
    let mut f = flow(vec![Paragraph { heading_level: 2, ..plain("") }]);
    assert_eq!(ed::char_style_at(&f, P0), heading_style());
    ed::insert_text(&mut f, P0, "Title", None);
    assert_eq!(f.paragraphs[0].heading_level, 2);
    assert_eq!(f.paragraphs[0].runs.len(), 1);
    assert_eq!(f.paragraphs[0].runs[0].style, heading_style());
}

/// An h1 over a 12 pt base, so its text measures 24 pt.
fn heading_flow(after: Vec<Paragraph>) -> TextFlow {
    let mut paras = vec![Paragraph { heading_level: 1, ..para("Title", heading_style()) }];
    paras.extend(after);
    TextFlow { paragraphs: paras, default_size_pt: 12.0, ..TextFlow::default() }
}

#[test]
fn sizing_part_of_a_heading_by_hand_makes_it_body_text_that_looks_the_same() {
    let mut f = heading_flow(vec![]);
    ed::set_char_style(&mut f, P0, FlowPos::new(0, 2), |s| CharStyle { size_pt: Some(30.0), ..s.clone() });
    let p = &f.paragraphs[0];
    assert_eq!(p.heading_level, 0);
    assert_eq!(p.runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["Ti", "tle"]);
    assert_eq!(p.runs.iter().map(|r| r.style.size_pt).collect::<Vec<_>>(), [Some(30.0), Some(24.0)]);
    assert!(p.runs.iter().all(|r| r.style.bold));
}

#[test]
fn text_typed_at_a_size_of_its_own_makes_a_heading_body_text() {
    let mut f = heading_flow(vec![]);
    ed::insert_text(&mut f, FlowPos::new(0, 5), "!", Some(&CharStyle { bold: true, size_pt: Some(30.0), ..CharStyle::default() }));
    let p = &f.paragraphs[0];
    assert_eq!(p.heading_level, 0);
    assert_eq!(p.runs.iter().map(|r| r.style.size_pt).collect::<Vec<_>>(), [Some(24.0), Some(30.0)]);
}

#[test]
fn a_heading_keeps_its_level_through_edits_that_size_nothing() {
    let mut f = heading_flow(vec![]);
    ed::insert_text(&mut f, FlowPos::new(0, 5), "s", None);
    ed::set_char_style(&mut f, P0, FlowPos::new(0, 2), |s| CharStyle { italic: true, ..s.clone() });
    ed::delete_range(&mut f, P0, FlowPos::new(0, 1));
    assert_eq!(f.paragraphs[0].heading_level, 1);
    assert!(f.paragraphs[0].runs.iter().all(|r| r.style.size_pt.is_none()));
}

#[test]
fn body_text_joined_onto_a_heading_takes_its_size_unless_sized_by_hand() {
    let mut f = heading_flow(vec![plain("more")]);
    ed::delete_range(&mut f, FlowPos::new(0, 5), FlowPos::new(1, 0));
    let j = &f.paragraphs[0];
    assert_eq!((f.paragraphs.len(), j.heading_level), (1, 1));
    let font = onecoat_viewer::flowlayout::resolve_font(&f, j, &j.runs.last().unwrap().style);
    assert!((font.point_size - 24.0).abs() < 1e-9);

    let mut f = heading_flow(vec![para("more", CharStyle { size_pt: Some(20.0), ..CharStyle::default() })]);
    ed::delete_range(&mut f, FlowPos::new(0, 5), FlowPos::new(1, 0));
    let k = &f.paragraphs[0];
    assert_eq!(k.heading_level, 0);
    assert_eq!(k.runs.iter().map(|r| r.style.size_pt).collect::<Vec<_>>(), [Some(24.0), Some(20.0)]);
}

#[test]
fn typing_with_an_explicit_style_starts_a_styled_run() {
    let mut f = flow(vec![plain("ab")]);
    ed::insert_text(&mut f, FlowPos::new(0, 1), "X", Some(&CharStyle { italic: true, ..CharStyle::default() }));
    assert_eq!(f.paragraphs[0].runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["a", "X", "b"]);
    assert!(f.paragraphs[0].runs[1].style.italic);
}

// --- OneCoat's own: characters beyond ASCII, moving the caret, copying ---

#[test]
fn offsets_count_characters_not_bytes() {
    let mut f = flow(vec![plain("Ärger über €")]);
    ed::set_char_style(&mut f, FlowPos::new(0, 6), FlowPos::new(0, 10), |s| CharStyle { bold: true, ..s.clone() });
    assert_eq!(f.paragraphs[0].runs[1].text, "über");
    let c = ed::insert_text(&mut f, FlowPos::new(0, 12), "😀", None);
    assert_eq!(c, FlowPos::new(0, 13));
    ed::delete_range(&mut f, FlowPos::new(0, 0), FlowPos::new(0, 1));
    assert_eq!(text(&f), "rger über €😀");
}

#[test]
fn the_caret_steps_by_characters_and_words_across_paragraphs() {
    let f = flow(vec![plain("one two"), plain("three")]);
    assert_eq!(ed::step(&f, FlowPos::new(0, 7), true), FlowPos::new(1, 0));
    assert_eq!(ed::step(&f, FlowPos::new(1, 0), false), FlowPos::new(0, 7));
    assert_eq!(ed::step(&f, P0, false), P0);
    assert_eq!(ed::word_edge(&f, P0, true), FlowPos::new(0, 3));
    assert_eq!(ed::word_edge(&f, FlowPos::new(0, 3), true), FlowPos::new(0, 7));
    assert_eq!(ed::word_edge(&f, FlowPos::new(0, 7), false), FlowPos::new(0, 4));
    assert_eq!(ed::text_between(&f, FlowPos::new(0, 4), FlowPos::new(1, 2)), "two\nth");
}

#[test]
fn the_end_of_what_changed_is_found_for_undo_and_redo() {
    use onecoat_viewer::flowedit::changed_end;
    let a = flow_of(&["one", "two"]);
    let b = flow_of(&["one", "twoabc"]);
    assert_eq!(changed_end(&a, &b), Some(FlowPos::new(1, 6)), "redo: after the text put back");
    assert_eq!(changed_end(&b, &a), Some(FlowPos::new(1, 3)), "undo: where the text was taken out");
    let c = flow_of(&["one", "", "", "   x"]);
    assert_eq!(changed_end(&a, &c), Some(FlowPos::new(3, 4)), "lines added");
    assert_eq!(changed_end(&a, &a), None, "nothing changed");
}

fn flow_of(lines: &[&str]) -> TextFlow {
    flow(lines.iter().map(|l| plain(l)).collect())
}
