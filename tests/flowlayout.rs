// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! The flow laid out onto pages as the xnotes app lays it out (`FlowLayout.kt`, `FlowFrame.kt`)
//! and turned into drawable primitives (`FlowPainter.kt`), measured with the phone's own fonts.

use onecoat_viewer::flow::*;
use onecoat_viewer::flowlayout::*;

/// The phone's bundled fonts, straight from the Android app's assets.
fn fonts() -> Fonts {
    Fonts::new(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts"))
}

/// A4 at the document dpi of 150.
const A4: PageBox = PageBox { width: 1240.0, height: 1754.0 };
const DPI: u32 = 150;

fn plain(text: &str) -> Run {
    Run { text: text.into(), style: CharStyle::default() }
}

fn para(text: &str) -> Paragraph {
    Paragraph { runs: vec![plain(text)], ..Default::default() }
}

fn flow_of(paras: Vec<Paragraph>) -> TextFlow {
    TextFlow { paragraphs: paras, ..Default::default() }
}

fn lay(flow: &TextFlow, pages: &[PageBox], fonts: &Fonts) -> FlowFrame {
    layout(flow, pages, DPI, fonts, &LayoutOptions::default())
}

fn long_text(words: usize) -> String {
    (0..words).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ")
}

/// The width of the line's glyphs, its hanging trailing spaces left out.
fn inked_right(line: &PlacedLine, text: &[char]) -> f64 {
    let mut end = line.end_char;
    while end > line.start_char && text[end - 1] == ' ' {
        end -= 1;
    }
    line.caret_x(end)
}

#[test]
fn an_empty_flow_lays_out_nothing() {
    let fonts = fonts();
    let frame = lay(&TextFlow::default(), &[A4, A4], &fonts);
    assert!(frame.is_empty());
    assert_eq!(frame.pages.len(), 2);
    assert_eq!(frame.extra_pages_needed, 0);
    assert!(frame.last_line_end().is_none());
    assert!(paint_page(&frame, 0, None, true).is_empty());
    // No pages at all is no layout at all.
    let none = lay(&flow_of(vec![para("text")]), &[], &fonts);
    assert!(none.pages.is_empty());
}

#[test]
fn an_empty_paragraph_still_stands_one_line_tall() {
    let fonts = fonts();
    let frame = lay(&flow_of(vec![para("")]), &[A4], &fonts);
    let lines = &frame.pages[0].lines;
    assert_eq!(lines.len(), 1);
    let m = fonts.metrics(&FontSpec::new(12.0, "sans", false, false));
    assert!((lines[0].height() - m.height()).abs() < 1e-9);
}

#[test]
fn the_content_rect_is_the_page_inside_its_margins() {
    let fonts = fonts();
    let frame = lay(&flow_of(vec![para("x")]), &[A4], &fonts);
    let r = frame.pages[0].content_rect;
    let mm20 = 20.0 / 25.4 * 150.0;
    assert!((r.x - mm20).abs() < 1e-9 && (r.y - mm20).abs() < 1e-9);
    assert!((r.w - (A4.width - 2.0 * mm20)).abs() < 1e-9);
    let line = &frame.pages[0].lines[0];
    assert!((line.top - r.y).abs() < 1e-9);
    assert!((line.xs[0] - r.x).abs() < 1e-9);
}

#[test]
fn a_long_paragraph_wraps_at_the_column_width_between_words() {
    let fonts = fonts();
    let text = long_text(200);
    let flow = flow_of(vec![para(&text)]);
    let frame = lay(&flow, &[A4], &fonts);
    let page = &frame.pages[0];
    let chars: Vec<char> = text.chars().collect();
    assert!(page.lines.len() > 5, "{} lines", page.lines.len());
    let right = page.content_rect.right();
    for (i, line) in page.lines.iter().enumerate() {
        assert!(inked_right(line, &chars) <= right + 0.01, "line {i} overflows");
        // Every wrapped line ends after a space and the next begins a word.
        if i + 1 < page.lines.len() {
            assert_eq!(chars[line.end_char - 1], ' ');
            assert_eq!(page.lines[i + 1].start_char, line.end_char);
            assert!((page.lines[i + 1].top - line.bottom).abs() < 1e-9, "lines stack");
            // Greedy: the next word would not have fitted.
            let next_word_end = chars[line.end_char..].iter().position(|&c| c == ' ').map_or(chars.len(), |p| line.end_char + p);
            let adv = fonts.advances(&chars[line.end_char..next_word_end].iter().collect::<String>(), &FontSpec::new(12.0, "sans", false, false));
            assert!(line.caret_x(line.end_char) + adv.iter().sum::<f64>() > right - 0.01);
        }
    }
    assert_eq!(page.lines.last().unwrap().end_char, chars.len());
}

#[test]
fn a_word_wider_than_the_line_breaks_mid_word() {
    let fonts = fonts();
    let flow = flow_of(vec![para(&"m".repeat(400))]);
    let lines = break_lines(&fonts, &flow, &flow.paragraphs[0], 300.0, 0, false);
    assert!(lines.len() > 1);
    assert!(lines[0].hard_broken);
    assert!(lines.iter().all(|l| l.width <= 300.0 + 1e-9));
}

#[test]
fn a_paragraph_runs_on_to_the_next_page_when_the_page_fills() {
    let fonts = fonts();
    let small = PageBox { width: 600.0, height: 400.0 };
    let text = long_text(100);
    let flow = flow_of(vec![para(&text)]);
    let frame = lay(&flow, &[small, small, small, small, small, small, small, small], &fonts);
    let (p0, p1) = (&frame.pages[0], &frame.pages[1]);
    assert!(!p0.lines.is_empty() && !p1.lines.is_empty());
    assert!(p0.lines.iter().all(|l| l.bottom <= p0.content_rect.bottom() + 0.01));
    // The next page carries on where this one stopped, from its top.
    assert_eq!(p1.lines[0].start_char, p0.lines.last().unwrap().end_char);
    assert!((p1.lines[0].top - p1.content_rect.y).abs() < 1e-9);
    assert!(p1.lines.iter().all(|l| l.para_index == 0));
    assert_eq!(frame.extra_pages_needed, 0);
}

#[test]
fn text_past_the_last_page_counts_the_pages_it_needs() {
    let fonts = fonts();
    let small = PageBox { width: 600.0, height: 400.0 };
    let flow = flow_of(vec![para(&long_text(600))]);
    let frame = lay(&flow, &[small], &fonts);
    assert!(frame.extra_pages_needed >= 2, "{}", frame.extra_pages_needed);
    assert_eq!(frame.pages.len(), 1);
}

#[test]
fn a_page_break_starts_the_paragraph_on_the_next_page_and_leaves_a_mark() {
    let fonts = fonts();
    let mut second = para("after");
    second.break_before = true;
    let flow = flow_of(vec![para("before"), second]);
    let frame = lay(&flow, &[A4, A4], &fonts);
    assert_eq!(frame.pages[0].lines.len(), 1);
    assert_eq!(frame.pages[1].lines.len(), 1);
    assert_eq!(frame.pages[1].lines[0].para_index, 1);
    assert_eq!(frame.pages[0].breaks.len(), 1);
    assert!(frame.pages[0].breaks[0].y > frame.pages[0].lines[0].bottom);
    // Only the screen shows where breaks sit.
    let with = paint_page(&frame, 0, None, true);
    let without = paint_page(&frame, 0, None, false);
    assert!(with.iter().any(|p| matches!(p, Prim::Text(t) if t.text == "Page break")));
    assert!(!without.iter().any(|p| matches!(p, Prim::Text(t) if t.text == "Page break")));
    assert!(with.iter().any(|p| matches!(p, Prim::Rect { what: Fill::BreakDash, .. })));
}

#[test]
fn a_page_break_at_the_top_of_a_page_pushes_nothing() {
    let fonts = fonts();
    let mut first = para("first");
    first.break_before = true;
    let frame = lay(&flow_of(vec![first]), &[A4, A4], &fonts);
    assert_eq!(frame.pages[0].lines.len(), 1);
    assert_eq!(frame.pages[0].breaks.len(), 1);
}

#[test]
fn a_break_to_a_page_skips_the_pages_between() {
    let fonts = fonts();
    let mut second = para("third page");
    second.break_before = true;
    second.break_to_page = Some(2);
    let frame = lay(&flow_of(vec![para("one"), second]), &[A4, A4, A4], &fonts);
    assert!(frame.pages[1].lines.is_empty());
    assert_eq!(frame.pages[2].lines[0].para_index, 1);
}

fn item(text: &str, list: ListKind, indent: i32) -> Paragraph {
    Paragraph { runs: vec![plain(text)], list, indent, ..Default::default() }
}

fn labels(frame: &FlowFrame) -> Vec<Option<String>> {
    frame.pages[0].lines.iter().map(|l| l.marker.as_ref().and_then(|m| m.text.clone())).collect()
}

#[test]
fn ordered_lists_number_per_level_and_restart_after_anything_else() {
    let fonts = fonts();
    let mut restart = item("e", ListKind::Ordered, 0);
    restart.list_start = Some(7);
    let flow = flow_of(vec![
        item("a", ListKind::Ordered, 0),
        item("b", ListKind::Ordered, 0),
        item("b1", ListKind::Ordered, 1),
        item("b2", ListKind::Ordered, 1),
        item("c", ListKind::Ordered, 0),
        para("text"),
        item("d", ListKind::Ordered, 0),
        restart,
        item("f", ListKind::Ordered, 0),
    ]);
    let frame = lay(&flow, &[A4], &fonts);
    let want = ["1.", "2.", "1.", "2.", "3."].iter().map(|s| Some(s.to_string())).chain([None]).chain(["1.", "7.", "8."].iter().map(|s| Some(s.to_string()))).collect::<Vec<_>>();
    assert_eq!(labels(&frame), want);
    // The label sits right-aligned in the gutter, the gap short of the text.
    let line = &frame.pages[0].lines[0];
    let m = line.marker.as_ref().unwrap();
    let w: f64 = fonts.advances("1.", &m.font).iter().sum();
    assert!((m.text_x + w - (m.rect.right() - MARKER_GAP)).abs() < 1e-9);
    assert!((line.xs[0] - (frame.pages[0].content_rect.x + MARKER_GUTTER_PX)).abs() < 1e-9);
    // A nested item stands one indent step further in.
    let nested = &frame.pages[0].lines[2];
    assert!((nested.xs[0] - line.xs[0] - INDENT_STEP_PX).abs() < 1e-9);
}

#[test]
fn bullets_and_checkboxes_paint_their_markers() {
    let fonts = fonts();
    let mut done = item("done", ListKind::Check, 0);
    done.checked = true;
    let frame = lay(&flow_of(vec![item("dot", ListKind::Bullet, 0), done]), &[A4], &fonts);
    let prims = paint_page(&frame, 0, None, false);
    assert_eq!(prims.iter().filter(|p| matches!(p, Prim::Bullet { .. })).count(), 1);
    assert!(prims.iter().any(|p| matches!(p, Prim::Checkbox { checked: true, .. })));
}

#[test]
fn headings_set_larger_and_bolder_by_level() {
    let fonts = fonts();
    let mut paras = vec![];
    for level in 1..=6 {
        paras.push(Paragraph { runs: vec![Run { text: "Title".into(), style: heading_style() }], heading_level: level, ..Default::default() });
    }
    paras.push(para("Title"));
    let frame = lay(&flow_of(paras), &[A4], &fonts);
    let lines = &frame.pages[0].lines;
    let heights: Vec<f64> = lines.iter().map(|l| l.height()).collect();
    for w in heights.windows(2) {
        assert!(w[0] > w[1], "{heights:?}");
    }
    assert!((lines[0].font.point_size - 24.0).abs() < 1e-9);
    assert!(lines[0].font.bold);
    assert!((lines[6].font.point_size - 12.0).abs() < 1e-9);
    // An empty heading stands as tall as its text will.
    let empty = Paragraph { heading_level: 1, ..Default::default() };
    let frame = lay(&flow_of(vec![empty]), &[A4], &fonts);
    assert!((frame.pages[0].lines[0].height() - heights[0]).abs() < 1e-9);
}

#[test]
fn justified_lines_fill_the_column_except_the_last() {
    let fonts = fonts();
    let text = long_text(120);
    let mut p = para(&text);
    p.align = Align::Justify;
    let frame = lay(&flow_of(vec![p]), &[A4], &fonts);
    let page = &frame.pages[0];
    let chars: Vec<char> = text.chars().collect();
    let right = page.content_rect.right();
    let n = page.lines.len();
    assert!(n > 2);
    for line in &page.lines[..n - 1] {
        assert!((inked_right(line, &chars) - right).abs() < 0.01, "{} vs {right}", inked_right(line, &chars));
    }
    assert!(inked_right(&page.lines[n - 1], &chars) < right - 1.0);
}

#[test]
fn centre_and_right_alignment_offset_the_line() {
    let fonts = fonts();
    let mut c = para("middle");
    c.align = Align::Center;
    let mut r = para("right");
    r.align = Align::Right;
    let frame = lay(&flow_of(vec![c, r]), &[A4], &fonts);
    let page = &frame.pages[0];
    let rect = page.content_rect;
    let mid = &page.lines[0];
    let centre = (mid.xs[0] + *mid.xs.last().unwrap()) / 2.0;
    assert!((centre - (rect.x + rect.w / 2.0)).abs() < 1e-6);
    assert!((page.lines[1].xs.last().unwrap() - rect.right()).abs() < 1e-6);
}

#[test]
fn bold_measures_wider_than_regular() {
    let fonts = fonts();
    for face in ["sans", "Inter", "Lato", "Lora", "Poppins"] {
        let regular: f64 = fonts.advances("Hello, wide world", &FontSpec::new(12.0, face, false, false)).iter().sum();
        let bold: f64 = fonts.advances("Hello, wide world", &FontSpec::new(12.0, face, true, false)).iter().sum();
        assert!(bold > regular, "{face}: bold {bold} regular {regular}");
    }
    assert!(fonts.is_loaded(&FontSpec::new(12.0, "Inter", true, false)));
}

#[test]
fn faces_map_to_the_phone_font_files() {
    let fonts = fonts();
    let f = fonts.resolve(&FontSpec::new(12.0, "Inter", true, true));
    assert!(f.path.ends_with("inter/italic.ttf"), "{:?}", f.path);
    assert_eq!(f.weight, Some(700.0));
    let f = fonts.resolve(&FontSpec::new(12.0, "Lato", true, true));
    assert!(f.path.ends_with("lato/bolditalic.ttf"));
    assert_eq!(f.weight, None);
    let f = fonts.resolve(&FontSpec::new(12.0, "Fira Code", false, true));
    assert!(f.path.ends_with("fira-code/regular.ttf"));
    assert!(f.fake_italic);
    let f = fonts.resolve(&FontSpec::new(12.0, "No Such Font", false, false));
    assert!(f.path.ends_with("roboto/regular.ttf"));
    let f = fonts.resolve(&FontSpec::new(12.0, "mono", false, false));
    assert!(f.path.ends_with("roboto-mono/regular.ttf"));
    assert!(fonts.data(&f).is_some());
    // A size in points sets at the phone's 150 dpi.
    let m = fonts.metrics(&FontSpec::new(72.0, "sans", false, false));
    assert!(m.ascent > 100.0 && m.ascent < 150.0, "{m:?}");
}

#[test]
fn without_font_files_layout_still_works_on_estimates() {
    let fonts = Fonts::new("/nonexistent/fonts");
    let frame = lay(&flow_of(vec![para(&long_text(200))]), &[A4], &fonts);
    assert!(frame.pages[0].lines.len() > 3);
}

#[test]
fn the_painter_draws_words_in_their_style_and_decorations_over_them() {
    let fonts = fonts();
    let bold = CharStyle { bold: true, underline: true, color: Some([200, 10, 10]), ..Default::default() };
    let p = Paragraph { runs: vec![plain("plain words "), Run { text: "bold".into(), style: bold }, plain(" "), Run { text: "lit".into(), style: CharStyle { highlight: Some([255, 255, 0]), strike: true, ..Default::default() } }], ..Default::default() };
    let frame = lay(&flow_of(vec![p]), &[A4], &fonts);
    let prims = paint_page(&frame, 0, None, false);
    let texts: Vec<&GlyphRun> = prims.iter().filter_map(|p| if let Prim::Text(t) = p { Some(t) } else { None }).collect();
    assert_eq!(texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["plain", "words", "bold", "lit"]);
    assert!(texts[2].font.bold);
    assert_eq!(texts[2].color, [200, 10, 10, 255]);
    assert_eq!(texts[0].color, DEFAULT_TEXT_COLOR);
    let line = &frame.pages[0].lines[0];
    assert!((texts[1].x - line.caret_x(6)).abs() < 1e-9);
    assert!(texts.iter().all(|t| t.baseline == line.baseline));
    assert!(prims.iter().any(|p| matches!(p, Prim::Rect { what: Fill::Underline, color: [200, 10, 10, 255], .. })));
    assert!(prims.iter().any(|p| matches!(p, Prim::Rect { what: Fill::Strike, .. })));
    // The highlight sits under the text, the strike over it.
    let at = |f: Fill| prims.iter().position(|p| matches!(p, Prim::Rect { what, .. } if *what == f)).unwrap();
    let first_text = prims.iter().position(|p| matches!(p, Prim::Text(_))).unwrap();
    assert!(at(Fill::Highlight) < first_text && at(Fill::Strike) > first_text);
}

#[test]
fn code_lines_set_in_mono_on_one_block_background() {
    let fonts = fonts();
    let code = |t: &str| Paragraph { runs: vec![plain(t)], code_lang: Some(String::new()), ..Default::default() };
    let frame = lay(&flow_of(vec![code("let a = 1;"), code("let b = 2;")]), &[A4], &fonts);
    assert_eq!(frame.pages[0].lines[0].font.face, "mono");
    let prims = paint_page(&frame, 0, None, false);
    assert_eq!(prims.iter().filter(|p| matches!(p, Prim::Rect { what: Fill::CodeBlock, .. })).count(), 1);
}

#[test]
fn quotes_and_callouts_inset_their_text_behind_a_bar() {
    let fonts = fonts();
    let q = Quote { id: 1, kind: None };
    let c = Quote { id: 2, kind: Some(Callout::Warning) };
    let mut a = para("quoted");
    a.quote = Some(q);
    let mut b = para("also quoted");
    b.quote = Some(q);
    let mut w = para("careful");
    w.quote = Some(c);
    let frame = lay(&flow_of(vec![a, b, w]), &[A4], &fonts);
    let page = &frame.pages[0];
    assert!((page.lines[0].xs[0] - (page.content_rect.x + QUOTE_INSET_PX)).abs() < 1e-9);
    assert_eq!(page.lines[0].quote_id, 0);
    assert_eq!(page.lines[1].quote_id, 0);
    assert_eq!(page.lines[2].quote_id, 1);
    assert_eq!(page.callouts.len(), 1);
    assert_eq!(page.callouts[0].label, "Warning");
    // The callout's title row comes between the quote and its first line.
    assert!(page.lines[2].top >= page.callouts[0].bottom - 1e-9);
    let prims = paint_page(&frame, 0, None, false);
    assert_eq!(prims.iter().filter(|p| matches!(p, Prim::Rect { what: Fill::QuoteBar, .. })).count(), 2);
    assert!(prims.iter().any(|p| matches!(p, Prim::CalloutIcon { kind: Callout::Warning, .. })));
}

#[test]
fn a_rule_paints_a_hairline_across_the_column() {
    let fonts = fonts();
    let rule = Paragraph { rule: true, ..Default::default() };
    let frame = lay(&flow_of(vec![para("a"), rule, para("b")]), &[A4], &fonts);
    let prims = paint_page(&frame, 0, None, false);
    let r = prims.iter().find_map(|p| if let Prim::Rect { what: Fill::Rule, rect, .. } = p { Some(*rect) } else { None }).unwrap();
    assert!((r.w - frame.pages[0].content_rect.w).abs() < 1e-9);
}

#[test]
fn a_table_lays_out_as_a_grid_of_cells() {
    let fonts = fonts();
    let cell = |t: &str| Paragraph { runs: vec![plain(t)], table: Some(0), cell_start: true, ..Default::default() };
    let mut flow = flow_of(vec![para("above"), cell("a"), cell("b"), cell("c"), cell("d"), para("below")]);
    flow.tables.push(FlowTable { widths: vec![0.25, 0.75], min_heights: vec![], style: TableStyle::default(), width: 1.0 });
    let frame = lay(&flow, &[A4], &fonts);
    let page = &frame.pages[0];
    assert_eq!(page.tables.len(), 1);
    let t = &page.tables[0];
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.col_xs.len(), 3);
    let rect = page.content_rect;
    assert!((t.col_xs[1] - (rect.x + rect.w * 0.25)).abs() < 1e-9);
    // Cell "b" sits in the second column, padded in from its edge.
    let b = page.lines.iter().find(|l| l.para_index == 2).unwrap();
    let pad = TableStyle::default().padding_pt * PX_PER_PT;
    assert!((b.xs[0] - (t.col_xs[1] + pad)).abs() < 1e-9);
    let below = page.lines.iter().find(|l| l.para_index == 5).unwrap();
    assert!(below.top >= t.bottom());
    assert_eq!(frame.table_cell_at(0, b.xs[0] + 1.0, b.top + 1.0), Some((0, 0, 1)));
    let prims = paint_page(&frame, 0, None, false);
    assert!(prims.iter().any(|p| matches!(p, Prim::Rect { what: Fill::TableRule, .. })));
}

