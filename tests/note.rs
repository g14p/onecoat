//! Reading .xnote files into something drawable (docs/xnote-format/02 and 03).

use onecoat_viewer::note::{Item, Note, Pattern};

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn basic() -> Note {
    Note::open(format!("{FIX}/basic.xnote")).unwrap()
}

#[test]
fn reads_pages_and_every_item_kind() {
    let n = basic();
    assert_eq!(n.created.as_deref(), Some("2026-11-14T09:30:00Z"));
    assert_eq!(n.pages.len(), 1);
    let p = &n.pages[0];
    assert!((p.width - 1240.157).abs() < 0.01 && (p.height - 1753.937).abs() < 0.01);
    assert_eq!(p.items.len(), 5);

    let Item::Stroke(s) = &p.items[0] else { panic!("{:?}", p.items[0]) };
    assert_eq!(s.tool, "pen");
    assert_eq!(s.rgba, [255, 0, 0, 255]);
    assert_eq!(s.base_width, 3.0);
    assert!(s.pressure_enabled);
    assert_eq!(s.samples, vec![[10.0, 10.0, 0.5], [20.0, 15.0, 0.6], [30.0, 30.0, 0.7]]);

    let Item::Text(t) = &p.items[2] else { panic!() };
    assert_eq!((t.x, t.y, t.width), (100.0, 100.0, 300.0));
    assert_eq!(t.text, "Hello");
    assert_eq!(t.point_size, 13.0);
    assert_eq!(t.face, "sans");

    let Item::Shape(sh) = &p.items[3] else { panic!() };
    assert!(sh.closed);
    assert_eq!(sh.outline, vec![[50.0, 400.0], [250.0, 400.0], [250.0, 500.0], [50.0, 500.0]]);
    assert_eq!(sh.fill, None);

    let Item::Image(img) = &p.items[4] else { panic!() };
    assert_eq!(img.rect, [400.0, 400.0, 40.0, 60.0]);
    assert!(n.assets.get(&img.asset).unwrap().starts_with(b"\x89PNG"));
}

#[test]
fn styles_inherit_and_unknown_kinds_are_kept_as_unknown() {
    let n = Note::open(format!("{FIX}/preserve.xnote")).unwrap();
    assert_eq!(n.pages.len(), 2);
    assert!(matches!(&n.pages[0].items[1], Item::Unknown(k) if k == "hologram"));
    assert_eq!(n.pages[0].style.pattern, Pattern::None);
    assert_eq!(n.pages[1].style.pattern, Pattern::Grid);
    assert_eq!(n.pages[1].style.spacing, 48.0);
    assert_eq!(n.pages[1].style.pattern_color, [150, 150, 150, 128], "xnotes' default ruling colour");
}

#[test]
fn rejects_files_that_are_not_notes() {
    let e = Note::open(format!("{FIX}/not-a-note.xnote")).unwrap_err();
    assert!(e.contains("not an xnotes document"), "{e}");
    assert!(Note::from_bytes(b"garbage").unwrap_err().contains("not an xnotes document"));
}

fn note_with(page_json: serde_json::Value, doc_style: Option<serde_json::Value>) -> Note {
    let mut m = serde_json::json!({"format": "xnote", "version": 1, "dpi": 150, "pages": [page_json]});
    if let Some(s) = doc_style {
        m["style"] = s;
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, m.to_string().as_bytes()).unwrap();
        z.finish().unwrap();
    }
    Note::from_bytes(buf.get_ref()).unwrap()
}

