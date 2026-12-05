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
    assert!(t.click(&f, 0, 300.0, 140.0, SLOT, false), "a first line is made");
    t.type_text("Hello");
    assert_eq!(text(&t), "Hello");
    assert_eq!(t.caret, FlowPos::new(0, 5));
    assert!(t.take_changed());
    assert!(!t.take_changed(), "taken once");
}

#[test]
fn a_click_below_the_text_adds_empty_lines_down_to_it() {
    let mut t = typing(vec![plain("one")]);
    let f = frame(&t);
    let below = f.pages[0].lines[0].bottom + 3.5 * SLOT;
    assert!(t.click(&f, 0, 300.0, below, SLOT, false));
    assert!(t.flow.paragraphs.len() >= 4, "{} lines", t.flow.paragraphs.len());
    assert_eq!(t.caret, FlowPos::new(t.flow.paragraphs.len() - 1, 0));
    // A click on the text only moves the caret.
    let f = frame(&t);
    let l = &f.pages[0].lines[0];
    assert!(!t.click(&f, 0, l.caret_x(2), (l.top + l.bottom) / 2.0, SLOT, false));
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
    assert!(t.click(&f, 0, m.rect.x + m.rect.w / 2.0, m.rect.y + m.rect.h / 2.0, SLOT, false));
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
    t.click(&f, 0, l0.caret_x(6), (l0.top + l0.bottom) / 2.0, SLOT, false);
    t.drag_to(&f, 0, l1.caret_x(6), (l1.top + l1.bottom) / 2.0);
    assert_eq!(t.selected_text(), "line\nsecond");
    t.drag_to(&f, 0, 300.0, 1500.0);
    assert_eq!(t.selected_text(), "line\nsecond line", "past the end: to the end");
    assert_eq!(t.flow.paragraphs.len(), 2);
}
