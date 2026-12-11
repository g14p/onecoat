//! Typing into the flow: clicks place the caret (and add lines below the text), keys move it
//! and edit, the phone's list rules, and formatting what is selected or about to be typed.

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
    layout(&t.flow, &[A4, A4], 150, &fonts(), &LayoutOptions::default())
}

fn text(t: &FlowTyping) -> String {
    t.flow.paragraphs.iter().map(Paragraph::plain_text).collect::<Vec<_>>().join("\n")
}

fn typing(paras: Vec<Paragraph>) -> FlowTyping {
    FlowTyping::new(TextFlow { paragraphs: paras, ..TextFlow::default() })
}

fn plain(s: &str) -> Paragraph {
    Paragraph { runs: vec![Run { text: s.into(), style: CharStyle::default() }], ..Paragraph::default() }
}

const SLOT: f64 = 40.0;

#[test]
fn a_click_on_an_empty_page_starts_the_flow_and_typing_fills_it() {
    let mut t = FlowTyping::new(TextFlow::default());
    let f = frame(&t);
    let left = f.pages[0].content_rect.x;
    assert!(!t.click(&f, &fonts(), 0, left + 2.0, 140.0, false), "nothing is written by a click");
    assert!(!t.take_changed());
    t.type_text("Hello");
    assert_eq!(text(&t), "Hello");
    assert_eq!(t.caret, FlowPos::new(0, 5));
    assert!(t.take_changed());
    assert!(!t.take_changed(), "taken once");
}

#[test]
fn a_click_below_the_text_adds_empty_lines_down_to_it_once_something_is_typed() {
    let mut t = typing(vec![plain("one")]);
    let f = frame(&t);
    let left = f.pages[0].content_rect.x;
    let below = f.pages[0].lines[0].bottom + 3.5 * SLOT;
    assert!(!t.click(&f, &fonts(), 0, left + 2.0, below, false), "nothing written yet");
    assert_eq!(t.flow.paragraphs.len(), 1, "a click alone leaves the flow as it was");
    t.type_text("x");
    assert!(t.flow.paragraphs.len() >= 4, "{} lines", t.flow.paragraphs.len());
    assert_eq!(t.caret, FlowPos::new(t.flow.paragraphs.len() - 1, 1));
    // A click on the text only moves the caret.
    let f = frame(&t);
    let l = &f.pages[0].lines[0];
    assert!(!t.click(&f, &fonts(), 0, l.caret_x(2), (l.top + l.bottom) / 2.0, false));
    assert_eq!(t.caret, FlowPos::new(0, 2));
}

#[test]
fn enter_on_an_empty_list_item_ends_the_list_and_backspace_unwraps_a_line_first() {
    let mut t = typing(vec![Paragraph { list: ListKind::Bullet, ..plain("item") }]);
    t.caret = FlowPos::new(0, 4);
    t.anchor = t.caret;
    let f = frame(&t);
    t.key(&f, Key::Enter, false);
    assert_eq!(t.flow.paragraphs.len(), 2);
    assert_eq!(t.flow.paragraphs[1].list, ListKind::Bullet, "the list goes on");
    t.key(&frame(&t), Key::Enter, false);
    assert_eq!(t.flow.paragraphs.len(), 2, "no new line");
    assert_eq!(t.flow.paragraphs[1].list, ListKind::None, "an empty item's Enter ends the list");
    // Backspace at the start of a list item takes the bullet off, then joins the line above.
    let mut t = typing(vec![plain("a"), Paragraph { list: ListKind::Bullet, ..plain("b") }]);
    t.caret = FlowPos::new(1, 0);
    t.anchor = t.caret;
    t.key(&frame(&t), Key::Backspace, false);
    assert_eq!((t.flow.paragraphs.len(), t.flow.paragraphs[1].list), (2, ListKind::None));
    t.key(&frame(&t), Key::Backspace, false);
    assert_eq!(text(&t), "ab");
    assert_eq!(t.caret, FlowPos::new(0, 1));
}

#[test]
fn shift_selects_and_formatting_applies_to_the_selection_or_to_what_is_typed_next() {
    let mut t = typing(vec![plain("hello world")]);
    let f = frame(&t);
    for _ in 0..5 {
        t.key(&f, Key::Right, true);
    }
    assert_eq!(t.selected_text(), "hello");
    t.format(|s| CharStyle { bold: true, ..s.clone() });
    assert!(t.flow.paragraphs[0].runs[0].style.bold && t.flow.paragraphs[0].runs[0].text == "hello");
    assert!(t.style_here().bold);
    // An arrow without Shift drops the selection at its end.
    t.key(&f, Key::Right, false);
    assert_eq!((t.caret, t.selection()), (FlowPos::new(0, 5), None));
    // Nothing selected: the style waits for what is typed.
    t.key(&f, Key::End, false);
    t.format(|s| CharStyle { italic: true, bold: false, ..s.clone() });
    t.type_text("!");
    let last = t.flow.paragraphs[0].runs.last().unwrap();
    assert_eq!(last.text, "!");
    assert!(last.style.italic && !last.style.bold);
}

