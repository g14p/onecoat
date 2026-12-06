//! The flow's editing rules can each be changed, and the typing follows them.

use onecoat_viewer::flow::{CharStyle, Paragraph, Run, TextFlow};
use onecoat_viewer::flowedit::FlowPos;
use onecoat_viewer::flowfonts::Fonts;
use onecoat_viewer::flowlayout::{layout, FlowFrame, LayoutOptions, PageBox};
use onecoat_viewer::flowrules::{EditRules, LineScope};
use onecoat_viewer::flowtype::{FlowTyping, Key};

const A4: PageBox = PageBox { width: 1240.0, height: 1754.0 };

fn fonts() -> Fonts {
    Fonts::new(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts"))
}

fn frame(t: &FlowTyping) -> FlowFrame {
    layout(&t.flow, &[A4, A4], 150, &fonts(), &LayoutOptions::default())
}

fn typing(lines: &[&str]) -> FlowTyping {
    let paras = lines.iter().map(|s| Paragraph { runs: vec![Run { text: (*s).into(), style: CharStyle::default() }], ..Paragraph::default() }).collect();
    FlowTyping::new(TextFlow { paragraphs: paras, ..TextFlow::default() })
}

fn text(t: &FlowTyping) -> String {
    t.flow.paragraphs.iter().map(Paragraph::plain_text).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_defaults_are_the_ones_the_owner_asked_for() {
    let r = EditRules::default();
    assert_eq!(r.line_scope, LineScope::Shown);
    assert!(r.format_whole_part && r.enter_keeps_column && r.drag_moves_selection && r.part_at_tab);
    assert_eq!(r.part_min_spaces, 2);
    assert_eq!(r.spaces_for(0.5, 1.0), 0, "under 0.75 of a space: at the line's end");
    assert_eq!(r.spaces_for(0.8, 1.0), 1);
    assert_eq!(r.spaces_for(3.4, 1.0), 3);
}

#[test]
fn the_line_scope_decides_what_line_keys_and_triple_clicks_take() {
    let long = "word ".repeat(60);
    let mut t = typing(&[long.trim_end()]);
    let f = frame(&t);
    let second = f.pages[0].lines[1].start_char;
    t.select_line(&f, FlowPos::new(0, second + 3));
    assert_eq!(t.anchor, FlowPos::new(0, second), "shown line");
    t.rules.line_scope = LineScope::Paragraph;
    t.select_line(&f, FlowPos::new(0, second + 3));
    assert_eq!(t.selection(), Some((FlowPos::new(0, 0), FlowPos::new(0, long.trim_end().len()))), "whole paragraph");
    t.set_caret(FlowPos::new(0, second + 3));
    t.key(&f, Key::LineBackspace, false);
    assert_eq!(t.caret, FlowPos::new(0, 0));
}

#[test]
fn what_parts_a_line_can_be_changed() {
    let bold = |t: &FlowTyping| t.flow.paragraphs[0].runs.iter().filter(|r| r.style.bold).map(|r| r.text.clone()).collect::<String>();
    let mut t = typing(&["one two   three"]);
    t.set_caret(FlowPos::new(0, 1));
    t.rules.part_min_spaces = 4; // three spaces no longer part it
    let f = frame(&t);
    t.format_shortcut(&f, |s| s.bold, |s, on| CharStyle { bold: on, ..s.clone() });
    assert_eq!(bold(&t), "one two   three");
    let mut t = typing(&["one\ttwo"]);
    t.set_caret(FlowPos::new(0, 1));
    t.rules.part_at_tab = false;
    let f = frame(&t);
    t.format_shortcut(&f, |s| s.bold, |s, on| CharStyle { bold: on, ..s.clone() });
    assert_eq!(bold(&t), "one\ttwo");
}

#[test]
fn enter_keeping_the_column_and_dragging_the_selection_can_be_turned_off() {
    let mut t = typing(&["    indented"]);
    t.rules.enter_keeps_column = false;
    t.set_caret(FlowPos::new(0, 12));
    let f = frame(&t);
    t.key(&f, Key::Enter, false);
    assert_eq!(text(&t), "    indented\n", "no spaces kept");

    let mut t = typing(&["one two"]);
    t.anchor = FlowPos::new(0, 0);
    t.caret = FlowPos::new(0, 3);
    let f = frame(&t);
    let l = &f.pages[0].lines[0];
    let (x, y) = (l.xs[1], (l.top + l.bottom) / 2.0);
    assert!(t.on_selection(&f, 0, x, y));
    t.rules.drag_moves_selection = false;
    assert!(!t.on_selection(&f, 0, x, y), "the drag selects anew");
}
