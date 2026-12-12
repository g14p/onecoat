//! The drawing tools (draw.rs): pen, pencil and highlighter write xnotes strokes; the colours on
//! offer are OneNote's pen colours plus the colours already used in the note.

use onecoat_viewer::doc::Doc;
use onecoat_viewer::draw::{note_colors, stroke, stroke_timed, times_along, Brush, Kind, HIGHLIGHTER_COLORS, PEN_COLORS, PENCIL_COLORS};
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
fn a_speed_fountain_pen_stroke_is_an_xnotes_speed_stroke_in_the_colour_and_width_chosen() {
    let s = drawn(&Brush { kind: Kind::Pen, rgba: [0x00, 0x63, 0xb1, 255], width: 3.0, speed: Default::default() });
    assert_eq!(s.tool, "speed", "INTENTIONS 99: the pen is xnotes' Speed pen");
    assert_eq!(s.speed_strength, 0.8, "xnotes' Speed default");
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
            let s = drawn(&Brush { kind: Kind::Pencil, rgba: [rgb[0], rgb[1], rgb[2], 255], width: w, speed: Default::default() });
            assert_eq!(s.tool, "pen", "xnotes has no pencil: it shows a translucent grey pen");
            assert!(is_pencil(&s), "{rgb:?} at {w}: {s:?}");
        }
    }
    // Whatever is asked of the pencil, it stays a pencil: width kept in 1..8, colour made grey.
    let s = drawn(&Brush { kind: Kind::Pencil, rgba: [255, 0, 0, 255], width: 20.0, speed: Default::default() });
    assert!(is_pencil(&s), "{s:?}");
}

#[test]
fn a_highlighter_stroke_is_an_xnotes_highlighter() {
    let s = drawn(&Brush { kind: Kind::Highlighter, rgba: [255, 255, 0, 255], width: 16.0, speed: Default::default() });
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
        let item = stroke(&Brush { kind: Kind::Pen, rgba: *c, width: 3.0, speed: Default::default() }, &[[0.0, i as f64, 1.0], [5.0, i as f64, 1.0]]);
        Op::Add { page: 0, at: i, item }.apply(&mut doc).unwrap();
    }
    let hl = stroke(&Brush { kind: Kind::Highlighter, rgba: [255, 255, 0, 255], width: 16.0, speed: Default::default() }, &[[0.0, 0.0, 1.0]]);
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