#[test]
fn up_and_down_keep_to_the_same_x_across_wrapped_lines() {
    let long = "word ".repeat(60);
    let mut t = typing(vec![plain(&long)]);
    let f = frame(&t);
    assert!(f.pages[0].lines.len() >= 3);
    t.caret = FlowPos::new(0, 7);
    t.anchor = t.caret;
    let x0 = f.pages[0].lines[0].caret_x(7);
    t.key(&f, Key::Down, false);
    let l1 = &f.pages[0].lines[1];
    assert!(t.caret.offset >= l1.start_char && t.caret.offset <= l1.end_char);
    assert!((l1.caret_x(t.caret.offset) - x0).abs() < 20.0);
    t.key(&f, Key::Up, false);
    assert_eq!(t.caret, FlowPos::new(0, 7), "back where it was");
}

#[test]
fn a_click_on_a_checkbox_ticks_it() {
    let mut t = typing(vec![Paragraph { list: ListKind::Check, ..plain("todo") }]);
    let f = frame(&t);
    let m = f.pages[0].lines[0].marker.clone().unwrap();
    assert!(t.click(&f, &fonts(), 0, m.rect.x + m.rect.w / 2.0, m.rect.y + m.rect.h / 2.0, false));
    assert!(t.flow.paragraphs[0].checked);
}

#[test]
fn tab_indents_and_delete_on_an_empty_line_pulls_up_the_next_lines_kind() {
    let mut t = typing(vec![Paragraph { list: ListKind::Bullet, ..plain("a") }]);
    t.key(&frame(&t), Key::Indent, false);
    assert_eq!(t.flow.paragraphs[0].indent, 1);
    t.key(&frame(&t), Key::Outdent, false);
    assert_eq!(t.flow.paragraphs[0].indent, 0);
    let mut t = typing(vec![Paragraph::default(), Paragraph { list: ListKind::Check, ..plain("todo") }]);
    t.key(&frame(&t), Key::Delete, false);
    assert_eq!(t.flow.paragraphs.len(), 1);
    assert_eq!(t.flow.paragraphs[0].list, ListKind::Check);
}

#[test]
fn cut_takes_the_selection_out_and_select_word_picks_a_word() {
    let mut t = typing(vec![plain("one two three")]);
    t.select_word(FlowPos::new(0, 5));
    assert_eq!(t.selected_text(), "two");
    assert_eq!(t.cut(), "two");
    assert_eq!(text(&t), "one  three");
    t.select_all();
    t.type_text("x\ny");
    assert_eq!(text(&t), "x\ny");
}

#[test]
fn dragging_selects_from_the_press_to_the_pointer_without_adding_lines() {
    let mut t = typing(vec![plain("first line"), plain("second line")]);
    let f = frame(&t);
    let (l0, l1) = (&f.pages[0].lines[0], &f.pages[0].lines[1]);
    t.click(&f, &fonts(), 0, l0.caret_x(6), (l0.top + l0.bottom) / 2.0, false);
    t.drag_to(&f, 0, l1.caret_x(6), (l1.top + l1.bottom) / 2.0);
    assert_eq!(t.selected_text(), "line\nsecond");
    t.drag_to(&f, 0, 300.0, 1500.0);
    assert_eq!(t.selected_text(), "line\nsecond line", "past the end: to the end");
    assert_eq!(t.flow.paragraphs.len(), 2);
}

// --- Writing anywhere: a click into empty space puts the caret there (INTENTIONS 41) ---

/// The page-local x where paragraph [para]'s character [offset] starts, as laid out.
fn x_of(t: &FlowTyping, para: usize, offset: usize) -> f64 {
    frame(t).caret_rect(para, offset).unwrap().1.x
}

fn space_w() -> f64 {
    let flow = TextFlow::default();
    let spec = onecoat_viewer::flowlayout::resolve_font(&flow, &Paragraph::default(), &CharStyle::default());
    fonts().advances(" ", &spec)[0]
}

fn mid(l: &onecoat_viewer::flowlayout::PlacedLine) -> f64 {
    (l.top + l.bottom) / 2.0
}

#[test]
fn a_click_past_a_lines_end_writes_there_with_spaces_before_it() {
    let mut t = typing(vec![plain("one")]);
    let f = frame(&t);
    let l = &f.pages[0].lines[0];
    let want = l.caret_x(3) + 200.0;
    assert!(!t.click(&f, &fonts(), 0, want, mid(l), false));
    assert_eq!(text(&t), "one", "nothing is written by the click");
    let (pg, r) = t.caret_spot(&f).unwrap();
    assert_eq!(pg, 0);
    assert!((r.x - want).abs() <= space_w() / 2.0 + 0.5, "the caret is shown where clicked: {} vs {want}", r.x);
    t.type_text("two");
    let p = t.flow.paragraphs[0].plain_text();
    assert!(p.starts_with("one ") && p.ends_with("two") && p.trim_start_matches("one").trim_end_matches("two").chars().all(|c| c == ' '), "{p:?}");
    let at = p.len() - 3;
    assert!((x_of(&t, 0, at) - want).abs() <= space_w() / 2.0 + 0.5, "\"two\" starts where clicked");
    assert_eq!(t.flow.paragraphs[0].indent, 0, "a line with text keeps its indent");
}

