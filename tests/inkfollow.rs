// SPDX-License-Identifier: GPL-3.0-or-later
//! Strokes on a line of typed text move with the line when an edit in OneCoat moves it
//! (INTENTIONS 122), as whole drawings that keep their distance from the text (INTENTIONS 162,
//! md/stroke-text-overlap.md).

use onecoat_viewer::flow::{read_into, TextFlow};
use onecoat_viewer::flowfonts::Fonts;
use onecoat_viewer::flowlayout::{layout, FlowFrame, LayoutOptions, PageBox};
use onecoat_viewer::inkfollow::{drawings, glyphs_of, lines_of, pair_paragraphs, plan, plan_edit, plan_flows, Ink, Line, Mark, Memory, Relation, Sheet};

/// The moves of [plan] with no page edges, PDF pages or pictures and no clearance:
/// (page, item, dx, dy).
fn follow(old: &[Line], new: &[Line], pairs: &[Option<usize>], marks: &[Mark]) -> Vec<(usize, usize, f64, f64)> {
    let ink = Ink { marks, pictures: &[], sheets: &[], clearance: 0.0 };
    plan(old, new, pairs, &ink).moves.iter().map(|m| (m.page, m.index, m.dx, m.dy)).collect()
}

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
    assert_eq!(follow(&old, &new, &pairs, &marks), vec![(0, 7, 0.0, 29.0)]);
}

#[test]
fn ink_on_unmoved_lines_and_drawings_torn_by_the_edit_stay() {
    let old = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0)];
    let new = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0), line(0, 2, 0, 158.0)];
    let pairs = vec![Some(0), Some(2)];
    let marks = vec![
        // On the first line, which did not move.
        Mark { page: 0, index: 1, rect: [50.0, 100.0, 80.0, 28.0] },
        // A drawing beside both lines: one stays, one moves, so the edit is inside it.
        Mark { page: 0, index: 2, rect: [400.0, 90.0, 200.0, 70.0] },
        // Below all lines, far from the text.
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
    assert_eq!(follow(&old, &new, &pairs, &marks), vec![(0, 4, 0.0, -29.0)]);
}

/// Handwriting beside a line covers it: it moves with it, whole (INTENTIONS 162; it stayed
/// before, INTENTIONS 122).
#[test]
fn handwriting_beside_a_line_moves_with_it_whole() {
    let old = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 129.0)];
    let new = vec![line(0, 0, 0, 100.0), line(0, 1, 0, 158.0)];
    let marks = vec![
        Mark { page: 0, index: 0, rect: [600.0, 130.0, 40.0, 25.0] },
        Mark { page: 0, index: 5, rect: [645.0, 132.0, 30.0, 20.0] },
        // Reaching a little past the words, as a circle does: it follows.
        Mark { page: 0, index: 1, rect: [30.0, 126.0, 190.0, 34.0] },
    ];
    let mut moved = follow(&old, &new, &[Some(0), Some(1)], &marks);
    moved.sort_by_key(|m| m.1);
    assert_eq!(moved, vec![(0, 0, 0.0, 29.0), (0, 1, 0.0, 29.0), (0, 5, 0.0, 29.0)]);
}

