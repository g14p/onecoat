//! The drawing tools (draw.rs): pen, pencil and highlighter write xnotes strokes; the colours on
//! offer are OneNote's pen colours plus the colours already used in the note.

use onecoat_viewer::doc::Doc;
use onecoat_viewer::draw::{note_colors, stroke, Brush, Kind, HIGHLIGHTER_COLORS, PEN_COLORS, PENCIL_COLORS};
use onecoat_viewer::note::{Item, Note};
use onecoat_viewer::ops::Op;
use onecoat_viewer::pencil::is_pencil;

fn drawn(b: &Brush) -> onecoat_viewer::note::Stroke {
    let mut doc = Doc::from_bytes(&onecoat_viewer::create::blank_note("x")).unwrap();
    let pts = [[10.0, 10.0, 0.5], [40.123456, 12.0, 0.5], [80.0, 30.0, 0.5]];
    Op::Add { page: 0, at: 0, item: stroke(b, &pts) }.apply(&mut doc).unwrap();
    let n = Note::from_bytes(&doc.to_bytes().unwrap()).unwrap();
    match &n.pages[0].items[0] {
        Item::Stroke(s) => s.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_pen_stroke_is_an_xnotes_pen_in_the_colour_and_width_chosen() {
    let s = drawn(&Brush { kind: Kind::Pen, rgba: [0x00, 0x63, 0xb1, 255], width: 3.0 });
    assert_eq!(s.tool, "pen");
    assert_eq!(s.rgba, [0x00, 0x63, 0xb1, 255]);
    assert_eq!(s.base_width, 3.0);
    assert_eq!(s.samples.len(), 3);
    assert_eq!(s.samples[1][0], 40.12, "positions to 2 decimals, as xnotes writes them");
    assert!(!is_pencil(&s));
}

#[test]
fn a_pencil_stroke_is_a_pen_stroke_that_reads_back_as_pencil() {
    for &(rgb, _, _) in PENCIL_COLORS {
        for w in [1.0, 2.0, 4.0, 8.0] {
            let s = drawn(&Brush { kind: Kind::Pencil, rgba: [rgb[0], rgb[1], rgb[2], 255], width: w });
            assert_eq!(s.tool, "pen", "xnotes has no pencil: it shows a translucent grey pen");
            assert!(is_pencil(&s), "{rgb:?} at {w}: {s:?}");
        }
    }
    // Whatever is asked of the pencil, it stays a pencil: width kept in 1..8, colour made grey.
    let s = drawn(&Brush { kind: Kind::Pencil, rgba: [255, 0, 0, 255], width: 20.0 });
    assert!(is_pencil(&s), "{s:?}");
}

#[test]
fn a_highlighter_stroke_is_an_xnotes_highlighter() {
    let s = drawn(&Brush { kind: Kind::Highlighter, rgba: [255, 255, 0, 255], width: 16.0 });
    assert_eq!(s.tool, "highlighter");
    assert_eq!(s.rgba[3], 255);
    assert_eq!(s.highlighter_alpha, Some(0.35));
    assert!(!s.pressure_enabled);
    assert!(!is_pencil(&s));
}

#[test]
fn the_palettes_are_complete_and_distinct() {
    assert_eq!(PEN_COLORS.len(), 16);
    assert!(PEN_COLORS.iter().any(|c| c.0 == [0, 0, 0]), "black is there");
    let mut all: Vec<[u8; 3]> = PEN_COLORS.iter().map(|c| c.0).collect();
    all.dedup();
    assert_eq!(all.len(), 16);
    assert!(HIGHLIGHTER_COLORS.len() >= 5 && PENCIL_COLORS.len() >= 3);
    assert!(PEN_COLORS.iter().all(|c| !c.1.is_empty() && !c.2.is_empty()), "English and German names");
}

#[test]
fn the_notes_own_colours_are_offered_most_used_first() {
    let mut doc = Doc::from_bytes(&onecoat_viewer::create::blank_note("x")).unwrap();
    let pink = [0xff, 0x6b, 0x9a, 255]; // xnotes' first swatch
    let teal = [0x0f, 0x8a, 0x8a, 255];
    for (i, c) in [pink, teal, pink, pink].iter().enumerate() {
        let item = stroke(&Brush { kind: Kind::Pen, rgba: *c, width: 3.0 }, &[[0.0, i as f64, 1.0], [5.0, i as f64, 1.0]]);
        Op::Add { page: 0, at: i, item }.apply(&mut doc).unwrap();
    }
    let hl = stroke(&Brush { kind: Kind::Highlighter, rgba: [255, 255, 0, 255], width: 16.0 }, &[[0.0, 0.0, 1.0]]);
    Op::Add { page: 0, at: 4, item: hl }.apply(&mut doc).unwrap();
    let n = Note::from_bytes(&doc.to_bytes().unwrap()).unwrap();
    assert_eq!(note_colors(&n), vec![[0xff, 0x6b, 0x9a], [0x0f, 0x8a, 0x8a]], "highlighters are not pen colours");
}

#[test]
fn the_pencil_offers_a_very_light_lead_lighter_than_2h() {
    let greys: Vec<u8> = PENCIL_COLORS.iter().map(|(rgb, _, _)| rgb[0]).collect();
    assert!(greys.windows(2).all(|w| w[0] < w[1]), "soft to hard, dark to light: {greys:?}");
    let (rgb, en, de) = PENCIL_COLORS.last().unwrap();
    assert!(rgb[0] > 0x6e + 0x20, "clearly lighter than Hard (2H): {rgb:?}");
    assert!(en.contains("4H") && de.contains("4H"), "{en} / {de}");
}