#[test]
fn shapes_resolve_to_outlines() {
    let n = note_with(
        serde_json::json!({"width": 1000, "height": 1000, "items": [
            {"kind": "shape", "shape": "ellipse", "start": [0, 0], "end": [100, 50], "stroke_rgba": [0,0,0,255], "stroke_width": 2, "fill_rgba": [255,255,0,255]},
            {"kind": "shape", "shape": "line", "start": [5, 5], "end": [50, 60], "stroke_rgba": [0,0,0,255], "stroke_width": 2},
            {"kind": "shape", "shape": "polygon", "start": [0,0], "end": [9,9], "points": [[0,0],[9,0],[9,9]], "stroke_rgba": [0,0,0,255], "stroke_width": 2},
            {"kind": "shape", "shape": "polyline", "start": [0,0], "end": [9,9], "points": [[0,0],[9,0],[9,9]], "stroke_rgba": [0,0,0,255], "stroke_width": 2},
            {"kind": "shape", "shape": "heart", "start": [10, 10], "end": [30, 40], "stroke_rgba": [0,0,0,255], "stroke_width": 2}
        ]}),
        None,
    );
    let shapes: Vec<_> = n.pages[0].items.iter().map(|i| match i { Item::Shape(s) => s.clone(), o => panic!("{o:?}") }).collect();
    assert!(shapes[0].closed && shapes[0].outline.len() >= 32, "ellipse becomes a polygon");
    assert!(shapes[0].outline.iter().all(|p| (0.0..=100.0).contains(&p[0]) && (0.0..=50.0).contains(&p[1])));
    assert_eq!(shapes[0].fill, Some([255, 255, 0, 255]));
    assert!(!shapes[1].closed && shapes[1].outline == vec![[5.0, 5.0], [50.0, 60.0]]);
    assert!(shapes[2].closed && shapes[2].outline.len() == 3);
    assert!(!shapes[3].closed);
    // A kind this viewer does not know draws as its box, as old xnotes readers do.
    assert_eq!(shapes[4].outline, vec![[10.0, 10.0], [30.0, 10.0], [30.0, 40.0], [10.0, 40.0]]);
}

#[test]
fn forgiving_defaults() {
    let n = note_with(
        serde_json::json!({"width": -5, "height": 100, "items": [
            {"kind": "stroke", "samples": [[1, 2], [3, 4, 0.5]]},
            {"kind": "text", "pos": [1, 2], "text": "x"}
        ]}),
        Some(serde_json::json!({"pattern": "lines", "page_color": [255, 250, 205, 255]})),
    );
    let p = &n.pages[0];
    assert!((p.width - 1240.157).abs() < 0.01, "a page with no area takes A4");
    let Item::Stroke(s) = &p.items[0] else { panic!() };
    assert_eq!(s.samples[0], [1.0, 2.0, 1.0], "missing pressure is 1.0");
    assert_eq!(s.rgba, [0, 230, 118, 255], "missing colour is xnotes' legacy green");
    assert_eq!(s.tool, "pen");
    let Item::Text(t) = &p.items[1] else { panic!() };
    assert_eq!(t.face, "mono");
    assert_eq!(t.point_size, 13.0);
    assert_eq!(p.style.pattern, Pattern::Lines, "the note's style applies to pages without their own");
    assert_eq!(p.style.page_color, Some([255, 250, 205, 255]));
}

#[test]
fn taper_strokes_keep_their_taper() {
    let n = note_with(
        serde_json::json!({"width": 1000, "height": 1000, "items": [
            {"kind": "stroke", "tool": "taper", "config": {"base_width": 4, "rgba": [0,0,0,255], "taper_enabled": true, "taper_min_factor": 0.5}, "samples": [[0,0,1],[50,0,1]]},
            {"kind": "stroke", "tool": "taper", "config": {"base_width": 4, "rgba": [0,0,0,255], "taper_length": 30}, "samples": [[0,0,1],[50,0,1]]},
            {"kind": "stroke", "tool": "pen", "config": {"base_width": 4, "rgba": [0,0,0,255]}, "samples": [[0,0,1],[50,0,1]]}
        ]}),
        None,
    );
    let s: Vec<_> = n.pages[0].items.iter().map(|i| match i { Item::Stroke(s) => s.clone(), o => panic!("{o:?}") }).collect();
    assert!(s[0].taper_enabled && s[0].taper_min_factor == 0.5);
    // A legacy taper (taper_length, no tip) reloads tapered with the legacy 0.30 tip (DocumentCodec.buildStroke).
    assert!(s[1].taper_enabled && s[1].taper_min_factor == 0.30);
    assert!(!s[2].taper_enabled);
}