#[test]
fn hit_tests_and_carets_find_their_lines() {
    let fonts = fonts();
    let frame = lay(&flow_of(vec![para("hello"), item("task", ListKind::Check, 0)]), &[A4], &fonts);
    let line = &frame.pages[0].lines[0];
    let (page, caret) = frame.caret_rect(0, 3).unwrap();
    assert_eq!(page, 0);
    assert!((caret.x - line.caret_x(3)).abs() < 1e-9);
    assert_eq!(frame.hit_test(0, caret.x, line.top + 1.0), FlowHit::Caret { para: 0, offset: 3 });
    let check = frame.pages[0].lines[1].marker.as_ref().unwrap().rect;
    assert_eq!(frame.hit_test(0, check.right() - MARKER_GAP - 3.0, check.y + check.h / 2.0), FlowHit::Checkbox { para: 1 });
    assert_eq!(frame.hit_test(0, 100.0, 1500.0), FlowHit::BeyondEnd);
    let slot = default_slot_height(&TextFlow::default(), &fonts);
    assert!(frame.empty_lines_to_reach(0, 1500.0, slot) > 10);
}

/// The phone's generic monospace is Droid Sans Mono; OneCoat draws it with Roboto Mono but must
/// measure lines as the phone does (ascent 1901, descent 483 per 2048), or every inline-code line
/// sits lower and ink drawn around text further down misses it (INTENTIONS 121).
#[test]
fn generic_mono_lines_are_as_tall_as_on_the_phone() {
    let f = fonts();
    let m = f.metrics(&FontSpec::new(12.0, "mono", false, false));
    let px = 12.0 / 72.0 * 150.0;
    assert!((m.ascent - 1901.0 / 2048.0 * px).abs() < 0.01, "ascent {}", m.ascent);
    assert!((m.descent - 483.0 / 2048.0 * px).abs() < 0.01, "descent {}", m.descent);
    // Roboto Mono chosen by name keeps its own metrics.
    let named = f.metrics(&FontSpec::new(12.0, "Roboto Mono", false, false));
    assert!(named.ascent + named.descent > m.ascent + m.descent + 2.0);
}