fn timed(b: &Brush, pts: &[[f64; 3]], times: &[f64], scale: f64) -> onecoat_viewer::note::Stroke {
    let mut doc = Doc::from_bytes(&onecoat_viewer::create::blank_note("x")).unwrap();
    Op::Add { page: 0, at: 0, item: stroke_timed(b, pts, times, scale) }.apply(&mut doc).unwrap();
    let n = Note::from_bytes(&doc.to_bytes().unwrap()).unwrap();
    match &n.pages[0].items[0] {
        Item::Stroke(s) => s.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_speed_stroke_keeps_its_times_scale_and_widths_as_xnotes_does() {
    let pen = Brush { kind: Kind::Pen, rgba: [0, 0, 0, 255], width: 6.0, speed: Default::default() };
    let pts: Vec<[f64; 3]> = (0..=40).map(|i| [i as f64 * 3.0, 50.0, 0.5]).collect();
    let times: Vec<f64> = (0..=40).map(|i| i as f64 * 2.0).collect();
    let s = timed(&pen, &pts, &times, 1.5);
    assert_eq!(s.times, times, "whole ms, the samples' 4th element");
    assert_eq!(s.speed_scale, 1.5);
    assert_eq!(s.widths.len(), 41, "widths kept at pen-up, the 5th element");
    let worked_out = onecoat_viewer::ink::speed_widths(&onecoat_viewer::note::Stroke { widths: vec![], ..s.clone() });
    for (k, w) in s.widths.iter().zip(&worked_out) {
        assert!((k - w).abs() < 0.0006, "{k} vs {w}");
    }
}

#[test]
fn a_fast_speed_stroke_is_thinner_than_a_slow_one() {
    let pen = Brush { kind: Kind::Pen, rgba: [0, 0, 0, 255], width: 6.0, speed: Default::default() };
    let pts: Vec<[f64; 3]> = (0..=40).map(|i| [i as f64 * 3.0, 50.0, 0.5]).collect();
    let slow: Vec<f64> = (0..=40).map(|i| i as f64 * 40.0).collect();
    let fast: Vec<f64> = (0..=40).map(|i| i as f64 * 2.0).collect();
    let w = |t: &[f64]| onecoat_viewer::ink::ribbon(&timed(&pen, &pts, t, 1.0)).half[20];
    let (ws, wf) = (w(&slow), w(&fast));
    assert!(ws > 2.8, "slow: near the full 3 px half width ({ws})");
    assert!(wf < 1.0, "fast: thinned ({wf})");
}

#[test]
fn an_untimed_speed_stroke_draws_at_full_width() {
    let s = drawn(&Brush { kind: Kind::Pen, rgba: [0, 0, 0, 255], width: 4.0, speed: Default::default() });
    let r = onecoat_viewer::ink::ribbon(&s);
    assert!(r.half.iter().all(|h| (h - 2.0).abs() < 1e-4), "{:?}", r.half);
}

#[test]
fn times_follow_the_pointer_along_the_line() {
    // The pointer passed x = 0 at 1000 ms, x = 10 at 1010 ms and x = 30 at 1050 ms; samples in
    // between (curved through by the capture) take the time of their place along the way.
    let clock = [(1000.0, [0.0, 0.0]), (1010.0, [10.0, 0.0]), (1050.0, [30.0, 0.0])];
    let pts = [[0.0, 0.0, 0.5], [5.0, 0.0, 0.5], [10.0, 0.0, 0.5], [20.0, 0.0, 0.5], [30.0, 0.0, 0.5]];
    assert_eq!(times_along(&pts, &clock), vec![0.0, 5.0, 10.0, 30.0, 50.0]);
    assert_eq!(times_along(&pts[..1], &clock[..1]), vec![0.0]);
    assert!(times_along(&pts, &[]).iter().all(|t| *t == 0.0));
}

#[test]
fn the_speed_pens_sliders_are_xnotes_own_scales() {
    // Owner: the speed pen's attributes adjustable as in xnotes (Popups: THINNING, SMOOTHING,
    // TOP SPEED, each 0..100; ToolConversions).
    use onecoat_viewer::draw::SpeedPen;
    let d = SpeedPen::default();
    assert_eq!((d.strength, d.smoothing, d.top), (0.8, 0.25, 0.6), "xnotes' Speed pen defaults");
    let mut p = SpeedPen::default();
    p.set_thinning(100.0);
    assert!((p.strength - 0.92).abs() < 1e-12, "thinning 100 = strength 0.92");
    p.set_thinning(50.0);
    assert!((p.strength - 0.46).abs() < 1e-12);
    assert!((p.thinning() - 50.0).abs() < 1e-9);
    p.set_smoothing(40.0);
    assert!((p.smoothing - 0.4).abs() < 1e-12);
    p.set_top_speed(50.0);
    assert!((p.top - 0.6).abs() < 1e-12, "the middle is xnotes' default top speed");
    p.set_top_speed(100.0);
    assert!((p.top - 1.8).abs() < 1e-9, "three times");
    p.set_top_speed(0.0);
    assert!((p.top - 0.2).abs() < 1e-9, "a third");
    assert!((p.top_speed() - 0.0).abs() < 1e-9);
    // Out of range is kept in range.
    p.set_thinning(250.0);
    assert!((p.strength - 0.92).abs() < 1e-12);
}

#[test]
fn a_pen_stroke_carries_the_speed_pens_settings_as_xnotes_writes_them() {
    use onecoat_viewer::draw::{stroke_with, SpeedPen};
    let pen = Brush { kind: Kind::Pen, rgba: [0, 0, 0, 255], width: 4.0, speed: Default::default() };
    let pts: Vec<[f64; 3]> = (0..30).map(|i| [i as f64 * (1.0 + i as f64 * 0.3), 50.0, 0.5]).collect();
    let times: Vec<f64> = (0..30).map(|i| i as f64 * 8.0).collect();
    let speed = SpeedPen { strength: 0.5, smoothing: 0.4, top: 1.2 };
    let item = stroke_with(&pen, &pts, &times, 1.0, &speed);
    assert_eq!(item["config"]["speed_strength"], 0.5);
    assert_eq!(item["config"]["speed_smoothing"], 0.4);
    assert_eq!(item["config"]["speed_top"], 1.2);
    // xnotes leaves the two out at their defaults.
    let plain = stroke_with(&pen, &pts, &times, 1.0, &SpeedPen::default());
    assert!(plain["config"].get("speed_smoothing").is_none() && plain["config"].get("speed_top").is_none());
    assert_eq!(plain["config"]["speed_strength"], 0.8);
    // Read back, the stroke has them, and the widths kept at pen-up follow them: less thinning,
    // a fatter thinnest part.
    let mut doc = Doc::from_bytes(&onecoat_viewer::create::blank_note("x")).unwrap();
    Op::Add { page: 0, at: 0, item: item.clone() }.apply(&mut doc).unwrap();
    Op::Add { page: 0, at: 1, item: plain.clone() }.apply(&mut doc).unwrap();
    let n = Note::from_bytes(&doc.to_bytes().unwrap()).unwrap();
    let (Item::Stroke(a), Item::Stroke(b)) = (&n.pages[0].items[0], &n.pages[0].items[1]) else { panic!() };
    assert_eq!((a.speed_strength, a.speed_smoothing, a.speed_top), (0.5, 0.4, 1.2));
    let thinnest = |s: &onecoat_viewer::note::Stroke| s.widths.iter().copied().fold(f64::MAX, f64::min);
    assert!(thinnest(a) > thinnest(b), "{} vs {}", thinnest(a), thinnest(b));
}

#[test]
fn the_speed_pens_preview_is_written_slow_then_fast_then_slow() {
    // A sample line in the pen's menu, so the thinning is seen while the sliders move.
    use onecoat_viewer::draw::preview_line;
    let (pts, clock) = preview_line(200.0, 40.0);
    assert!(pts.len() > 20 && pts.len() == clock.len());
    assert!(clock.windows(2).all(|w| w[1].0 > w[0].0), "time goes on");
    let speed = |i: usize| {
        let (a, b) = (clock[i], clock[i + 1]);
        (b.1[0] - a.1[0]).hypot(b.1[1] - a.1[1]) / (b.0 - a.0)
    };
    let n = clock.len() - 1;
    assert!(speed(n / 2) > 4.0 * speed(1) && speed(n / 2) > 4.0 * speed(n - 1), "fast in the middle");
    assert!(pts.iter().all(|p| (0.0..=200.0).contains(&p[0]) && (0.0..=40.0).contains(&p[1])));
}

#[test]
fn every_pen_colour_is_a_text_colour_and_a_highlight_colour() {
    // Owner: "all colors i can choose for pen should be available as text and highlight color too".
    use onecoat_viewer::draw::{text_colors, text_highlights};
    let (tc, hl) = (text_colors(), text_highlights());
    assert_eq!(tc[0].0, None, "Automatic first");
    assert_eq!(hl[0].0, None, "None first");
    for &(rgb, en, _) in PEN_COLORS {
        assert!(tc.iter().any(|c| c.0 == Some(rgb)), "text colour {en}");
        assert!(hl.iter().any(|c| c.0 == Some(rgb)), "highlight {en}");
    }
    // The colours offered before stay (notes use them), each colour once.
    for old in [[0x21, 0x21, 0x21], [0xd3, 0x2f, 0x2f], [0x6a, 0x1b, 0x9a]] {
        assert!(tc.iter().any(|c| c.0 == Some(old)));
    }
    for old in [[0xff, 0xeb, 0x3b], [0xf8, 0xbb, 0xd0]] {
        assert!(hl.iter().any(|c| c.0 == Some(old)));
    }
    for list in [&tc, &hl] {
        let mut seen: Vec<Option<[u8; 3]>> = list.iter().map(|c| c.0).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), list.len());
    }
}
