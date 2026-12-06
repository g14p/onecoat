//! Edge cases of the 0.24 editing features (INTENTIONS 45–49): dragging text, formatting the
//! part of a line, the line keys, headings and the triple click, at the flow's corners.

use onecoat_viewer::flow::{CharStyle, ListKind, Paragraph, Run, TextFlow};
use onecoat_viewer::flowedit::FlowPos;
use onecoat_viewer::flowfonts::Fonts;
use onecoat_viewer::flowlayout::{layout, FlowFrame, LayoutOptions, PageBox};
use onecoat_viewer::flowtype::{FlowTyping, Key};

const A4: PageBox = PageBox { width: 1240.0, height: 1754.0 };

fn fonts() -> Fonts {
    Fonts::new(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts"))
}

fn frame(t: &FlowTyping) -> FlowFrame {
    layout(&t.flow, &[A4, A4, A4], 150, &fonts(), &LayoutOptions::default())
}

fn plain(s: &str) -> Paragraph {
    Paragraph { runs: vec![Run { text: s.into(), style: CharStyle::default() }], ..Paragraph::default() }
}

fn typing(paras: Vec<Paragraph>) -> FlowTyping {
    FlowTyping::new(TextFlow { paragraphs: paras, ..TextFlow::default() })
}

fn text(t: &FlowTyping) -> String {
    t.flow.paragraphs.iter().map(Paragraph::plain_text).collect::<Vec<_>>().join("\n")
}

fn select(t: &mut FlowTyping, a: (usize, usize), b: (usize, usize)) {
    t.anchor = FlowPos::new(a.0, a.1);
    t.caret = FlowPos::new(b.0, b.1);
}

/// Middle of the line holding character boundary [offset] of [para], on whichever page.
fn spot(f: &FlowFrame, para: usize, offset: usize) -> (usize, f64, f64) {
    for (pi, p) in f.pages.iter().enumerate() {
        if let Some(l) = p.lines.iter().find(|l| l.para_index == para && l.start_char <= offset && offset <= l.end_char) {
            return (pi, l.xs[offset - l.start_char], (l.top + l.bottom) / 2.0);
        }
    }
    panic!("no line for {para}:{offset}");
}

fn bold_text(t: &FlowTyping) -> String {
    t.flow.paragraphs.iter().flat_map(|p| p.runs.iter()).filter(|r| r.style.bold).map(|r| r.text.clone()).collect()
}

fn toggle_bold(t: &mut FlowTyping) {
    let f = frame(t);
    t.format_shortcut(&f, |s| s.bold, |s, on| CharStyle { bold: on, ..s.clone() });
}

// --- dragging ---------------------------------------------------------------------------

#[test]
fn whole_lines_dragged_to_the_flows_start_keep_every_word() {
    let mut t = typing(vec![plain("one"), plain("two"), plain("three")]);
    select(&mut t, (1, 0), (2, 5)); // "two\nthree"
    let f = frame(&t);
    let (pg, x, y) = spot(&f, 0, 0);
    assert!(t.drop_selection(&f, &fonts(), pg, x, y, false));
    assert_eq!(text(&t), "two\nthreeone\n");
    assert_eq!(t.selection(), Some((FlowPos::new(0, 0), FlowPos::new(1, 5))));
}

#[test]
fn text_dragged_onto_another_page_lands_there() {
    let mut paras: Vec<Paragraph> = (0..120).map(|i| plain(&format!("line {i}"))).collect();
    paras[0] = plain("MOVE me");
    let mut t = typing(paras);
    select(&mut t, (0, 0), (0, 4));
    let f = frame(&t);
    let last = t.flow.paragraphs.len() - 1;
    let (pg, x, y) = spot(&f, last, 0);
    assert!(pg > 0, "the last line is on a later page");
    assert!(t.drop_selection(&f, &fonts(), pg, x, y, false));
    assert_eq!(t.flow.paragraphs[0].plain_text(), " me");
    assert_eq!(t.flow.paragraphs[last].plain_text(), format!("MOVEline {}", last));
}

#[test]
fn text_dragged_into_a_list_item_or_heading_takes_that_lines_kind() {
    let mut item = plain("item");
    item.list = ListKind::Bullet;
    let mut t = typing(vec![plain("word here"), item]);
    select(&mut t, (0, 0), (0, 4));
    let f = frame(&t);
    let (pg, x, y) = spot(&f, 1, 4);
    assert!(t.drop_selection(&f, &fonts(), pg, x, y, false));
    assert_eq!(text(&t), " here\nitemword");
    assert_eq!(t.flow.paragraphs[1].list, ListKind::Bullet);
}

#[test]
fn a_copy_drop_onto_its_own_selection_changes_nothing_and_without_a_selection_nothing_drops() {
    let mut t = typing(vec![plain("abc")]);
    let f = frame(&t);
    let (pg, x, y) = spot(&f, 0, 1);
    assert!(!t.drop_selection(&f, &fonts(), pg, x, y, true), "nothing selected");
    select(&mut t, (0, 0), (0, 3));
    assert!(!t.drop_selection(&f, &fonts(), pg, x, y, true));
    assert_eq!(text(&t), "abc");
    assert!(t.drop_marker(&f, &fonts(), pg, x, y).is_none(), "no marker on the selection");
}

#[test]
fn a_drop_on_a_checkbox_goes_to_that_lines_start() {
    let mut task = plain("task");
    task.list = ListKind::Check;
    let mut t = typing(vec![plain("new "), task]);
    select(&mut t, (0, 0), (0, 4));
    let f = frame(&t);
    let l = f.pages[0].lines.iter().find(|l| l.para_index == 1).unwrap();
    assert!(l.marker.is_some(), "the checkbox has a marker");
    // A press on the checkbox itself: left of the text.
    let (x, y) = (l.xs[0] - 12.0, (l.top + l.bottom) / 2.0);
    assert!(t.drop_selection(&f, &fonts(), 0, x, y, false));
    assert_eq!(t.flow.paragraphs.last().unwrap().plain_text(), "new task");
    assert!(!t.flow.paragraphs.last().unwrap().checked, "dropping does not tick it");
}

#[test]
fn an_unformatted_drop_keeps_mixed_formatting_run_by_run() {
    let b = CharStyle { bold: true, ..CharStyle::default() };
    let i = CharStyle { italic: true, ..CharStyle::default() };
    let mut t = typing(vec![
        Paragraph { runs: vec![Run { text: "bo".into(), style: b.clone() }, Run { text: "it".into(), style: i.clone() }], ..Paragraph::default() },
        plain("x"),
    ]);
    select(&mut t, (0, 0), (0, 4));
    let f = frame(&t);
    let (pg, x, y) = spot(&f, 1, 1);
    assert!(t.drop_selection(&f, &fonts(), pg, x, y, false));
    let runs: Vec<(String, bool, bool)> = t.flow.paragraphs[1].runs.iter().map(|r| (r.text.clone(), r.style.bold, r.style.italic)).collect();
    assert_eq!(runs, vec![("x".into(), false, false), ("bo".into(), true, false), ("it".into(), false, true)]);
}

// --- formatting the part of a line ------------------------------------------------------

#[test]
fn a_part_at_the_lines_start_after_a_tab_or_indent_spaces_is_found() {
    let mut t = typing(vec![plain("\tafter tab")]);
    t.set_caret(FlowPos::new(0, 3));
    toggle_bold(&mut t);
    assert_eq!(bold_text(&t), "after tab");
    let mut t = typing(vec![plain("    indented words")]);
    t.set_caret(FlowPos::new(0, 6));
    toggle_bold(&mut t);
    assert_eq!(bold_text(&t), "indented words", "the leading spaces stay plain");
}

#[test]
fn the_caret_at_a_parts_edge_takes_that_part() {
    let mut t = typing(vec![plain("left   right")]);
    t.set_caret(FlowPos::new(0, 4)); // just after "left"
    toggle_bold(&mut t);
    assert_eq!(bold_text(&t), "left");
    let mut t = typing(vec![plain("left   right")]);
    t.set_caret(FlowPos::new(0, 7)); // just before "right"
    toggle_bold(&mut t);
    assert_eq!(bold_text(&t), "right");
    let mut t = typing(vec![plain("left   right")]);
    t.set_caret(FlowPos::new(0, 12)); // the line's end
    toggle_bold(&mut t);
    assert_eq!(bold_text(&t), "right");
}

#[test]
fn on_an_empty_flow_or_an_empty_line_a_shortcut_only_sets_what_is_typed_next() {
    let mut t = FlowTyping::new(TextFlow::default());
    toggle_bold(&mut t);
    t.type_text("b");
    assert_eq!(bold_text(&t), "b");
    let mut t = typing(vec![plain("x"), plain("")]);
    t.set_caret(FlowPos::new(1, 0));
    toggle_bold(&mut t);
    assert!(!t.take_changed());
}

#[test]
fn italic_and_underline_shortcuts_take_the_part_too_and_keep_other_formatting() {
    let b = CharStyle { bold: true, ..CharStyle::default() };
    let mut t = typing(vec![Paragraph { runs: vec![Run { text: "bold".into(), style: b }, Run { text: " plain".into(), style: CharStyle::default() }], ..Paragraph::default() }]);
    t.set_caret(FlowPos::new(0, 2));
    let f = frame(&t);
    t.format_shortcut(&f, |s| s.italic, |s, on| CharStyle { italic: on, ..s.clone() });
    assert!(t.flow.paragraphs[0].runs.iter().all(|r| r.style.italic));
    assert!(t.flow.paragraphs[0].runs[0].style.bold, "bold kept");
    t.format_shortcut(&f, |s| s.underline, |s, on| CharStyle { underline: on, ..s.clone() });
    assert!(t.flow.paragraphs[0].runs.iter().all(|r| r.style.underline));
}

#[test]
fn a_part_on_a_wrapped_lines_second_line_stays_on_that_line() {
    let long = format!("{}   tail", "word ".repeat(50).trim_end());
    let mut t = typing(vec![plain(&long)]);
    let f = frame(&t);
    let second = f.pages[0].lines[1].start_char;
    t.set_caret(FlowPos::new(0, second + 2));
    toggle_bold(&mut t);
    let b = bold_text(&t);
    assert!(!b.is_empty() && b.len() < long.len(), "only part of the paragraph: {b:?}");
    assert!(!b.contains("tail"), "the wide space before tail parts it");
}

// --- line keys, headings, triple click ---------------------------------------------------

#[test]
fn line_keys_at_the_flows_corners_do_nothing_harmful() {
    let mut t = FlowTyping::new(TextFlow::default());
    let f = frame(&t);
    t.key(&f, Key::LineBackspace, false);
    t.key(&f, Key::LineDelete, false);
    assert!(t.flow.paragraphs.is_empty() || text(&t).is_empty());
    let mut t = typing(vec![plain("only")]);
    t.set_caret(FlowPos::new(0, 0));
    let f = frame(&t);
    t.key(&f, Key::LineBackspace, false);
    assert_eq!(text(&t), "only", "at the flow's start");
    t.set_caret(FlowPos::new(0, 4));
    t.key(&f, Key::LineDelete, false);
    assert_eq!(text(&t), "only", "at the flow's end");
}

#[test]
fn line_backspace_at_the_start_of_a_list_item_unwraps_it_first() {
    let mut item = plain("item");
    item.list = ListKind::Bullet;
    let mut t = typing(vec![plain("above"), item]);
    t.set_caret(FlowPos::new(1, 0));
    let f = frame(&t);
    t.key(&f, Key::LineBackspace, false);
    assert_eq!(text(&t), "above\nitem", "the bullet goes, the text stays");
    assert_eq!(t.flow.paragraphs[1].list, ListKind::None);
}

#[test]
fn headings_on_an_empty_flow_and_on_a_list_item() {
    let mut t = FlowTyping::new(TextFlow::default());
    t.toggle_heading(2);
    assert_eq!(t.flow.paragraphs.len(), 1);
    assert_eq!(t.flow.paragraphs[0].heading_level, 2);
    let mut item = plain("item");
    item.list = ListKind::Ordered;
    let mut t = typing(vec![item]);
    t.toggle_heading(1);
    assert_eq!(t.flow.paragraphs[0].heading_level, 1);
    assert_eq!(text(&t), "item");
}

#[test]
fn a_heading_keeps_colour_and_size_picked_by_hand() {
    let red = CharStyle { color: Some([200, 0, 0]), ..CharStyle::default() };
    let mut t = typing(vec![Paragraph { runs: vec![Run { text: "red".into(), style: red.clone() }], ..Paragraph::default() }]);
    t.toggle_heading(1);
    t.toggle_heading(1);
    assert_eq!(t.flow.paragraphs[0].runs[0].style, red, "a hand-picked style is not touched");
}

#[test]
fn a_triple_click_on_an_empty_line_or_past_the_flow_selects_nothing_odd() {
    let mut t = typing(vec![plain("a"), plain(""), plain("b")]);
    let f = frame(&t);
    t.select_line(&f, FlowPos::new(1, 0));
    assert_eq!(t.selection(), None, "an empty line has nothing to select");
    t.select_line(&f, FlowPos::new(9, 9));
    assert_eq!(t.selection(), Some((FlowPos::new(2, 0), FlowPos::new(2, 1))), "clamped to the last line");
}