/// A note whose text has inline code lines above a word keeps that word where the phone puts it:
/// 12 pt mono and sans lines differ by under 0.3 px (the owner's "C2 Math", INTENTIONS 121).
#[test]
fn code_lines_do_not_push_text_down() {
    let mut flow = TextFlow::default();
    let code = r#"<text:p><text:span text:style-name="T2">ax² + bx² + c = 0</text:span></text:p>"#;
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:xnotes="urn:xnotes:flow:1.0" office:version="1.2"><office:automatic-styles><style:style style:name="T2" style:family="text"><style:text-properties xnotes:code="true"/></style:style></office:automatic-styles><office:body><office:text>{0}{0}{0}{0}<text:p>Trigonometry</text:p></office:text></office:body></office:document-content>"#,
        code
    );
    assert!(onecoat_viewer::flow::read_into(&mut flow, xml.as_bytes()));
    let fr = layout(&flow, &[PageBox { width: 1754.0, height: 1240.0 }], 150, &fonts(), &LayoutOptions::default());
    let lines = &fr.pages[0].lines;
    let sans = lines[4].bottom - lines[4].top;
    for l in &lines[..4] {
        assert!(((l.bottom - l.top) - sans).abs() < 0.3, "code line {} vs {}", l.bottom - l.top, sans);
    }
}