/// Ink on empty lines covers them: when they move, it moves (INTENTIONS 162).
#[test]
fn ink_on_an_empty_line_moves_with_it() {
    let mut empty = line(0, 0, 0, 100.0);
    (empty.left, empty.right) = (0.0, 0.0);
    let old = vec![empty];
    let mut moved = empty;
    moved.top += 29.0;
    moved.bottom += 29.0;
    let marks = vec![Mark { page: 0, index: 0, rect: [0.0, 100.0, 10.0, 20.0] }];
    assert_eq!(follow(&old, &[moved], &[Some(0)], &marks), vec![(0, 0, 0.0, 29.0)]);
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

// --- drawings (INTENTIONS 162, md/stroke-text-overlap.md) ---

/// A sheet of A4 at 150 dpi.
fn a4() -> Sheet {
    Sheet { width: 1240.0, height: 1754.0, fixed: false }
}

/// Four lines of text, 40..200 wide, from y = 100.
fn four() -> Vec<Line> {
    (0..4).map(|k| line(0, k, 0, 100.0 + 29.0 * k as f64)).collect()
}

/// Enter after the first line: the lines below go one line down.
fn four_after_enter() -> (Vec<Line>, Vec<Option<usize>>) {
    let mut new = vec![line(0, 0, 0, 100.0)];
    let mut blank = line(0, 1, 0, 129.0);
    (blank.left, blank.right) = (0.0, 0.0);
    new.push(blank);
    new.extend((1..4).map(|k| line(0, k + 1, 0, 100.0 + 29.0 * (k + 1) as f64)));
    (new, vec![Some(0), Some(2), Some(3), Some(4)])
}

/// A drawing whose small stroke lies over the words of line 1 (a text mark on its own) and whose
/// big stroke reaches down beside lines 1 to 3: Enter between line 1 and 2 tears nothing; the
/// drawing stays whole, where it is.
#[test]
fn a_drawing_is_never_torn_apart() {
    // Two strokes beside the text, touching each other, across lines that move differently.
    let old = four();
    let (new, pairs) = four_after_enter();
    let marks = vec![
        Mark { page: 0, index: 0, rect: [600.0, 104.0, 40.0, 20.0] },
        Mark { page: 0, index: 1, rect: [645.0, 100.0, 200.0, 85.0] },
    ];
    let ink = Ink { marks: &marks, pictures: &[], sheets: &[a4()], clearance: 0.0 };
    assert_eq!(drawings(&old, &ink).len(), 1, "one drawing");
    assert!(plan(&old, &new, &pairs, &ink).moves.is_empty());
}

/// A strikethrough touching a bigger sketch still belongs to its words (INTENTIONS 173): it
/// follows its line, the sketch decides on its own.
#[test]
fn a_mark_on_text_is_not_glued_to_the_sketch_it_touches() {
    let old = four();
    let (new, pairs) = four_after_enter();
    let marks = vec![
        Mark { page: 0, index: 0, rect: [150.0, 104.0, 40.0, 20.0] },
        Mark { page: 0, index: 1, rect: [195.0, 100.0, 200.0, 85.0] },
    ];
    let ink = Ink { marks: &marks, pictures: &[], sheets: &[a4()], clearance: 0.0 };
    assert_eq!(drawings(&old, &ink).len(), 2, "the mark on text is its own drawing");
    // Its line stays, so it stays; the sketch spans lines that move apart, so it stays too.
    assert!(plan(&old, &new, &pairs, &ink).moves.is_empty());
}

/// A drawing on the empty lines under a paragraph goes down with them on Enter above, instead of
/// the text sliding into it.
#[test]
fn a_drawing_on_blank_lines_goes_down_with_them() {
    let mut old = four();
    for l in &mut old[2..] {
        (l.left, l.right) = (0.0, 0.0);
    }
    let (mut new, pairs) = four_after_enter();
    for l in &mut new[3..] {
        (l.left, l.right) = (0.0, 0.0);
    }
    let marks = vec![
        Mark { page: 0, index: 3, rect: [60.0, 162.0, 100.0, 50.0] },
        Mark { page: 0, index: 4, rect: [170.0, 170.0, 30.0, 30.0] },
    ];
    let ink = Ink { marks: &marks, pictures: &[], sheets: &[a4()], clearance: 12.0 };
    let p = plan(&old, &new, &pairs, &ink);
    let mut moves: Vec<_> = p.moves.iter().map(|m| (m.index, m.dx, m.dy)).collect();
    moves.sort_by_key(|m| m.0);
    assert_eq!(moves, vec![(3, 0.0, 29.0), (4, 0.0, 29.0)]);
    assert_eq!(p.harmed, 0);
}

/// Highlights on two lines next to each other are text marks of different lines: they don't join,
/// so each follows its own line.
#[test]
fn highlights_on_neighbouring_lines_stay_separate() {
    let old = four();
    let (new, pairs) = four_after_enter();
    let marks = vec![Mark { page: 0, index: 0, rect: [40.0, 105.0, 160.0, 20.0] }, Mark { page: 0, index: 1, rect: [40.0, 134.0, 160.0, 20.0] }];
    let ink = Ink { marks: &marks, pictures: &[], sheets: &[a4()], clearance: 0.0 };
    assert_eq!(drawings(&old, &ink).len(), 2);
    let p = plan(&old, &new, &pairs, &ink);
    assert_eq!(p.moves.iter().map(|m| (m.index, m.dy)).collect::<Vec<_>>(), vec![(1, 29.0)]);
}

/// A drawing that would be pushed past the page's bottom stays.
#[test]
fn a_drawing_never_leaves_its_page() {
    let old = four();
    let (new, pairs) = four_after_enter();
    let marks = vec![Mark { page: 0, index: 0, rect: [300.0, 187.0, 100.0, 40.0] }];
    let ink = Ink { marks: &marks, pictures: &[], sheets: &[Sheet { width: 1240.0, height: 240.0, fixed: false }], clearance: 0.0 };
    assert!(plan(&old, &new, &pairs, &ink).moves.is_empty());
}

/// Ink on a PDF page, or touching a picture, never moves.
#[test]
fn ink_on_pdf_pages_or_pictures_stays() {
    let old = four();
    let (new, pairs) = four_after_enter();
    let marks = vec![Mark { page: 0, index: 0, rect: [40.0, 134.0, 160.0, 20.0] }];
    let pdf = Ink { marks: &marks, pictures: &[], sheets: &[Sheet { fixed: true, ..a4() }], clearance: 0.0 };
    assert!(plan(&old, &new, &pairs, &pdf).moves.is_empty());
    let picture = [Mark { page: 0, index: 9, rect: [30.0, 120.0, 300.0, 100.0] }];
    let on_picture = Ink { marks: &marks, pictures: &picture, sheets: &[a4()], clearance: 0.0 };
    assert!(plan(&old, &new, &pairs, &on_picture).moves.is_empty());
    assert!(drawings(&old, &on_picture)[0].fixed);
}

/// A drawing clear of the text, below its last line: when the text grows down into its keep-out
/// zone, the drawing goes down to keep the distance.
#[test]
fn a_clear_drawing_keeps_its_distance_when_the_text_comes_closer() {
    let old = four();
    let mut new = four();
    new.push(line(0, 4, 0, 216.0));
    let pairs = vec![Some(0), Some(1), Some(2), Some(3)];
    // 30 px below the last line (it ends at 216), the clearance 12 px.
    let marks = vec![Mark { page: 0, index: 0, rect: [60.0, 246.0, 100.0, 60.0] }];
    let ink = Ink { marks: &marks, pictures: &[], sheets: &[a4()], clearance: 12.0 };
    assert_eq!(drawings(&old, &ink)[0].relation, Relation::Clear);
    let p = plan(&old, &new, &pairs, &ink);
    assert_eq!(p.moves.len(), 1);
    let m = p.moves[0];
    assert!(m.dy > 0.0 && 246.0 + m.dy >= 245.0 + 12.0 - 0.01, "below the new line with its clearance: {m:?}");
    assert!(m.dy < 40.0, "no further than needed: {m:?}");
    assert_eq!(p.harmed, 0);
}

/// When the words of a line grow towards a drawing beside them, a small step sideways keeps the
/// distance.
#[test]
fn a_small_step_sideways_keeps_the_distance() {
    let old = vec![line(0, 0, 0, 100.0)];
    let mut new = old.clone();
    new[0].right = 295.0;
    let marks = vec![Mark { page: 0, index: 0, rect: [300.0, 100.0, 60.0, 25.0] }];
    let ink = Ink { marks: &marks, pictures: &[], sheets: &[a4()], clearance: 12.0 };
    let p = plan(&old, &new, &[Some(0)], &ink);
    assert_eq!(p.moves.len(), 1);
    let m = p.moves[0];
    assert_eq!(m.dy, 0.0);
    assert!(m.dx > 0.0 && m.dx <= 30.0 && 300.0 + m.dx - 12.0 >= 295.0, "{m:?}");
}

/// What the debug view shows: drawings on text, near it and clear of it; the zone grows and
/// shrinks with the clearance.
#[test]
fn drawings_know_how_they_lie_to_the_text() {
    let old = four();
    let marks = vec![
        Mark { page: 0, index: 0, rect: [50.0, 105.0, 100.0, 20.0] },
        Mark { page: 0, index: 1, rect: [205.0, 140.0, 40.0, 20.0] },
        Mark { page: 0, index: 2, rect: [600.0, 400.0, 40.0, 20.0] },
    ];
    let sheets = [a4()];
    let ink = |c: f64| Ink { marks: &marks, pictures: &[], sheets: &sheets, clearance: c };
    let d = drawings(&old, &ink(12.0));
    let rel: Vec<_> = d.iter().map(|d| (d.members.clone(), d.relation)).collect();
    assert!(rel.contains(&(vec![0], Relation::OnText)));
    assert!(rel.contains(&(vec![1], Relation::Near)));
    assert!(rel.contains(&(vec![2], Relation::Clear)));
    let far = d.iter().find(|d| d.members == [2]).unwrap();
    assert_eq!(far.zone, [588.0, 388.0, 64.0, 44.0]);
    let small = drawings(&old, &ink(-30.0));
    let far = small.iter().find(|d| d.members == [2]).unwrap();
    assert_eq!(far.zone, [620.0, 410.0, 0.0, 0.0], "shrunk no further than its middle");
}

// --- typing round trips on real layouts ---


fn fonts() -> Fonts {
    Fonts::new(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts"))
}

fn flow(paras: &[&str]) -> TextFlow {
    let body: String = paras.iter().map(|p| format!("<text:p>{p}</text:p>")).collect();
    let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:version=\"1.2\"><office:body><office:text>{body}</office:text></office:body></office:document-content>");
    let mut f = TextFlow::default();
    assert!(read_into(&mut f, xml.as_bytes()));
    f
}

const W: f64 = 1240.0;
const H: f64 = 1754.0;

fn lay(f: &TextFlow, fonts: &Fonts) -> FlowFrame {
    layout(f, &[PageBox { width: W, height: H }, PageBox { width: W, height: H }], 150, fonts, &LayoutOptions::default())
}

fn enter_before(f: &TextFlow, at: usize) -> TextFlow {
    let mut g = f.clone();
    g.paragraphs.insert(at, flow(&[""]).paragraphs.remove(0));
    g
}

fn backspace_before(f: &TextFlow, at: usize) -> TextFlow {
    let mut g = f.clone();
    assert_eq!(g.paragraphs[at - 1].plain_text(), "");
    g.paragraphs.remove(at - 1);
    g
}

/// Runs the edits, applying the moves; returns the marks after each step.
fn run(start: &TextFlow, marks: &[Mark], edits: &[bool], text_at: usize, clearance: f64) -> Vec<(TextFlow, Vec<Mark>)> {
    let fonts = fonts();
    let sheets = [Sheet { width: W, height: H, fixed: false }, Sheet { width: W, height: H, fixed: false }];
    let mut f = start.clone();
    let mut m = marks.to_vec();
    let mut at = text_at;
    let mut out = vec![(f.clone(), m.clone())];
    for &down in edits {
        let g = if down { enter_before(&f, at) } else { backspace_before(&f, at) };
        let ink = Ink { marks: &m, pictures: &[], sheets: &sheets, clearance };
        let p = plan_flows(&ink, (&f, &lay(&f, &fonts)), (&g, &lay(&g, &fonts)));
        for mv in p.moves {
            let k = m.iter().position(|x| x.page == mv.page && x.index == mv.index).unwrap();
            m[k].rect[0] += mv.dx;
            m[k].rect[1] += mv.dy;
        }
        at = if down { at + 1 } else { at - 1 };
        f = g;
        out.push((f.clone(), m.clone()));
    }
    out
}

fn text_top(f: &TextFlow, para: usize) -> f64 {
    let fr = lay(f, &fonts());
    fr.pages[0].lines.iter().find(|l| l.para_index == para).unwrap().top
}

/// The owner's test (Dec 14): typed text with a strikethrough and a circle round a word, inside a
/// big drawing round it; Enter N times before the text, then Backspace N times. The marks on the
/// text stay on it at every step, even when the text leaves the drawing (they were glued to it).
#[test]
fn marks_on_text_stay_on_it_while_it_leaves_a_drawing_round_it() {
    let mut paras = vec![""; 6];
    paras.push("Hello world strikethrough");
    paras.push("second line with a circle");
    paras.extend(vec![""; 20]);
    let start = flow(&paras);
    let ls = lines_of(&lay(&start, &fonts()));
    let (l6, l7) = (ls.iter().find(|l| l.para == 6).unwrap(), ls.iter().find(|l| l.para == 7).unwrap());
    let lh = l6.bottom - l6.top;
    let strike = Mark { page: 0, index: 0, rect: [l6.left, l6.top + lh * 0.45, l6.right - l6.left, 4.0] };
    let circle = Mark { page: 0, index: 1, rect: [l7.left - 5.0, l7.top - 4.0, 80.0, lh + 8.0] };
    // A sketch from two lines above the text to two below, as wide as the page's text.
    let sketch = Mark { page: 0, index: 2, rect: [l6.left - 30.0, l6.top - 2.0 * lh, 700.0, 6.0 * lh] };
    for n in [2, 4, 6] {
        let mut edits = vec![true; n];
        edits.extend(vec![false; n]);
        for (step, (f, m)) in run(&start, &[strike, circle, sketch], &edits, 6, 2.0 * 150.0 / 25.4).iter().enumerate() {
            let at = f.paragraphs.iter().position(|p| p.plain_text().starts_with("Hello")).unwrap();
            let t = text_top(f, at);
            assert!((m[0].rect[1] - t - (strike.rect[1] - l6.top)).abs() < 0.5, "n {n} step {step}: the strikethrough left its line");
            assert!((m[1].rect[1] - t - (circle.rect[1] - l6.top)).abs() < 0.5, "n {n} step {step}: the circle left its word");
        }
    }
}

// --- text parents ink (INTENTIONS 174, md/text-parents-ink.md) ---

fn sheets2() -> [Sheet; 2] {
    [Sheet { width: W, height: H, fixed: false }, Sheet { width: W, height: H, fixed: false }]
}

/// The box of the characters [from]..[to] of the flow text (one line).
fn chars_box(f: &TextFlow, from: usize, to: usize) -> [f64; 4] {
    let g = glyphs_of(f, &lay(f, &fonts()));
    let on: Vec<_> = g.iter().filter(|g| g.at >= from && g.at < to).collect();
    assert!(!on.is_empty(), "no glyphs {from}..{to}");
    assert!(on.iter().all(|g| g.top == on[0].top), "the word is on one line");
    let (l, r) = (on.iter().map(|g| g.left).fold(f64::INFINITY, f64::min), on.iter().map(|g| g.right).fold(f64::NEG_INFINITY, f64::max));
    [l, on[0].top, r - l, on[0].bottom - on[0].top]
}

fn apply(marks: &mut Vec<Mark>, p: &onecoat_viewer::inkfollow::Plan) {
    for mv in &p.moves {
        let k = marks.iter().position(|x| x.page == mv.page && x.index == mv.index).unwrap();
        marks[k].rect[0] += mv.dx;
        marks[k].rect[1] += mv.dy;
    }
    marks.retain(|m| !p.removed.contains(&(m.page, m.index)));
}

/// Gap A: typing at the start of a paragraph moves a struck word to the next line; the strike goes
/// with its word, not with the line it was on.
#[test]
fn a_strike_follows_its_word_when_the_word_wraps_to_the_next_line() {
    let words: String = (0..80).map(|i| format!("word{i} ")).collect();
    let old = flow(&["", words.trim_end()]);
    // The last word of the first line: typing before it wraps it to the next line.
    let g = glyphs_of(&old, &lay(&old, &fonts()));
    let first_top = g[0].top;
    let last = g.iter().filter(|g| g.top == first_top).map(|g| g.at).max().unwrap();
    let text: Vec<char> = old.plain_text().chars().collect();
    let start = (0..=last).rev().find(|&i| text[i] == ' ').unwrap() + 1;
    let word: String = text[start..=last].iter().collect();
    let w = chars_box(&old, start, last + 1);
    let strike = Mark { page: 0, index: 0, rect: [w[0], w[1] + w[3] * 0.45, w[2], 4.0] };
    let typed = format!("inserted {}", words.trim_end());
    let new = flow(&["", &typed]);
    let at2 = 1 + typed.find(&format!(" {word} ")).unwrap() + 1;
    let w2 = chars_box(&new, at2, at2 + word.len());
    assert!(w2[1] > w[1] + 1.0, "the test needs the word to wrap down");
    let fonts = fonts();
    let sheets = sheets2();
    let ink = Ink { marks: &[strike], pictures: &[], sheets: &sheets, clearance: 12.0 };
    let p = plan_edit(&ink, (&old, &lay(&old, &fonts)), (&new, &lay(&new, &fonts)), &Memory::default());
    let mut m = vec![strike];
    apply(&mut m, &p);
    assert!((m[0].rect[0] - w2[0]).abs() < 0.5 && (m[0].rect[1] - (w2[1] + w2[3] * 0.45)).abs() < 0.5, "strike at {:?}, word at {w2:?}", m[0].rect);
}

/// Gap C: deleting a struck word deletes its strike (it would strike the next word otherwise); a
/// frame round the paragraph is drawing, not a mark, and stays.
#[test]
fn deleting_a_struck_word_takes_its_strike_along_but_not_a_frame() {
    let old = flow(&["", "", "Hello world here"]);
    let base = 2;
    let w = chars_box(&old, base + 6, base + 11);
    let all = chars_box(&old, base, base + 16);
    let strike = Mark { page: 0, index: 0, rect: [w[0], w[1] + w[3] * 0.45, w[2], 4.0] };
    let frame = Mark { page: 0, index: 1, rect: [all[0] - 40.0, all[1] - 40.0, all[2] + 80.0, all[3] + 80.0] };
    let new = flow(&["", "", "Hello here"]);
    let fonts = fonts();
    let sheets = sheets2();
    let ink = Ink { marks: &[strike, frame], pictures: &[], sheets: &sheets, clearance: 12.0 };
    let p = plan_edit(&ink, (&old, &lay(&old, &fonts)), (&new, &lay(&new, &fonts)), &Memory::default());
    assert_eq!(p.removed, vec![(0, 0)]);
    assert!(p.moves.is_empty(), "{:?}", p.moves);
    // Replacing the word (typing over it) keeps the strike.
    let typed = flow(&["", "", "Hello earth here"]);
    let p = plan_edit(&ink, (&old, &lay(&old, &fonts)), (&typed, &lay(&typed, &fonts)), &Memory::default());
    assert!(p.removed.is_empty());
}

/// Runs Enter/Backspace before paragraph [text_at] with the parenting memory kept between edits.
fn run_kept(start: &TextFlow, marks: &[Mark], edits: &[bool], text_at: usize, clearance: f64) -> Vec<Vec<Mark>> {
    let fonts = fonts();
    let sheets = sheets2();
    let (mut f, mut m, mut at, mut mem) = (start.clone(), marks.to_vec(), text_at, Memory::default());
    let mut out = vec![m.clone()];
    for &down in edits {
        let g = if down { enter_before(&f, at) } else { backspace_before(&f, at) };
        let ink = Ink { marks: &m, pictures: &[], sheets: &sheets, clearance };
        let p = plan_edit(&ink, (&f, &lay(&f, &fonts)), (&g, &lay(&g, &fonts)), &mem);
        apply(&mut m, &p);
        mem = p.memory;
        at = if down { at + 1 } else { at - 1 };
        f = g;
        out.push(m.clone());
    }
    out
}

/// The owner's round trip (Dec 14): the text was inside a big sketch, Enter moves it out, Backspace
/// moves it back in. The sketch had the text inside, so the text may come back: it is never
/// pushed away and ends where it started.
#[test]
fn text_that_was_inside_a_sketch_may_come_back_without_pushing_it() {
    let mut paras = vec![""; 6];
    paras.push("Hello world strikethrough");
    paras.extend(vec![""; 20]);
    let start = flow(&paras);
    let ls = lines_of(&lay(&start, &fonts()));
    let l6 = ls.iter().find(|l| l.para == 6).unwrap();
    let lh = l6.bottom - l6.top;
    let sketch = Mark { page: 0, index: 0, rect: [l6.left - 30.0, l6.top - 2.0 * lh, 700.0, 4.0 * lh] };
    for n in [2, 4, 6] {
        let mut edits = vec![true; n];
        edits.extend(vec![false; n]);
        let steps = run_kept(&start, &[sketch], &edits, 6, 2.0 * 150.0 / 25.4);
        let end = steps.last().unwrap();
        assert!((end[0].rect[1] - sketch.rect[1]).abs() < 0.5 && (end[0].rect[0] - sketch.rect[0]).abs() < 0.5, "n {n}: the sketch went from {:?} to {:?}", sketch.rect, end[0].rect);
    }
}

/// A sketch below the text that the text pushed away goes back home once the text has gone back.
#[test]
fn a_pushed_sketch_springs_back_when_the_text_goes_back() {
    let start = flow(&["", "", "Hello world"]);
    let ls = lines_of(&lay(&start, &fonts()));
    let l2 = ls.iter().find(|l| l.para == 2).unwrap();
    let lh = l2.bottom - l2.top;
    let sketch = Mark { page: 0, index: 0, rect: [l2.left, l2.bottom + 1.5 * lh, 200.0, 2.0 * lh] };
    let edits = [true, true, true, false, false, false];
    let steps = run_kept(&start, &[sketch], &edits, 2, 2.0 * 150.0 / 25.4);
    assert!(steps[3][0].rect != sketch.rect, "the test needs the sketch to be pushed");
    let end = &steps.last().unwrap()[0];
    assert!((end.rect[1] - sketch.rect[1]).abs() < 0.5 && (end.rect[0] - sketch.rect[0]).abs() < 0.5, "the sketch went from {:?} to {:?}", sketch.rect, end.rect);
}

/// The memory is never saved and holds only while the ink is where the last edit left it: ink
/// dragged, erased or undone in between is forgotten.
#[test]
fn the_memory_forgets_ink_that_was_moved_by_other_means() {
    let mut m = Memory::default();
    m.homes.insert((0, 0));
    m.homes.insert((0, 1));
    m.pushed.insert((0, 1), (0.0, 30.0));
    m.rects.insert((0, 0), [10.0, 10.0, 50.0, 50.0]);
    m.rects.insert((0, 1), [100.0, 10.0, 50.0, 50.0]);
    let marks = [Mark { page: 0, index: 0, rect: [10.0, 10.0, 50.0, 50.0] }, Mark { page: 0, index: 1, rect: [140.0, 10.0, 50.0, 50.0] }];
    let still = m.still(&marks);
    assert_eq!(still.homes.into_iter().collect::<Vec<_>>(), vec![(0, 0)]);
    assert!(still.pushed.is_empty());
    assert!(m.still(&marks[..0]).homes.is_empty(), "erased ink is forgotten");
}