#[test]
fn a_click_into_an_empty_line_indents_it_and_spaces_the_rest() {
    let mut t = typing(vec![plain("one"), plain(""), plain("three")]);
    let f = frame(&t);
    let l = f.lines().map(|(_, l)| l).find(|l| l.para_index == 1).unwrap().clone();
    let left = l.caret_x(0);
    let want = left + 2.0 * 48.0 + 5.0 * space_w() + 1.0;
    t.click(&f, &fonts(), 0, want, mid(&l), false);
    t.type_text("x");
    let p = &t.flow.paragraphs[1];
    assert_eq!(p.indent, 2, "whole indent steps first");
    assert_eq!(p.plain_text(), "     x", "then spaces");
    assert!((x_of(&t, 1, 5) - want).abs() <= space_w() / 2.0 + 0.5);
    assert_eq!(text(&t).lines().count(), 3, "no line added");
}

#[test]
fn a_click_below_the_text_writes_at_the_clicked_spot() {
    let mut t = typing(vec![plain("one")]);
    let f = frame(&t);
    let left = f.pages[0].content_rect.x;
    let slot = onecoat_viewer::flowlayout::default_slot_height(&t.flow, &fonts());
    let y = f.pages[0].lines[0].bottom + 2.5 * slot;
    let want = left + 48.0 + 3.0 * space_w() + 1.0;
    t.click(&f, &fonts(), 0, want, y, false);
    let (_, r) = t.caret_spot(&f).unwrap();
    assert!((r.x - want).abs() <= space_w() / 2.0 + 0.5);
    assert!(r.y <= y && y < r.y + r.h, "the caret's line is the clicked one: {} + {} vs {y}", r.y, r.h);
    t.type_text("here");
    let last = t.flow.paragraphs.len() - 1;
    assert_eq!(t.flow.paragraphs[last].indent, 1);
    assert_eq!(t.flow.paragraphs[last].plain_text(), "   here");
    let f2 = frame(&t);
    let (_, rr) = f2.caret_rect(last, 3).unwrap();
    assert!((rr.x - want).abs() <= space_w() / 2.0 + 0.5);
    assert!(rr.y <= y && y < rr.y + rr.h, "written on the clicked line");
}

#[test]
fn moving_the_caret_or_clicking_elsewhere_forgets_the_spot() {
    let mut t = typing(vec![plain("one")]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    t.click(&f, &fonts(), 0, l.caret_x(3) + 200.0, mid(&l), false);
    t.key(&f, Key::Left, false);
    assert!(t.caret_spot(&f).is_none());
    t.type_text("X");
    assert_eq!(text(&t), "onXe");
    let mut t = typing(vec![plain("one")]);
    t.click(&f, &fonts(), 0, l.caret_x(3) + 200.0, mid(&l), false);
    t.click(&f, &fonts(), 0, l.caret_x(1), mid(&l), false);
    t.type_text("X");
    assert_eq!(text(&t), "oXne");
}

#[test]
fn a_click_just_past_the_end_or_in_the_text_writes_no_spaces() {
    let mut t = typing(vec![plain("one")]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    t.click(&f, &fonts(), 0, l.caret_x(3) + space_w() * 0.3, mid(&l), false);
    assert!(t.caret_spot(&f).is_none());
    t.type_text("!");
    assert_eq!(text(&t), "one!");
}

#[test]
fn centred_lines_and_list_items_take_no_indent() {
    let mut t = typing(vec![Paragraph { align: onecoat_viewer::flow::Align::Center, ..plain("mid") }]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    t.click(&f, &fonts(), 0, l.caret_x(3) + 150.0, mid(&l), false);
    assert!(t.caret_spot(&f).is_none(), "a centred line has no free space to write into");
    let mut t = typing(vec![Paragraph { list: ListKind::Bullet, ..plain("") }]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    t.click(&f, &fonts(), 0, l.caret_x(0) + 150.0, mid(&l), false);
    t.type_text("x");
    assert_eq!(t.flow.paragraphs[0].indent, 0, "a list item's level is not changed by a click");
    assert!(t.flow.paragraphs[0].plain_text().starts_with(' '));
}

#[test]
fn shift_enter_starts_the_next_line_below_the_caret() {
    // Past a line's text:
    let mut t = typing(vec![plain("one")]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    t.click(&f, &fonts(), 0, l.caret_x(3) + 300.0, mid(&l), false);
    t.type_text("two");
    let want = x_of(&t, 0, t.flow.paragraphs[0].len()); // the caret, after "two"
    let f = frame(&t);
    t.enter_in_column(&f, &fonts());
    t.type_text("three");
    let p1 = t.flow.paragraphs[1].plain_text();
    let first = p1.len() - p1.trim_start().len();
    assert!((x_of(&t, 1, first) - want).abs() <= space_w() / 2.0 + 0.5, "\"three\" below the caret: {p1:?}, indent {}", t.flow.paragraphs[1].indent);
    // Then plain Enter keeps that line's lead.
    let f = frame(&t);
    t.key(&f, Key::Enter, false);
    t.type_text("four");
    let p2 = t.flow.paragraphs[2].plain_text();
    let first = p2.len() - p2.trim_start().len();
    assert!((x_of(&t, 2, first) - want).abs() <= space_w() / 2.0 + 0.5);
    // An empty line clicked into: plain Enter keeps its indent and spaces.
    let mut t = typing(vec![plain("")]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    let want = l.caret_x(0) + 48.0 + 4.0 * space_w() + 1.0;
    t.click(&f, &fonts(), 0, want, mid(&l), false);
    t.type_text("a");
    let f = frame(&t);
    t.key(&f, Key::Enter, false);
    t.type_text("b");
    assert_eq!((t.flow.paragraphs[1].indent, t.flow.paragraphs[1].plain_text().as_str()), (1, "    b"));
}

#[test]
fn enter_after_text_written_right_of_a_line_starts_at_the_lines_start() {
    // "word1 word2", a click 4 spaces past "2", "Haus", Enter, "Katze" (INTENTIONS 124).
    let mut t = typing(vec![plain("word1 word2"), plain("word3")]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    t.click(&f, &fonts(), 0, l.caret_x(11) + 4.0 * space_w(), mid(&l), false);
    t.type_text("Haus");
    let f = frame(&t);
    t.key(&f, Key::Enter, false);
    t.type_text("Katze");
    assert_eq!(text(&t), "word1 word2    Haus\nKatze\nword3");
    assert_eq!(t.flow.paragraphs[1].indent, 0);
}

#[test]
fn enter_keeps_the_lines_indent_and_shift_enter_goes_below_the_caret() {
    let tabbed = |s: &str, i| Paragraph { indent: i, ..plain(s) };
    let mut t = typing(vec![tabbed("word1 word2 Haus", 2), tabbed("word3", 3)]);
    let f = frame(&t);
    t.key(&f, Key::End, false);
    t.key(&f, Key::Enter, false);
    t.type_text("Katze");
    assert_eq!(text(&t), "word1 word2 Haus\nKatze\nword3");
    assert_eq!(t.flow.paragraphs.iter().map(|p| p.indent).collect::<Vec<_>>(), vec![2, 2, 3]);
    // Shift+Enter: below the caret.
    let mut t = typing(vec![tabbed("word1 word2 Haus", 2), tabbed("word3", 3)]);
    let f = frame(&t);
    t.key(&f, Key::End, false);
    let want = x_of(&t, 0, 16);
    t.enter_in_column(&f, &fonts());
    t.type_text("Katze");
    let p1 = t.flow.paragraphs[1].plain_text();
    let first = p1.len() - p1.trim_start().len();
    assert_eq!(p1.trim_start(), "Katze");
    assert!((x_of(&t, 1, first) - want).abs() <= space_w() / 2.0 + 0.5, "{p1:?} indent {}", t.flow.paragraphs[1].indent);
    assert_eq!(text(&t).lines().last(), Some("word3"));
}

#[test]
fn ctrl_u_keeps_the_lines_leading_space_and_ctrl_backspace_takes_a_word() {
    let mut t = typing(vec![Paragraph { indent: 2, ..plain("  word1 word2 Haus") }, plain("word3")]);
    let f = frame(&t);
    t.key(&f, Key::End, false);
    t.key(&f, Key::LineBackspace, false);
    assert_eq!(text(&t), "  \nword3", "back to the leading spaces, as vim's Ctrl+U");
    assert_eq!(t.flow.paragraphs[0].indent, 2);
    let f = frame(&t);
    t.key(&f, Key::LineBackspace, false);
    assert_eq!(text(&t), "\nword3", "a second Ctrl+U takes the spaces");
    let mut t = typing(vec![Paragraph { indent: 2, ..plain("word1 word2 Haus") }, plain("word3")]);
    let f = frame(&t);
    t.key(&f, Key::End, false);
    t.key(&f, Key::WordBackspace, false);
    assert_eq!(text(&t), "word1 word2 \nword3");
}

#[test]
fn enter_on_a_line_starting_with_spaces_keeps_them() {
    let mut t = typing(vec![Paragraph { indent: 1, ..plain("   col") }]);
    let f = frame(&t);
    t.key(&f, Key::End, false);
    t.key(&f, Key::Enter, false);
    t.type_text("next");
    assert_eq!((t.flow.paragraphs[1].indent, t.flow.paragraphs[1].plain_text().as_str()), (1, "   next"));
    // A plain line starting with text: Enter starts at the line's start as before.
    let mut t = typing(vec![plain("text")]);
    let f = frame(&t);
    t.key(&f, Key::End, false);
    t.key(&f, Key::Enter, false);
    t.type_text("more");
    assert_eq!(text(&t), "text\nmore");
}

#[test]
fn a_click_far_right_stops_short_of_the_margin() {
    let mut t = typing(vec![plain("")]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    let right = f.pages[0].content_rect.right();
    t.click(&f, &fonts(), 0, right + 400.0, mid(&l), false);
    let (_, r) = t.caret_spot(&f).unwrap();
    assert!(r.x <= right - space_w() && r.x > right - 4.0 * space_w(), "inside the margin: {} vs {right}", r.x);
    t.type_text("e");
    let f = frame(&t);
    assert_eq!(f.lines().filter(|(_, l)| l.para_index == 0).count(), 1, "a letter still fits on the line");
}

#[test]
fn shift_enter_keeps_the_column_after_a_line_in_another_font() {
    let wide = CharStyle { face: Some("Lora".into()), bold: true, size_pt: Some(18.0), ..CharStyle::default() };
    let mut t = typing(vec![Paragraph { runs: vec![Run { text: "Big bold".into(), style: wide }], ..Paragraph::default() }]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    t.click(&f, &fonts(), 0, l.caret_x(8) + 250.0, mid(&l), false);
    t.type_text("here");
    let want = x_of(&t, 0, t.flow.paragraphs[0].len());
    let f = frame(&t);
    t.enter_in_column(&f, &fonts());
    t.type_text("under");
    let p1 = t.flow.paragraphs[1].plain_text();
    let first = p1.len() - p1.trim_start().len();
    let got = x_of(&t, 1, first);
    assert!((got - want).abs() <= 8.0, "\"under\" below the caret: {got} vs {want} ({p1:?})");
}

#[test]
fn a_click_below_the_last_line_before_a_page_break_writes_nothing_there() {
    let mut t = typing(vec![plain("code"), Paragraph { break_before: true, ..plain("next page") }]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    // Empty space far below the first page's only line: the page break leaves it empty.
    t.click(&f, &fonts(), 0, l.caret_x(4) + 200.0, l.bottom + 300.0, false);
    assert!(t.caret_spot(&f).is_none(), "no spot on a line the click is not on");
    t.type_text("X");
    assert_eq!(t.flow.paragraphs[0].plain_text(), "codeX", "typed at the nearest caret, no spaces");
}

#[test]
fn ctrl_1_2_3_make_the_line_a_heading_and_again_make_it_body_text() {
    let mut t = typing(vec![plain("title"), plain("text")]);
    t.set_caret(FlowPos::new(0, 2));
    t.toggle_heading(1);
    assert_eq!(t.flow.paragraphs[0].heading_level, 1);
    assert_eq!(t.flow.paragraphs[1].heading_level, 0, "only the caret's line");
    assert_eq!(t.flow.paragraphs[0].runs[0].style, onecoat_viewer::flow::heading_style(), "as the menu's Heading");
    assert!(t.take_changed());
    t.toggle_heading(2);
    assert_eq!(t.flow.paragraphs[0].heading_level, 2, "another level switches to it");
    t.toggle_heading(2);
    assert_eq!(t.flow.paragraphs[0].heading_level, 0, "the same level again: body text");
    assert_eq!(t.flow.paragraphs[0].runs[0].style, CharStyle::default());
    assert_eq!(text(&t), "title\ntext", "the words stay");
}

#[test]
fn a_heading_shortcut_on_a_selection_sets_every_line_it_touches() {
    let mut t = typing(vec![plain("a"), plain("b"), plain("c")]);
    t.flow.paragraphs[1].heading_level = 3;
    t.anchor = FlowPos::new(0, 0);
    t.caret = FlowPos::new(1, 1);
    t.toggle_heading(3);
    let levels: Vec<i32> = t.flow.paragraphs.iter().map(|p| p.heading_level).collect();
    assert_eq!(levels, vec![3, 3, 0], "not all were level 3, so all become it");
    t.toggle_heading(3);
    let levels: Vec<i32> = t.flow.paragraphs.iter().map(|p| p.heading_level).collect();
    assert_eq!(levels, vec![0, 0, 0], "all were level 3: back to body text");
}

#[test]
fn line_backspace_deletes_back_to_the_lines_start_and_line_delete_to_its_end() {
    let mut t = typing(vec![plain("first line"), plain("one two three"), plain("last")]);
    t.set_caret(FlowPos::new(1, 7)); // after "one two"
    t.key(&frame(&t), Key::LineBackspace, false);
    assert_eq!(text(&t), "first line\n three\nlast");
    assert_eq!(t.caret, FlowPos::new(1, 0));
    // At the line's start it is a Backspace: the line joins the one above.
    t.key(&frame(&t), Key::LineBackspace, false);
    assert_eq!(text(&t), "first line three\nlast");
    assert_eq!(t.caret, FlowPos::new(0, 10));

    t.set_caret(FlowPos::new(0, 5)); // after "first"
    t.key(&frame(&t), Key::LineDelete, false);
    assert_eq!(text(&t), "first\nlast");
    assert_eq!(t.caret, FlowPos::new(0, 5));
    // At the line's end it is a Delete: the next line comes up.
    t.key(&frame(&t), Key::LineDelete, false);
    assert_eq!(text(&t), "firstlast");
    assert!(t.take_changed());
}

#[test]
fn line_deletes_stop_at_the_shown_line_of_a_wrapped_paragraph() {
    let long = "word ".repeat(60);
    let mut t = typing(vec![plain(long.trim_end())]);
    let f = frame(&t);
    let second = f.pages[0].lines[1].start_char;
    assert!(f.pages[0].lines[1].para_index == 0 && second > 0, "it wraps");
    // Caret in the middle of the second shown line.
    t.set_caret(FlowPos::new(0, second + 7));
    t.key(&f, Key::LineBackspace, false);
    assert_eq!(t.caret, FlowPos::new(0, second), "only the shown line's part goes");
    assert_eq!(t.flow.paragraphs[0].len(), long.trim_end().len() - 7);
}

#[test]
fn a_line_delete_with_a_selection_deletes_the_selection() {
    let mut t = typing(vec![plain("abcdef")]);
    t.anchor = FlowPos::new(0, 1);
    t.caret = FlowPos::new(0, 3);
    t.key(&frame(&t), Key::LineDelete, false);
    assert_eq!(text(&t), "adef");
}

fn bold_flags(t: &FlowTyping) -> String {
    // One letter per character: B bold, . not.
    let p = &t.flow.paragraphs[0];
    p.runs.iter().flat_map(|r| r.text.chars().map(move |_| if r.style.bold { 'B' } else { '.' })).collect()
}

fn toggle_bold(t: &mut FlowTyping, whole_part: bool) {
    let f = frame(t);
    t.rules.format_whole_part = whole_part;
    t.format_shortcut(&f, |s| s.bold, |s, on| CharStyle { bold: on, ..s.clone() });
}

#[test]
fn a_formatting_shortcut_without_a_selection_formats_the_part_of_the_line_around_the_caret() {
    //           0123456789012345678901234567
    let line = "some text 1   some text 2";
    let mut t = typing(vec![plain(line)]);
    t.set_caret(FlowPos::new(0, 4)); // "some|"
    toggle_bold(&mut t, true);
    assert_eq!(bold_flags(&t), "BBBBBBBBBBB..............", "only \"some text 1\": the wide space parts it");
    assert_eq!(text(&t), line);
    assert!(t.take_changed());
    assert_eq!(t.caret, FlowPos::new(0, 4), "the caret stays");
    assert!(t.selection().is_none());
    // Again: all of that part is bold, so it goes back.
    toggle_bold(&mut t, true);
    assert_eq!(bold_flags(&t), ".........................");
    // The second part.
    t.set_caret(FlowPos::new(0, 25));
    toggle_bold(&mut t, true);
    assert_eq!(bold_flags(&t), "..............BBBBBBBBBBB");
}

#[test]
fn a_tab_parts_the_line_too_and_a_whole_plain_line_is_one_part() {
    let mut t = typing(vec![plain("left\tright side")]);
    t.set_caret(FlowPos::new(0, 8));
    toggle_bold(&mut t, true);
    assert_eq!(bold_flags(&t), ".....BBBBBBBBBB");
    let mut t = typing(vec![plain("one two three")]);
    t.set_caret(FlowPos::new(0, 5));
    toggle_bold(&mut t, true);
    assert_eq!(bold_flags(&t), "BBBBBBBBBBBBB", "single spaces don't part it");
}

#[test]
fn a_partly_bold_part_becomes_all_bold_first() {
    let mut t = typing(vec![Paragraph {
        runs: vec![
            Run { text: "some ".into(), style: CharStyle { bold: true, ..CharStyle::default() } },
            Run { text: "text".into(), style: CharStyle::default() },
        ],
        ..Paragraph::default()
    }]);
    t.set_caret(FlowPos::new(0, 2));
    toggle_bold(&mut t, true);
    assert_eq!(bold_flags(&t), "BBBBBBBBB");
}

#[test]
fn with_the_setting_off_or_between_parts_the_shortcut_sets_what_is_typed_next() {
    let mut t = typing(vec![plain("some text   more")]);
    t.set_caret(FlowPos::new(0, 4));
    toggle_bold(&mut t, false);
    assert_eq!(bold_flags(&t), "................", "setting off: the text stays");
    assert!(!t.take_changed());
    t.type_text("X");
    assert_eq!(bold_flags(&t), "....B............", "what is typed is bold");
    // In the wide space between parts: nothing to format, the next typing is bold.
    let mut t = typing(vec![plain("some text   more")]);
    t.set_caret(FlowPos::new(0, 10));
    toggle_bold(&mut t, true);
    assert_eq!(bold_flags(&t), "................");
}

#[test]
fn a_selection_is_formatted_as_before() {
    let mut t = typing(vec![plain("some text   more")]);
    t.anchor = FlowPos::new(0, 0);
    t.caret = FlowPos::new(0, 2);
    toggle_bold(&mut t, true);
    assert_eq!(bold_flags(&t), "BB..............");
}

#[test]
fn a_triple_click_selects_the_shown_line() {
    let long = "word ".repeat(60);
    let mut t = typing(vec![plain("short line"), plain(long.trim_end())]);
    let f = frame(&t);
    t.select_line(&f, FlowPos::new(0, 3));
    assert_eq!(t.selection(), Some((FlowPos::new(0, 0), FlowPos::new(0, 10))));
    // In a wrapped paragraph: the line shown, as Home and End reach.
    let l = f.pages[0].lines.iter().filter(|l| l.para_index == 1).nth(1).unwrap().clone();
    t.select_line(&f, FlowPos::new(1, l.start_char + 3));
    assert_eq!(t.selection(), Some((FlowPos::new(1, l.start_char), FlowPos::new(1, l.end_char))));
}

/// Page-local x, y of the character boundary [offset] in paragraph [para] (middle of its line).
fn spot(f: &FlowFrame, para: usize, offset: usize) -> (f64, f64) {
    let l = f.pages[0].lines.iter().find(|l| l.para_index == para && l.start_char <= offset && offset <= l.end_char).unwrap();
    (l.xs[offset - l.start_char], (l.top + l.bottom) / 2.0)
}

#[test]
fn a_press_on_the_selection_is_known_so_a_drag_can_move_it() {
    let mut t = typing(vec![plain("one two three")]);
    t.anchor = FlowPos::new(0, 4);
    t.caret = FlowPos::new(0, 7);
    let f = frame(&t);
    let (x, y) = spot(&f, 0, 5);
    assert!(t.on_selection(&f, 0, x, y));
    let (x, y) = spot(&f, 0, 10);
    assert!(!t.on_selection(&f, 0, x, y));
    t.set_caret(FlowPos::new(0, 5));
    assert!(!t.on_selection(&f, 0, x, y), "nothing selected");
}

#[test]
fn dragging_the_selection_moves_it_with_its_formatting() {
    let mut t = typing(vec![
        Paragraph {
            runs: vec![
                Run { text: "move ".into(), style: CharStyle::default() },
                Run { text: "this".into(), style: CharStyle { bold: true, ..CharStyle::default() } },
                Run { text: " here".into(), style: CharStyle::default() },
            ],
            ..Paragraph::default()
        },
        plain("target line"),
    ]);
    t.anchor = FlowPos::new(0, 5);
    t.caret = FlowPos::new(0, 9); // "this"
    let f = frame(&t);
    let (x, y) = spot(&f, 1, 7); // "target |line"
    assert!(t.drop_selection(&f, &fonts(), 0, x, y, false));
    assert_eq!(text(&t), "move  here\ntarget thisline");
    let bold: Vec<&str> = t.flow.paragraphs[1].runs.iter().filter(|r| r.style.bold).map(|r| r.text.as_str()).collect();
    assert_eq!(bold, vec!["this"], "the moved text keeps its bold");
    assert_eq!(t.selection(), Some((FlowPos::new(1, 7), FlowPos::new(1, 11))), "it stays selected where it landed");
    assert!(t.take_changed());
}

#[test]
fn dragging_forward_in_the_same_line_and_across_lines_lands_where_dropped() {
    let mut t = typing(vec![plain("ab cd ef")]);
    t.anchor = FlowPos::new(0, 0);
    t.caret = FlowPos::new(0, 3); // "ab "
    let f = frame(&t);
    let (x, y) = spot(&f, 0, 8);
    assert!(t.drop_selection(&f, &fonts(), 0, x, y, false));
    assert_eq!(text(&t), "cd efab ");
    assert_eq!(t.selection(), Some((FlowPos::new(0, 5), FlowPos::new(0, 8))));

    let mut t = typing(vec![plain("one"), plain("two"), plain("three")]);
    t.anchor = FlowPos::new(0, 1);
    t.caret = FlowPos::new(1, 1); // "ne\nt"
    let f = frame(&t);
    let (x, y) = spot(&f, 2, 5);
    assert!(t.drop_selection(&f, &fonts(), 0, x, y, false));
    assert_eq!(text(&t), "owo\nthreene\nt");
    assert_eq!(t.selection(), Some((FlowPos::new(1, 5), FlowPos::new(2, 1))));
}

#[test]
fn a_drop_onto_the_selection_itself_changes_nothing() {
    let mut t = typing(vec![plain("one two three")]);
    t.anchor = FlowPos::new(0, 4);
    t.caret = FlowPos::new(0, 7);
    let f = frame(&t);
    let (x, y) = spot(&f, 0, 5);
    assert!(!t.drop_selection(&f, &fonts(), 0, x, y, false));
    assert_eq!(text(&t), "one two three");
    assert!(!t.take_changed());
}

#[test]
fn ctrl_drag_copies() {
    let mut t = typing(vec![plain("copy me")]);
    t.anchor = FlowPos::new(0, 0);
    t.caret = FlowPos::new(0, 4);
    let f = frame(&t);
    let (x, y) = spot(&f, 0, 7);
    assert!(t.drop_selection(&f, &fonts(), 0, x, y, true));
    assert_eq!(text(&t), "copy mecopy");
    assert_eq!(t.selection(), Some((FlowPos::new(0, 7), FlowPos::new(0, 11))));
}

#[test]
fn a_drop_into_empty_space_writes_it_there_as_typing_would() {
    let mut t = typing(vec![plain("word and more")]);
    t.anchor = FlowPos::new(0, 0);
    t.caret = FlowPos::new(0, 4);
    let f = frame(&t);
    let l = &f.pages[0].lines[0];
    let right = f.pages[0].content_rect.x + f.pages[0].content_rect.w;
    let x = (l.xs[l.xs.len() - 1] + right) / 2.0;
    assert!(t.drop_selection(&f, &fonts(), 0, x, (l.top + l.bottom) / 2.0, false));
    let s = text(&t);
    assert!(s.starts_with(" and more   ") && s.ends_with("word"), "{s:?}");
    // And below the text: empty lines are added down to the drop.
    let mut t = typing(vec![plain("word")]);
    t.anchor = FlowPos::new(0, 0);
    t.caret = FlowPos::new(0, 4);
    let f = frame(&t);
    let below = f.pages[0].lines[0].bottom + 3.5 * SLOT;
    assert!(t.drop_selection(&f, &fonts(), 0, f.pages[0].content_rect.x + 2.0, below, false));
    assert!(t.flow.paragraphs.len() >= 4);
    assert_eq!(t.flow.paragraphs.last().unwrap().plain_text(), "word");
    assert_eq!(t.flow.paragraphs[0].plain_text(), "");
}

#[test]
fn a_word_dragged_into_the_empty_space_of_its_own_line_lands_at_the_marker() {
    let mut t = typing(vec![plain("Lora, a serif. Lora bold.")]);
    t.anchor = FlowPos::new(0, 8);
    t.caret = FlowPos::new(0, 13); // "serif"
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    let x = l.xs[l.xs.len() - 1] + 300.0;
    let y = (l.top + l.bottom) / 2.0;
    let (_, marker) = t.drop_marker(&f, &fonts(), 0, x, y).unwrap();
    assert!(t.drop_selection(&f, &fonts(), 0, x, y, false));
    let f2 = frame(&t);
    let l2 = &f2.pages[0].lines[0];
    let landed = l2.xs[t.anchor.offset - l2.start_char];
    assert!((landed - marker.x).abs() <= 12.0, "landed at {landed}, marker at {}", marker.x);
}

#[test]
fn a_list_shortcut_makes_the_selected_lines_items_and_again_plain_lines() {
    use onecoat_viewer::flow::ListKind;
    let mut t = typing(vec![plain("a"), plain("b"), plain("c")]);
    t.set_caret(FlowPos::new(0, 0));
    t.key(&frame(&t), Key::Down, true); // select into the second line
    t.toggle_list(ListKind::Bullet);
    let kinds = |t: &FlowTyping| t.flow.paragraphs.iter().map(|p| p.list).collect::<Vec<_>>();
    assert_eq!(kinds(&t), [ListKind::Bullet, ListKind::Bullet, ListKind::None]);
    t.toggle_list(ListKind::Ordered);
    assert_eq!(kinds(&t), [ListKind::Ordered, ListKind::Ordered, ListKind::None], "another kind switches to it");
    t.toggle_list(ListKind::Ordered);
    assert_eq!(kinds(&t), [ListKind::None, ListKind::None, ListKind::None], "the same again: plain lines");
    assert_eq!(text(&t), "a\nb\nc");
}

/// A click into an empty note (no text at all) gives a caret spot where it was clicked, so the
/// caret shows there before anything is typed.
#[test]
fn a_click_into_an_empty_note_shows_the_caret_where_clicked() {
    let mut t = FlowTyping::new(TextFlow::default());
    let f = frame(&t);
    let c = f.pages[0].content_rect;
    let (x, y) = (c.x + 300.0, c.y + 400.0);
    t.click(&f, &fonts(), 0, x, y, false);
    let (pg, r) = t.caret_spot(&f).or_else(|| f.caret_rect(t.caret.para, t.caret.offset)).expect("a caret to draw");
    assert_eq!(pg, 0);
    assert!((r.x - x).abs() < 40.0, "near the click: {} vs {x}", r.x);
    assert!(r.y <= y && y <= r.y + r.h + 40.0, "on the clicked line: {} vs {y}", r.y);
}

/// The caret blinks: shown for half a second after it moved or text was typed, then off and on
/// every 0.53 s.
#[test]
fn the_caret_blinks_and_shows_right_after_moving() {
    use onecoat_viewer::flowtype::caret_shown;
    assert!(caret_shown(0.0) && caret_shown(0.5));
    assert!(!caret_shown(0.6) && !caret_shown(1.0));
    assert!(caret_shown(1.1) && !caret_shown(1.7));
}

#[test]
fn a_click_between_tabs_writes_there_and_the_tabs_become_spaces() {
    // "Haus \t\t Katze", a click two spaces after "Haus ", "Esel" (INTENTIONS 124).
    let mut t = typing(vec![plain("Haus \t\t Katze")]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    t.click(&f, &fonts(), 0, l.caret_x(6) + 0.2, mid(&l), false);
    t.type_text("Esel");
    assert_eq!(text(&t), "Haus  Esel  Katze");
}

#[test]
fn a_click_in_a_lines_indent_writes_there_and_the_text_stays() {
    let mut t = typing(vec![Paragraph { indent: 2, ..plain("Katze") }]);
    let f = frame(&t);
    let l = f.pages[0].lines[0].clone();
    let text_x = l.caret_x(0);
    let x = text_x - 48.0 - 2.0 * space_w(); // in the first indent step, two spaces before its end
    t.click(&f, &fonts(), 0, x, mid(&l), false);
    t.type_text("Esel");
    let p = t.flow.paragraphs[0].plain_text();
    assert_eq!(t.flow.paragraphs[0].indent, 0, "{p:?}");
    assert!(p.trim_start().starts_with("Esel") && p.ends_with("Katze"), "{p:?}");
    let e = p.find("Esel").unwrap();
    assert!((x_of(&t, 0, e) - x).abs() <= space_w() / 2.0 + 0.5, "Esel where clicked");
    for _ in 0..4 {
        let f = frame(&t);
        t.key(&f, Key::Backspace, false);
    }
    let p = t.flow.paragraphs[0].plain_text();
    let k = p.find("Katze").unwrap();
    assert!((x_of(&t, 0, k) - text_x).abs() <= space_w() / 2.0 + 0.5, "without Esel, Katze is where it was: {p:?}");
    // Nothing typed: nothing changes.
    let mut t = typing(vec![Paragraph { indent: 2, ..plain("Katze") }]);
    t.click(&f, &fonts(), 0, x, mid(&l), false);
    assert_eq!((t.flow.paragraphs[0].indent, text(&t).as_str()), (2, "Katze"));
}
